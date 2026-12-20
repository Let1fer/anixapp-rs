//! Очередь загрузок.
//!
//! Состояние и порядок живут здесь, чтобы их можно было проверить тестом;
//! запуск задач и события для интерфейса — забота приложения.
//!
//! Очередь пишется на диск после каждой перемены: загрузка серии занимает
//! минуты, и терять её из-за перезапуска нельзя.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error("не удалось прочитать очередь {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("не удалось записать очередь {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("повреждён файл очереди {path}: {source}")]
    Malformed {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

/// Что происходит с записью.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "detail")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum Status {
    /// Ждёт очереди.
    Queued,
    /// Качается прямо сейчас.
    Running,
    /// Остановлена человеком: недокачанное лежит на диске и ждёт
    /// «Продолжить». Сама в работу не возвращается — ни при опросе очереди,
    /// ни после перезапуска приложения.
    Paused,
    /// Готова, лежит по указанному пути.
    Done,
    /// Не получилось; внутри — что именно.
    Failed(String),
}

/// Серия в очереди.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Entry {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub release_id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub voiceover_id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub source_id: i64,
    /// Номер серии внутри источника.
    pub position: i32,
    /// Название релиза — для показа и для имени каталога.
    pub title: String,
    /// Ссылка на страницу плеера. Размотка делается перед загрузкой:
    /// прямые ссылки живут считанные часы и в очереди бесполезны.
    pub embed_url: String,
    pub status: Status,
    /// Куда сохранён или будет сохранён файл.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub path: PathBuf,
    #[serde(default)]
    pub segments_done: usize,
    #[serde(default)]
    pub segments_total: usize,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
    /// Что стало известно при размотке: качество и метки пропуска. Нужно,
    /// чтобы скачанная серия играла без сети с тем же пропуском заставки
    /// (`docs/PLAYER.md`, этап 4a). У записей старше этого поля — `None`.
    #[serde(default)]
    pub meta: Option<Meta>,
    /// Имя озвучки — для показа в «Загрузках» без сети. У записей старше
    /// этого поля — `None`.
    #[serde(default)]
    pub voiceover: Option<String>,
    /// Качество, выбранное при постановке (диалог «Скачать серии»): высота
    /// кадра, не выше которой брать. `None` — по настройке плеера на момент
    /// загрузки, как у записей старше этого поля.
    #[serde(default)]
    pub quality: Option<u32>,
}

/// Качество и метки скачанной серии.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Meta {
    pub quality: u32,
    /// Опенинг, секунды от начала и до конца.
    pub opening: Option<(f64, f64)>,
    pub ending: Option<(f64, f64)>,
}

impl Entry {
    /// Доля выполненного, 0.0–1.0.
    pub fn fraction(&self) -> f64 {
        if self.segments_total == 0 {
            return 0.0;
        }
        self.segments_done as f64 / self.segments_total as f64
    }
}

/// Что нужно, чтобы поставить серию в очередь.
#[derive(Debug, Clone)]
pub struct Request {
    pub release_id: i64,
    pub voiceover_id: i64,
    pub source_id: i64,
    pub position: i32,
    pub title: String,
    pub embed_url: String,
    /// Имя озвучки, если фронт его знает.
    pub voiceover: Option<String>,
    /// Имя источника («Kodik»), если фронт его знает. Попадает в путь,
    /// только когда без него две записи разных источников одной озвучки
    /// легли бы в один каталог ([`Queue::voice_dir`]).
    pub source: Option<String>,
    /// Желаемое качество; `None` — по настройке плеера.
    pub quality: Option<u32>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Persisted {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    entries: Vec<Entry>,
}

/// Очередь загрузок на диске.
#[derive(Debug)]
pub struct Queue {
    path: PathBuf,
    /// Куда складывать серии.
    root: PathBuf,
    state: Persisted,
}

impl Queue {
    /// То же, что [`Queue::load`], но повреждённый файл откладывается рядом
    /// (`downloads.json.broken`), и очередь начинается пустой: скачанные
    /// файлы на диске целы, а падение на старте не лечится ничем.
    pub fn load_recovering(
        path: impl Into<PathBuf>,
        root: impl Into<PathBuf>,
    ) -> Result<Self, QueueError> {
        let path = path.into();
        let root = root.into();
        match Self::load(&path, &root) {
            Err(QueueError::Malformed { source, .. }) => {
                let aside = path.with_extension("json.broken");
                tracing::error!(%source, aside = %aside.display(), "очередь загрузок повреждена — отложена");
                std::fs::rename(&path, &aside).map_err(|source| QueueError::Write {
                    path: aside.display().to_string(),
                    source,
                })?;
                Ok(Self {
                    path,
                    root,
                    state: Persisted::default(),
                })
            }
            other => other,
        }
    }

    /// Читает очередь. Отсутствующий файл — это пустая очередь, а не ошибка.
    pub fn load(path: impl Into<PathBuf>, root: impl Into<PathBuf>) -> Result<Self, QueueError> {
        let path = path.into();
        let state = match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).map_err(|source| QueueError::Malformed {
                path: path.display().to_string(),
                source,
            })?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Persisted::default(),
            Err(source) => {
                return Err(QueueError::Read {
                    path: path.display().to_string(),
                    source,
                });
            }
        };
        Ok(Self {
            path,
            root: root.into(),
            state,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.state.entries
    }

    /// Каталог, куда складываются серии.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Ставит серию в очередь. Повторный запрос той же серии игнорируется:
    /// нажать «скачать» дважды — обычное дело.
    pub fn enqueue(&mut self, request: Request) -> Result<u64, QueueError> {
        let (id, added) = self.push(request);
        if added {
            self.save()?;
        }
        Ok(id)
    }

    /// Ставит в очередь пачку серий (диалог «Скачать серии») и пишет
    /// очередь на диск один раз. По записи на серию — это полная
    /// перезапись файла и `fsync` на каждую: у релиза в тысячу серий —
    /// десятки секунд под замком очереди.
    ///
    /// Возвращает, сколько записей добавилось; повторы в счёт не идут.
    /// Ошибка записи не откатывает добавленное: в памяти серии уже стоят и
    /// будут качаться, вызывающий обязан сообщить о них интерфейсу.
    pub fn enqueue_many(
        &mut self,
        requests: impl IntoIterator<Item = Request>,
    ) -> Result<usize, QueueError> {
        let mut added = 0;
        for request in requests {
            if self.push(request).1 {
                added += 1;
            }
        }
        if added > 0 {
            self.save()?;
        }
        Ok(added)
    }

    /// Добавляет запись в память, на диск не пишет. Возвращает номер и
    /// признак «добавлена» — у повтора это номер прежней записи и `false`.
    fn push(&mut self, request: Request) -> (u64, bool) {
        if let Some(existing) = self.state.entries.iter().find(|entry| {
            entry.release_id == request.release_id
                && entry.source_id == request.source_id
                && entry.position == request.position
                && !matches!(entry.status, Status::Failed(_))
        }) {
            return (existing.id, false);
        }

        self.state.next_id += 1;
        let id = self.state.next_id;
        let path = self
            .voice_dir(&request)
            .join(format!("{:02} серия.mp4", request.position));

        self.state.entries.push(Entry {
            id,
            release_id: request.release_id,
            voiceover_id: request.voiceover_id,
            source_id: request.source_id,
            position: request.position,
            title: request.title,
            embed_url: request.embed_url,
            status: Status::Queued,
            path,
            segments_done: 0,
            segments_total: 0,
            bytes: 0,
            meta: None,
            voiceover: request.voiceover.filter(|name| !name.trim().is_empty()),
            quality: request.quality,
        });
        (id, true)
    }

    /// Каталог серий одной озвучки: `<название>/<озвучка>`.
    ///
    /// Каталог принадлежит одному источнику. Если в нём уже лежат записи
    /// другого источника той же озвучки (у озвучки бывает и Kodik, и
    /// Sibnet), к имени добавляется источник: «AniDUB, Sibnet». Всегда его
    /// не пишем: почти у всех озвучек источник один, и «, Kodik» в каждом
    /// каталоге — шум для человека в Finder. Решается по каталогу, а не по
    /// серии: иначе серии 1–6 второго источника легли бы в «AniDUB,
    /// Sibnet», а 7–12 — в «AniDUB» к первому.
    ///
    /// Записи до этого правила лежат в `<название>/NN серия.mp4` и хранят
    /// свой путь — их каталог с новым не совпадает и ничему не мешает.
    fn voice_dir(&self, request: &Request) -> PathBuf {
        let release = self.root.join(safe_name(&request.title));
        let voice = clean_name(request.voiceover.as_deref().unwrap_or_default())
            .unwrap_or_else(|| format!("озвучка {}", request.voiceover_id));
        let mut candidates = vec![voice.clone()];
        if let Some(source) = request.source.as_deref().and_then(clean_name) {
            candidates.push(format!("{voice}, {source}"));
        }
        let taken = |dir: &Path| {
            self.state.entries.iter().any(|entry| {
                entry.source_id != request.source_id && entry.path.parent() == Some(dir)
            })
        };
        for name in candidates {
            let dir = release.join(clip(&name));
            if !taken(&dir) {
                return dir;
            }
        }
        // Номер источника уникален: дальше перебирать нечего.
        release.join(clip(&format!("{voice}, источник {}", request.source_id)))
    }

    /// Берёт следующую серию в работу: выбор и отметка «качается» — одним
    /// действием. Порознь (`next_queued`, потом `set_status`) между ними
    /// влезала пауза, и отметка затирала её: серия качалась под надписью
    /// «на паузе».
    ///
    /// Если очередь не записалась, отметка снимается: иначе запись осталась
    /// бы «качается» без задачи и заперла бы очередь до перезапуска.
    pub fn take_next(&mut self) -> Result<Option<Entry>, QueueError> {
        let Some(id) = self.next_queued().map(|entry| entry.id) else {
            return Ok(None);
        };
        self.mark(id, Status::Running);
        if let Err(err) = self.save() {
            self.mark(id, Status::Queued);
            return Err(err);
        }
        Ok(self
            .state
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .cloned())
    }

    fn mark(&mut self, id: u64, status: Status) {
        if let Some(entry) = self.entry_mut(id) {
            entry.status = status;
        }
    }

    /// Следующая серия к загрузке. `None` — очередь пуста или уже занята.
    pub fn next_queued(&self) -> Option<&Entry> {
        if self
            .state
            .entries
            .iter()
            .any(|entry| entry.status == Status::Running)
        {
            // Одна загрузка за раз: параллельные делят полосу и мешают
            // просмотру, а сегменты внутри одной уже качаются окном.
            return None;
        }
        self.state
            .entries
            .iter()
            .find(|entry| entry.status == Status::Queued)
    }

    pub fn set_status(&mut self, id: u64, status: Status) -> Result<(), QueueError> {
        if let Some(entry) = self.entry_mut(id) {
            entry.status = status;
        }
        self.save()
    }

    /// Запоминает качество и метки, которые дала размотка перед загрузкой.
    pub fn set_meta(&mut self, id: u64, meta: Meta) -> Result<(), QueueError> {
        if let Some(entry) = self.entry_mut(id) {
            entry.meta = Some(meta);
        }
        self.save()
    }

    /// Скачанная серия по адресу эмбеда — только готовая и только та, чей
    /// файл ещё на диске: библиотеку чистят и в обход приложения.
    pub fn downloaded(&self, embed_url: &str) -> Option<&Entry> {
        self.state.entries.iter().find(|entry| {
            entry.status == Status::Done && entry.embed_url == embed_url && entry.path.is_file()
        })
    }

    /// Обновляет продвижение. На диск не пишет: это происходит по нескольку
    /// раз в секунду, а терять при перезапуске тут нечего.
    pub fn set_progress(&mut self, id: u64, done: usize, total: usize, bytes: u64) {
        if let Some(entry) = self.entry_mut(id) {
            entry.segments_done = done;
            entry.segments_total = total;
            entry.bytes = bytes;
        }
    }

    /// Убирает запись из очереди. Скачанный файл при этом не трогается —
    /// для него есть отдельное действие.
    pub fn remove(&mut self, id: u64) -> Result<(), QueueError> {
        self.state.entries.retain(|entry| entry.id != id);
        self.save()
    }

    /// Возвращает упавшую запись в очередь.
    pub fn retry(&mut self, id: u64) -> Result<(), QueueError> {
        if let Some(entry) = self.entry_mut(id)
            && matches!(entry.status, Status::Failed(_))
        {
            entry.status = Status::Queued;
            entry.segments_done = 0;
            entry.bytes = 0;
        }
        self.save()
    }

    /// Ставит загрузку на паузу: ждущую или идущую. Продвижение остаётся —
    /// по нему строка показывает долю, а недокачанное на диске дождётся
    /// «Продолжить». Остановить саму задачу — забота приложения.
    /// Возвращает, изменилось ли что-нибудь.
    pub fn pause(&mut self, id: u64) -> Result<bool, QueueError> {
        let changed = self.pause_where(|entry| entry.id == id);
        if changed > 0 {
            self.save()?;
        }
        Ok(changed > 0)
    }

    /// Возвращает загрузку с паузы в очередь. Продвижение не сбрасывается:
    /// загрузчик продолжит с точки сохранения и сам его поправит.
    pub fn resume(&mut self, id: u64) -> Result<bool, QueueError> {
        let changed = self.resume_where(|entry| entry.id == id);
        if changed > 0 {
            self.save()?;
        }
        Ok(changed > 0)
    }

    /// «Приостановить все»: на паузу уходит всё, что ждёт или качается.
    /// Возвращает номера всех записей, ушедших на паузу, — и ждавших тоже:
    /// просьбу остановиться приложение ставит каждой, потому что задача
    /// записи может уже идти, пока запись числится ждущей (её вернули с
    /// паузы раньше, чем задача заметила паузу).
    pub fn pause_all(&mut self) -> Result<Vec<u64>, QueueError> {
        let paused: Vec<u64> = self
            .state
            .entries
            .iter()
            .filter(|entry| matches!(entry.status, Status::Queued | Status::Running))
            .map(|entry| entry.id)
            .collect();
        if self.pause_where(|_| true) > 0 {
            self.save()?;
        }
        Ok(paused)
    }

    /// «Продолжить все»: всё, что на паузе, возвращается в очередь в прежнем
    /// порядке. Возвращает номера возвращённых записей.
    pub fn resume_all(&mut self) -> Result<Vec<u64>, QueueError> {
        let paused: Vec<u64> = self
            .state
            .entries
            .iter()
            .filter(|entry| entry.status == Status::Paused)
            .map(|entry| entry.id)
            .collect();
        if self.resume_where(|_| true) > 0 {
            self.save()?;
        }
        Ok(paused)
    }

    fn pause_where(&mut self, pick: impl Fn(&Entry) -> bool) -> usize {
        let mut changed = 0;
        for entry in &mut self.state.entries {
            if matches!(entry.status, Status::Queued | Status::Running) && pick(entry) {
                entry.status = Status::Paused;
                changed += 1;
            }
        }
        changed
    }

    fn resume_where(&mut self, pick: impl Fn(&Entry) -> bool) -> usize {
        let mut changed = 0;
        for entry in &mut self.state.entries {
            if entry.status == Status::Paused && pick(entry) {
                entry.status = Status::Queued;
                changed += 1;
            }
        }
        changed
    }

    /// Текущее состояние записи. `None` — записи уже нет.
    pub fn status(&self, id: u64) -> Option<&Status> {
        self.state
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.status)
    }

    /// Помечает прерванные загрузки как упавшие.
    ///
    /// Зовётся при старте: запись в состоянии «качается» после перезапуска
    /// означает, что приложение закрыли посреди загрузки.
    pub fn recover_interrupted(&mut self) -> Result<usize, QueueError> {
        let mut count = 0;
        for entry in &mut self.state.entries {
            if entry.status == Status::Running {
                entry.status = Status::Queued;
                entry.segments_done = 0;
                entry.bytes = 0;
                count += 1;
            }
        }
        if count > 0 {
            self.save()?;
        }
        Ok(count)
    }

    fn entry_mut(&mut self, id: u64) -> Option<&mut Entry> {
        self.state.entries.iter_mut().find(|entry| entry.id == id)
    }

    fn save(&self) -> Result<(), QueueError> {
        let json =
            serde_json::to_string_pretty(&self.state).map_err(|source| QueueError::Malformed {
                path: self.path.display().to_string(),
                source,
            })?;
        let fail = |source: std::io::Error| QueueError::Write {
            path: self.path.display().to_string(),
            source,
        };
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(fail)?;
        }
        // Через временный файл: обрыв записи посреди JSON стоил бы всей очереди.
        // `sync_all` до `rename` — иначе при обрыве питания переименование
        // долетает до диска раньше данных, и остаётся пустой файл.
        let temporary = self.path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temporary).map_err(fail)?;
            file.write_all(json.as_bytes()).map_err(fail)?;
            file.sync_all().map_err(fail)?;
        }
        std::fs::rename(&temporary, &self.path).map_err(fail)
    }
}

/// Превращает название в имя каталога.
///
/// Убираются разделители путей и символы, запрещённые в Windows: библиотеку
/// носят на флешке, и имя должно годиться везде.
pub fn safe_name(title: &str) -> String {
    clean_name(title).unwrap_or_else(|| "без названия".to_owned())
}

/// Общее правило имён каталогов: [`safe_name`] без запасного имени.
/// `None` — от имени ничего не осталось.
///
/// Убираются разделители путей и символы, запрещённые в Windows (их же
/// не любят FAT и exFAT на Android), управляющие символы, точки и пробелы
/// в конце.
fn clean_name(name: &str) -> Option<String> {
    const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    let cleaned: String = name
        .chars()
        .map(|c| {
            if FORBIDDEN.contains(&c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clipped = clip(&cleaned);
    (!clipped.is_empty()).then_some(clipped)
}

/// Обрезает имя до 120 знаков и снимает пробелы и точки по краям — и
/// после обрезки тоже: обрезанное по пробелу имя иначе кончалось бы им.
fn clip(name: &str) -> String {
    // Точка и пробел в конце имени на Windows отбрасываются молча.
    let tidy = |s: &str| s.trim().trim_end_matches('.').trim().to_owned();
    // Длинные названия аниме упираются в предел файловой системы.
    let short: String = tidy(name).chars().take(120).collect();
    tidy(&short)
}

/// Ищет скачанные серии на диске.
///
/// Не по очереди, а по файлам: библиотеку могли пополнить или почистить
/// в обход приложения, и показывать надо то, что есть на самом деле.
/// Серии лежат в `<название>/<озвучка>/`, а скачанные до озвучек в пути —
/// прямо в `<название>/`; ищутся оба уровня.
pub fn library(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
        let Ok(items) = std::fs::read_dir(dir) else {
            return;
        };
        for item in items.flatten() {
            let path = item.path();
            if path.is_dir() {
                if depth > 0 {
                    walk(&path, depth - 1, found);
                }
            } else if path.extension().is_some_and(|ext| ext == "mp4") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    let Ok(dirs) = std::fs::read_dir(root) else {
        return found;
    };
    for dir in dirs.flatten() {
        if dir.path().is_dir() {
            walk(&dir.path(), 1, &mut found);
        }
    }
    found.sort();
    found
}

/// Название релиза для файла библиотеки — первый каталог под корнем:
/// у новых серий за ним идёт ещё каталог озвучки, у старых — сразу файл.
pub fn release_dir_name(root: &Path, file: &Path) -> Option<String> {
    file.strip_prefix(root)
        .ok()?
        .components()
        .next()
        .filter(|_| file.parent() != Some(root))
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
}

/// Убирает опустевшие каталоги над удалённым файлом — каталог озвучки,
/// затем релиза, — но не выше корня загрузок и не каталог, куда сейчас
/// пишет загрузка (`busy`): между `create_dir_all` и первым файлом он пуст.
/// Непустой каталог `remove_dir` не трогает, так что посторонние файлы
/// (и `.DS_Store`) каталог сохраняют.
pub fn prune_empty_dirs(file: &Path, root: &Path, busy: impl Fn(&Path) -> bool) {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current == root || !current.starts_with(root) || busy(current) {
            return;
        }
        if std::fs::remove_dir(current).is_err() {
            return;
        }
        dir = current.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(dir: &tempfile::TempDir) -> Queue {
        Queue::load(dir.path().join("queue.json"), dir.path().join("Серии")).unwrap()
    }

    fn request(position: i32) -> Request {
        Request {
            release_id: 17052,
            voiceover_id: 2,
            source_id: 7,
            position,
            title: "Сильнейший герой".into(),
            embed_url: "https://kodikplayer.com/seria/1/abc/720p".into(),
            voiceover: Some("AniLibria".into()),
            source: Some("Kodik".into()),
            quality: None,
        }
    }

    #[test]
    fn missing_file_means_empty_queue() {
        let dir = tempfile::tempdir().unwrap();
        assert!(open(&dir).entries().is_empty());
    }

    #[test]
    fn enqueued_series_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = open(&dir);
        first.enqueue(request(1)).unwrap();
        first.enqueue(request(2)).unwrap();

        let second = open(&dir);
        assert_eq!(second.entries().len(), 2);
        assert_eq!(second.entries()[1].position, 2);
    }

    #[test]
    fn enqueueing_twice_does_not_duplicate() {
        // Нажать «скачать» дважды — обычное дело.
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let first = queue.enqueue(request(1)).unwrap();
        let again = queue.enqueue(request(1)).unwrap();
        assert_eq!(first, again);
        assert_eq!(queue.entries().len(), 1);
    }

    #[test]
    fn failed_series_can_be_queued_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let id = queue.enqueue(request(1)).unwrap();
        queue
            .set_status(id, Status::Failed("CDN молчит".into()))
            .unwrap();

        // Повторный запрос упавшей создаёт новую запись, а не возвращает старую.
        let another = queue.enqueue(request(1)).unwrap();
        assert_ne!(another, id);
        assert_eq!(queue.entries().len(), 2);
    }

    #[test]
    fn retry_returns_a_failed_entry_to_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let id = queue.enqueue(request(1)).unwrap();
        queue.set_progress(id, 10, 100, 1024);
        queue
            .set_status(id, Status::Failed("обрыв".into()))
            .unwrap();

        queue.retry(id).unwrap();
        let entry = &queue.entries()[0];
        assert_eq!(entry.status, Status::Queued);
        assert_eq!(entry.segments_done, 0, "продвижение должно сброситься");
    }

    #[test]
    fn only_one_download_runs_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let first = queue.enqueue(request(1)).unwrap();
        queue.enqueue(request(2)).unwrap();

        assert_eq!(queue.next_queued().map(|e| e.id), Some(first));
        queue.set_status(first, Status::Running).unwrap();
        assert!(
            queue.next_queued().is_none(),
            "пока одна качается, вторую брать нельзя"
        );

        queue.set_status(first, Status::Done).unwrap();
        assert!(queue.next_queued().is_some());
    }

    #[test]
    fn interrupted_downloads_return_to_the_queue_on_start() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let id = queue.enqueue(request(1)).unwrap();
        queue.set_status(id, Status::Running).unwrap();
        queue.set_progress(id, 50, 100, 1024);

        // Перезапуск: запись осталась «качается», хотя никто её не качает.
        let mut restarted = open(&dir);
        assert_eq!(restarted.recover_interrupted().unwrap(), 1);
        assert_eq!(restarted.entries()[0].status, Status::Queued);
        assert_eq!(restarted.entries()[0].segments_done, 0);
    }

    #[test]
    fn paused_download_waits_and_keeps_its_progress() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let first = queue.enqueue(request(1)).unwrap();
        let second = queue.enqueue(request(2)).unwrap();
        queue.set_status(first, Status::Running).unwrap();
        queue.set_progress(first, 37, 100, 4096);

        assert!(queue.pause(first).unwrap());
        assert_eq!(queue.status(first), Some(&Status::Paused));
        // Пауза освобождает место следующей, а сама в работу не идёт.
        assert_eq!(queue.next_queued().map(|e| e.id), Some(second));

        // Перезапуск: пауза и доля на месте, в очередь сама не вернулась.
        let mut restarted = open(&dir);
        assert_eq!(restarted.recover_interrupted().unwrap(), 0);
        let entry = &restarted.entries()[0];
        assert_eq!(entry.status, Status::Paused);
        assert_eq!((entry.segments_done, entry.segments_total), (37, 100));

        assert!(restarted.resume(first).unwrap());
        let entry = &restarted.entries()[0];
        assert_eq!(entry.status, Status::Queued);
        assert_eq!(entry.segments_done, 37, "продвижение с паузы не теряется");
        assert_eq!(restarted.next_queued().map(|e| e.id), Some(first));
    }

    #[test]
    fn pause_touches_only_waiting_and_running() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let done = queue.enqueue(request(1)).unwrap();
        let failed = queue.enqueue(request(2)).unwrap();
        queue.set_status(done, Status::Done).unwrap();
        queue
            .set_status(failed, Status::Failed("обрыв".into()))
            .unwrap();

        assert!(!queue.pause(done).unwrap());
        assert!(!queue.pause(failed).unwrap());
        assert!(!queue.resume(done).unwrap(), "с паузы снимают только паузу");
        assert_eq!(queue.status(done), Some(&Status::Done));
        assert!(matches!(queue.status(failed), Some(Status::Failed(_))));
    }

    #[test]
    fn pause_all_and_resume_all_keep_the_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let first = queue.enqueue(request(1)).unwrap();
        let second = queue.enqueue(request(2)).unwrap();
        let third = queue.enqueue(request(3)).unwrap();
        queue.set_status(first, Status::Running).unwrap();
        queue.set_status(third, Status::Done).unwrap();

        // Просьба остановиться нужна каждой, кто ушёл на паузу.
        assert_eq!(queue.pause_all().unwrap(), vec![first, second]);
        assert!(queue.next_queued().is_none(), "на паузе качать нечего");
        assert_eq!(queue.status(third), Some(&Status::Done));

        assert_eq!(queue.resume_all().unwrap(), vec![first, second]);
        assert_eq!(queue.next_queued().map(|e| e.id), Some(first));
    }

    #[test]
    fn batch_is_enqueued_at_once_and_skips_repeats() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        queue.enqueue(request(2)).unwrap();

        let added = queue
            .enqueue_many([request(1), request(2), request(3), request(3)])
            .unwrap();
        assert_eq!(added, 2, "вторая уже стояла, третья названа дважды");
        let positions: Vec<i32> = open(&dir).entries().iter().map(|e| e.position).collect();
        assert_eq!(positions, vec![2, 1, 3], "пачка дошла до диска");

        // Пачка из одних повторов ничего не пишет и не добавляет.
        assert_eq!(queue.enqueue_many([request(1)]).unwrap(), 0);
    }

    #[test]
    fn batch_stays_in_memory_when_the_disk_refuses() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        // Временный файл очереди занят каталогом — запись не пройдёт.
        std::fs::create_dir_all(dir.path().join("queue.json.tmp")).unwrap();

        let outcome = queue.enqueue_many([request(1), request(2)]);
        assert!(matches!(outcome, Err(QueueError::Write { .. })));
        assert_eq!(
            queue.entries().len(),
            2,
            "серии стоят и будут качаться — интерфейс обязан о них узнать"
        );
    }

    #[test]
    fn taking_the_next_marks_it_running_in_one_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let first = queue.enqueue(request(1)).unwrap();
        let second = queue.enqueue(request(2)).unwrap();

        let taken = queue.take_next().unwrap().expect("есть что качать");
        assert_eq!((taken.id, &taken.status), (first, &Status::Running));
        assert_eq!(open(&dir).entries()[0].status, Status::Running);
        assert!(queue.take_next().unwrap().is_none(), "одна за раз");

        // Пауза до взятия: приостановленную не берут, берут следующую.
        queue.set_status(first, Status::Done).unwrap();
        queue.pause(second).unwrap();
        assert!(queue.take_next().unwrap().is_none());
    }

    #[test]
    fn failed_take_leaves_the_entry_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let id = queue.enqueue(request(1)).unwrap();
        std::fs::create_dir_all(dir.path().join("queue.json.tmp")).unwrap();

        assert!(queue.take_next().is_err());
        assert_eq!(
            queue.status(id),
            Some(&Status::Queued),
            "«качается» без задачи заперло бы очередь"
        );
    }

    #[test]
    fn paused_series_is_not_queued_twice() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let id = queue.enqueue(request(1)).unwrap();
        queue.pause(id).unwrap();
        assert_eq!(queue.enqueue(request(1)).unwrap(), id);
        assert_eq!(queue.entries().len(), 1);
    }

    #[test]
    fn requested_quality_survives_restart_and_old_entries_have_none() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let mut ask = request(1);
        ask.quality = Some(480);
        queue.enqueue(ask).unwrap();
        assert_eq!(open(&dir).entries()[0].quality, Some(480));

        // Запись, сохранённая до появления поля, читается без него.
        let old = r#"{"next_id":1,"entries":[{"id":1,"release_id":1,"voiceover_id":2,
            "source_id":3,"position":1,"title":"Т","embed_url":"https://k/1",
            "status":{"state":"queued"},"path":"/т/01 серия.mp4"}]}"#;
        let path = dir.path().join("old.json");
        std::fs::write(&path, old).unwrap();
        let queue = Queue::load(&path, dir.path()).unwrap();
        assert_eq!(queue.entries()[0].quality, None);
    }

    #[test]
    fn path_is_built_from_title_voiceover_and_position() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        queue.enqueue(request(7)).unwrap();
        let path = &queue.entries()[0].path;
        assert!(
            path.ends_with("Серии/Сильнейший герой/AniLibria/07 серия.mp4"),
            "{path:?}"
        );
    }

    #[test]
    fn voiceover_name_is_cleaned_like_the_title() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let mut ask = request(1);
        ask.voiceover = Some(" Dream Cast / JAM: «ТВ»?.. ".into());
        queue.enqueue(ask).unwrap();
        let voice = queue.entries()[0].path.parent().unwrap().file_name();
        assert_eq!(voice.unwrap(), "Dream Cast   JAM  «ТВ»");

        // Без имени озвучки — её номер, а не общий каталог для всех.
        let mut ask = request(2);
        ask.voiceover = Some("  ".into());
        queue.enqueue(ask).unwrap();
        assert!(queue.entries()[1].path.ends_with("озвучка 2/02 серия.mp4"));
    }

    #[test]
    fn two_voiceovers_of_one_episode_get_different_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        queue.enqueue(request(3)).unwrap();
        let mut other = request(3);
        other.voiceover_id = 5;
        other.source_id = 11;
        other.voiceover = Some("AniDUB".into());
        queue.enqueue(other).unwrap();

        let paths: Vec<&PathBuf> = queue.entries().iter().map(|e| &e.path).collect();
        assert_eq!(paths.len(), 2, "это разные записи");
        assert_ne!(paths[0], paths[1]);
        assert!(paths[1].ends_with("Сильнейший герой/AniDUB/03 серия.mp4"));
    }

    #[test]
    fn second_source_of_one_voiceover_gets_its_own_directory() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        queue.enqueue(request(1)).unwrap();
        let sibnet = |position| {
            let mut ask = request(position);
            ask.source_id = 8;
            ask.source = Some("Sibnet".into());
            ask
        };
        // И та же серия, и та, которой у первого источника ещё нет, — в
        // каталог второго: серии одного источника не делятся между двумя.
        queue.enqueue(sibnet(1)).unwrap();
        queue.enqueue(sibnet(2)).unwrap();
        // Первый источник по-прежнему пишет в свой каталог.
        queue.enqueue(request(2)).unwrap();

        // Имени источника фронт не дал — различает номер.
        let mut nameless = request(1);
        nameless.source_id = 9;
        nameless.source = None;
        queue.enqueue(nameless).unwrap();

        let ends = |index: usize, tail: &str| queue.entries()[index].path.ends_with(tail);
        assert!(ends(0, "Сильнейший герой/AniLibria/01 серия.mp4"));
        assert!(ends(1, "Сильнейший герой/AniLibria, Sibnet/01 серия.mp4"));
        assert!(ends(2, "Сильнейший герой/AniLibria, Sibnet/02 серия.mp4"));
        assert!(ends(3, "Сильнейший герой/AniLibria/02 серия.mp4"));
        assert!(ends(4, "AniLibria, источник 9/01 серия.mp4"));
    }

    #[test]
    fn entries_with_the_old_path_keep_it_and_are_not_queued_again() {
        // Записи до озвучек в пути: `<название>/NN серия.mp4`.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Серии");
        let old = root.join("Сильнейший герой/01 серия.mp4");
        let saved = serde_json::json!({"next_id": 1, "entries": [{
            "id": 1, "release_id": 17052, "voiceover_id": 2, "source_id": 7,
            "position": 1, "title": "Сильнейший герой",
            "embed_url": "https://kodikplayer.com/seria/1/abc/720p",
            "status": {"state": "done"}, "path": old,
        }]});
        std::fs::write(dir.path().join("queue.json"), saved.to_string()).unwrap();
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, b"mp4").unwrap();

        let mut queue = open(&dir);
        // Та же серия того же источника — это она, а не новая загрузка.
        assert_eq!(queue.enqueue(request(1)).unwrap(), 1);
        assert_eq!(queue.entries().len(), 1);
        assert_eq!(queue.entries()[0].path, old, "путь записи не переписан");
        assert_eq!(
            queue
                .downloaded("https://kodikplayer.com/seria/1/abc/720p")
                .map(|e| e.id),
            Some(1),
            "и играет с прежнего места"
        );
        // Новая серия того же релиза — уже в каталог озвучки.
        queue.enqueue(request(2)).unwrap();
        assert!(
            queue.entries()[1]
                .path
                .ends_with("Сильнейший герой/AniLibria/02 серия.mp4")
        );
        // Библиотека видит оба уровня, название — первый каталог.
        std::fs::create_dir_all(queue.entries()[1].path.parent().unwrap()).unwrap();
        std::fs::write(&queue.entries()[1].path, b"mp4").unwrap();
        let found = library(&root);
        assert_eq!(found.len(), 2, "{found:?}");
        for file in &found {
            assert_eq!(
                release_dir_name(&root, file).as_deref(),
                Some("Сильнейший герой")
            );
        }
    }

    #[test]
    fn forbidden_characters_leave_the_directory_name() {
        // Такие символы Windows не принимает, а библиотеку носят на флешке.
        assert_eq!(safe_name("Аниме: часть 2/3"), "Аниме  часть 2 3");
        assert_eq!(safe_name("  "), "без названия");
        assert_eq!(safe_name("Название."), "Название");
        assert_eq!(safe_name("\u{7}...").as_str(), "без названия");
        assert_eq!(safe_name(&"я".repeat(300)).chars().count(), 120);
        // Обрезка по пробелу не оставляет его в конце.
        let long = format!("{} хвост", "я".repeat(119));
        assert_eq!(safe_name(&long), "я".repeat(119));
    }

    #[test]
    fn pruning_removes_emptied_directories_up_to_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Серии");
        let voice = root.join("Аниме/AniDUB");
        std::fs::create_dir_all(&voice).unwrap();
        std::fs::create_dir_all(root.join("Другое/AniDUB")).unwrap();
        let file = voice.join("01 серия.mp4");

        // Пока загрузка пишет в каталог, он не трогается.
        prune_empty_dirs(&file, &root, |dir| dir == voice);
        assert!(voice.is_dir());

        // Рядом с озвучкой лежит старая серия — релиз остаётся.
        std::fs::write(root.join("Аниме/01 серия.mp4"), b"x").unwrap();
        prune_empty_dirs(&file, &root, |_| false);
        assert!(!voice.exists() && root.join("Аниме").is_dir());

        std::fs::remove_file(root.join("Аниме/01 серия.mp4")).unwrap();
        prune_empty_dirs(&root.join("Аниме/01 серия.mp4"), &root, |_| false);
        assert!(!root.join("Аниме").exists());
        assert!(root.is_dir(), "корень загрузок не удаляется");
        assert!(root.join("Другое/AniDUB").is_dir(), "соседи не тронуты");
    }

    #[test]
    fn corrupted_queue_is_set_aside_on_recovering_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.json");
        std::fs::write(&path, "").unwrap();
        let queue = Queue::load_recovering(&path, dir.path()).unwrap();
        assert!(queue.entries().is_empty());
        assert!(dir.path().join("queue.json.broken").is_file());
    }

    #[test]
    fn corrupted_queue_is_reported_not_silently_dropped() {
        // Молча терять очередь на несколько часов загрузок нельзя.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.json");
        std::fs::write(&path, "{это не json").unwrap();
        assert!(matches!(
            Queue::load(&path, dir.path()),
            Err(QueueError::Malformed { .. })
        ));
    }

    #[test]
    fn library_lists_mp4_files_from_disk() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Серии");
        std::fs::create_dir_all(root.join("Аниме")).unwrap();
        std::fs::write(root.join("Аниме/01 серия.mp4"), b"x").unwrap();
        std::fs::write(root.join("Аниме/02 серия.mp4"), b"x").unwrap();
        // Незаконченное и посторонние файлы в библиотеку не попадают.
        std::fs::write(root.join("Аниме/03 серия.mp4.part"), b"x").unwrap();
        std::fs::write(root.join("Аниме/обложка.jpg"), b"x").unwrap();

        // Серия в каталоге озвучки находится тоже, глубже — уже нет.
        std::fs::create_dir_all(root.join("Аниме/AniDUB/глубже")).unwrap();
        std::fs::write(root.join("Аниме/AniDUB/04 серия.mp4"), b"x").unwrap();
        std::fs::write(root.join("Аниме/AniDUB/глубже/05 серия.mp4"), b"x").unwrap();
        // Файл прямо в корне — не серия релиза.
        std::fs::write(root.join("сам по себе.mp4"), b"x").unwrap();

        let found = library(&root);
        assert_eq!(found.len(), 3, "нашлось: {found:?}");
        assert!(found[0].ends_with("01 серия.mp4"));
        assert!(found[2].ends_with("AniDUB/04 серия.mp4"));
    }

    #[test]
    fn library_of_a_missing_directory_is_empty() {
        assert!(library(Path::new("/такого/каталога/нет")).is_empty());
    }

    #[test]
    fn downloaded_finds_only_finished_episodes_still_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = open(&dir);
        let mut ask = request(7);
        ask.embed_url = "https://kodik.example/seria/7".into();
        let id = queue.enqueue(ask).unwrap();
        let embed = "https://kodik.example/seria/7";

        assert!(
            queue.downloaded(embed).is_none(),
            "в очереди — ещё не скачано"
        );
        queue.set_status(id, Status::Done).unwrap();
        assert!(queue.downloaded(embed).is_none(), "файла на диске нет");

        let path = queue.entries()[0].path.clone();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"mp4").unwrap();
        assert_eq!(queue.downloaded(embed).map(|entry| entry.id), Some(id));
        assert!(queue.downloaded("https://kodik.example/seria/8").is_none());

        let meta = Meta {
            quality: 720,
            opening: Some((5.0, 20.0)),
            ending: None,
        };
        queue.set_meta(id, meta.clone()).unwrap();
        // Метки переживают перезапуск: без сети взять их больше негде.
        assert_eq!(
            open(&dir).downloaded(embed).and_then(|e| e.meta.clone()),
            Some(meta)
        );
    }
}
