//! Файл настроек плюс хранилище секретов.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::error::ConfigError;
use crate::secrets::SecretStore;
use crate::settings::{
    Account, Progress, Selection, Settings, Unfinished, parse_progress_key, progress_key,
};

/// Настройки на диске и токены в системном хранилище.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    settings: Settings,
    secrets: Arc<dyn SecretStore>,
}

/// Чтение токенов в обход замка над настройками.
///
/// Обращение к системной связке ключей может ждать ответа пользователя
/// (macOS показывает запрос доступа, когда бинарник сменился). Держать всё
/// это время замок над `Store` нельзя: под ним стоит каждая команда моста.
#[derive(Debug, Clone)]
pub struct Tokens {
    secrets: Arc<dyn SecretStore>,
}

impl Tokens {
    /// Токен аккаунта.
    pub fn get(&self, account_id: i64) -> Result<Option<String>, ConfigError> {
        self.secrets.get(&token_key(account_id))
    }
}

/// Что записать о просмотре. Отметку времени ставит [`Store::set_progress`].
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressUpdate {
    pub seconds: f64,
    pub duration: Option<f64>,
    pub voiceover_id: i64,
    /// Название и постер кэшируются, чтобы экран «Продолжить» открывался
    /// без похода в API.
    pub title: String,
    pub image: Option<String>,
    /// Начало эндинга в конце серии — его знает ядро по меткам серии.
    pub ending_start: Option<f64>,
}

/// Число, если оно пригодно для записи. NaN и бесконечность — нет.
fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

/// Текущее время в секундах эпохи.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        // Системные часы левее 1970 — не повод падать; порядок просто съедет.
        .unwrap_or(0)
}

/// Ключ токена в хранилище секретов.
/// Сколько запросов держим в истории поиска.
const SEARCH_HISTORY_LIMIT: usize = 12;

fn token_key(account_id: i64) -> String {
    format!("token:{account_id}")
}

impl Store {
    /// Читает настройки. Отсутствующий файл — это не ошибка, а первый запуск.
    pub fn load(
        path: impl Into<PathBuf>,
        secrets: Box<dyn SecretStore>,
    ) -> Result<Self, ConfigError> {
        let path = path.into();
        let settings = match std::fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).map_err(|source| ConfigError::Malformed {
                path: path.display().to_string(),
                source,
            })?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.display().to_string(),
                    source,
                });
            }
        };
        Ok(Self {
            path,
            settings,
            secrets: Arc::from(secrets),
        })
    }

    /// То же, что [`Store::load`], но повреждённый файл не останавливает
    /// запуск: он откладывается рядом (`settings.json.broken`, прежний
    /// отложенный заменяется) и приложение стартует с настройками по
    /// умолчанию. Молча ничего не затирается — испорченный файл остаётся
    /// на диске, и об этом пишется в лог.
    ///
    /// Нужен затем, что падение на старте не лечится ничем, кроме ручного
    /// удаления файла: так и вышло на эмуляторе, убитом посреди записи
    /// (2026-11-03).
    pub fn load_recovering(
        path: impl Into<PathBuf>,
        secrets: Box<dyn SecretStore>,
    ) -> Result<Self, ConfigError> {
        let path = path.into();
        let secrets: Arc<dyn SecretStore> = Arc::from(secrets);
        match Self::load(&path, Box::new(SharedSecrets(Arc::clone(&secrets)))) {
            Err(ConfigError::Malformed { source, .. }) => {
                let aside = path.with_extension("json.broken");
                tracing::error!(
                    %source,
                    aside = %aside.display(),
                    "файл настроек повреждён — отложен, запуск с настройками по умолчанию"
                );
                std::fs::rename(&path, &aside).map_err(|source| ConfigError::Write {
                    path: aside.display().to_string(),
                    source,
                })?;
                Ok(Self {
                    path,
                    settings: Settings::default(),
                    secrets,
                })
            }
            other => other,
        }
    }

    /// Хранилище секретов само по себе — чтобы читать токен, не держа замок
    /// над настройками. См. [`Tokens`].
    pub fn tokens(&self) -> Tokens {
        Tokens {
            secrets: Arc::clone(&self.secrets),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Меняет настройки и сразу сохраняет их.
    ///
    /// Сохранение внутри, а не отдельным вызовом: забытый `save` — это молча
    /// потерянная настройка, которую замечают через недели.
    pub fn update(&mut self, edit: impl FnOnce(&mut Settings)) -> Result<(), ConfigError> {
        edit(&mut self.settings);
        self.save()
    }

    fn save(&self) -> Result<(), ConfigError> {
        // Не `expect`: serde_json отказывается сериализовать NaN и бесконечность,
        // а в прогресс они попадают легко — `video.currentTime` до загрузки
        // метаданных равен NaN. Ронять приложение из-за этого нельзя.
        let json = serde_json::to_string_pretty(&self.settings)
            .map_err(|source| ConfigError::Serialize { source })?;
        write_atomically(&self.path, &json)
    }

    /// Токен аккаунта.
    pub fn token(&self, account_id: i64) -> Result<Option<String>, ConfigError> {
        self.secrets.get(&token_key(account_id))
    }

    /// Токен активного аккаунта.
    pub fn active_token(&self) -> Result<Option<String>, ConfigError> {
        match self.settings.active_account {
            Some(id) => self.token(id),
            None => Ok(None),
        }
    }

    /// Запоминает поисковый запрос: свежие первыми, без повторов.
    ///
    /// Ограничение — не украшение: файл настроек читается на каждом запуске,
    /// и складывать в него всю историю поиска незачем.
    pub fn remember_search(&mut self, query: &str) -> Result<(), ConfigError> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(());
        }
        let query = query.to_owned();
        self.update(|settings| {
            settings
                .search_history
                .retain(|saved| !same_query(saved, &query));
            settings.search_history.insert(0, query);
            settings.search_history.truncate(SEARCH_HISTORY_LIMIT);
        })
    }

    /// Забывает историю поиска целиком.
    pub fn clear_search_history(&mut self) -> Result<(), ConfigError> {
        self.update(|settings| settings.search_history.clear())
    }

    /// Возвращает очищенную историю («Очищено · Отменить»). Запросы,
    /// набранные после очистки, остаются первыми: отмена не стирает то,
    /// что человек успел сделать после.
    pub fn restore_search_history(&mut self, queries: &[String]) -> Result<(), ConfigError> {
        self.update(|settings| {
            for query in queries {
                let query = query.trim();
                let taken = settings
                    .search_history
                    .iter()
                    .any(|saved| same_query(saved, query));
                if !query.is_empty() && !taken {
                    settings.search_history.push(query.to_owned());
                }
            }
            settings.search_history.truncate(SEARCH_HISTORY_LIMIT);
        })
    }

    /// Закрывает подсказку или возвращает её обратно.
    ///
    /// Обе стороны одной командой: без возврата подсказку нельзя показать
    /// снова — ни человеку, передумавшему её закрывать, ни самопроверке,
    /// которой иначе хватило бы одного прогона.
    pub fn set_hint_dismissed(&mut self, key: &str, dismissed: bool) -> Result<(), ConfigError> {
        let key = key.trim();
        if key.is_empty() {
            return Ok(());
        }
        if self
            .settings
            .dismissed_hints
            .iter()
            .any(|saved| saved == key)
            == dismissed
        {
            return Ok(());
        }
        let key = key.to_owned();
        self.update(|settings| {
            if dismissed {
                settings.dismissed_hints.push(key);
            } else {
                settings.dismissed_hints.retain(|saved| *saved != key);
            }
        })
    }

    /// Добавляет или обновляет аккаунт и делает его активным.
    pub fn remember_account(&mut self, account: Account, token: &str) -> Result<(), ConfigError> {
        self.secrets.set(&token_key(account.id), token)?;
        let id = account.id;
        self.update(|settings| {
            match settings.accounts.iter_mut().find(|a| a.id == id) {
                Some(existing) => *existing = account,
                None => settings.accounts.push(account),
            }
            settings.active_account = Some(id);
        })
    }

    /// Докуда досмотрена серия.
    pub fn progress(&self, release_id: i64, source_id: i64, position: i32) -> Option<Progress> {
        self.settings
            .progress
            .get(&progress_key(release_id, source_id, position))
            .cloned()
    }

    /// Озвучка и источник, в которых открыть релиз (фаза G): выбранные
    /// явно в прошлый раз, иначе те, где смотрели последнюю серию. `None` —
    /// не помним или память выключена.
    pub fn selection(&self, release_id: i64) -> Option<Selection> {
        if !self.settings.remember_selection {
            return None;
        }
        if let Some(chosen) = self.settings.selections.get(&release_id.to_string()) {
            return Some(*chosen);
        }
        self.settings
            .progress
            .iter()
            .filter_map(|(key, progress)| {
                let (release, source, _) = parse_progress_key(key)?;
                (release == release_id && progress.voiceover_id != 0).then_some((
                    progress.updated_at,
                    progress.voiceover_id,
                    source,
                ))
            })
            .max_by_key(|(at, _, _)| *at)
            .map(|(_, voiceover_id, source)| Selection {
                voiceover_id,
                source_id: Some(source),
            })
    }

    /// Запоминает явный выбор озвучки и источника. С выключенной памятью
    /// ничего не пишет: выключил — значит, не хочет, чтобы помнили.
    pub fn remember_selection(
        &mut self,
        release_id: i64,
        selection: Selection,
    ) -> Result<(), ConfigError> {
        if !self.settings.remember_selection
            || self.settings.selections.get(&release_id.to_string()) == Some(&selection)
        {
            return Ok(());
        }
        self.update(|settings| {
            settings
                .selections
                .insert(release_id.to_string(), selection);
        })
    }

    /// Прогресс по всем сериям одного источника: номер серии → отметка.
    pub fn progress_for_source(&self, release_id: i64, source_id: i64) -> Vec<(i32, Progress)> {
        self.settings
            .progress
            .iter()
            .filter_map(|(key, progress)| {
                let (release, source, position) = parse_progress_key(key)?;
                (release == release_id && source == source_id).then(|| (position, progress.clone()))
            })
            .collect()
    }

    /// Незаконченные серии, свежие сначала.
    ///
    /// По одной записи на релиз: показывать в списке пять серий одного тайтла
    /// бессмысленно, нужна только та, на которой остановились.
    pub fn unfinished(&self, limit: usize) -> Vec<Unfinished> {
        let mut entries: Vec<(&String, &Progress)> = self
            .settings
            .progress
            .iter()
            .filter(|(_, progress)| progress.is_resumable())
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.1.updated_at));

        let mut seen = std::collections::BTreeSet::new();
        entries
            .into_iter()
            .filter_map(|(key, progress)| {
                let (release_id, source_id, position) = parse_progress_key(key)?;
                seen.insert(release_id).then(|| Unfinished {
                    release_id,
                    voiceover_id: progress.voiceover_id,
                    source_id,
                    position,
                    seconds: progress.seconds,
                    duration: progress.duration,
                    title: progress.title.clone(),
                    image: progress.image.clone(),
                })
            })
            .take(limit)
            .collect()
    }

    /// Запоминает, докуда досмотрели.
    ///
    /// Отметку времени ставит сам: вызывающему незачем знать про часы, а без неё
    /// список «Продолжить» нечем упорядочить.
    pub fn set_progress(
        &mut self,
        release_id: i64,
        source_id: i64,
        position: i32,
        update: ProgressUpdate,
    ) -> Result<(), ConfigError> {
        let key = progress_key(release_id, source_id, position);
        let progress = Progress {
            // NaN и бесконечность приезжают из плеера, пока он не знает
            // длительность. Считаем их отсутствием данных, а не ошибкой:
            // показывать пользователю диалог из-за этого не за что.
            seconds: finite(update.seconds).unwrap_or(0.0),
            duration: update.duration.and_then(finite),
            updated_at: now(),
            voiceover_id: update.voiceover_id,
            title: update.title,
            image: update.image,
            ending_start: update.ending_start.and_then(finite),
        };
        self.update(|settings| {
            settings.progress.insert(key, progress);
        })
    }

    /// Забывает аккаунт вместе с токеном.
    pub fn forget_account(&mut self, account_id: i64) -> Result<(), ConfigError> {
        self.secrets.delete(&token_key(account_id))?;
        self.update(|settings| {
            settings.accounts.retain(|a| a.id != account_id);
            if settings.active_account == Some(account_id) {
                // Переключаемся на любой оставшийся, иначе выходим совсем.
                settings.active_account = settings.accounts.first().map(|a| a.id);
            }
        })
    }
}

/// Пишет через временный файл и переименование.
///
/// Прямая запись оставила бы обрезанный JSON, если приложение упадёт или
/// система выключится посреди сохранения, — и следующий запуск начался бы
/// с потери всех настроек.
fn write_atomically(path: &Path, contents: &str) -> Result<(), ConfigError> {
    let fail = |source: std::io::Error| ConfigError::Write {
        path: path.display().to_string(),
        source,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(fail)?;
    }
    let temporary = path.with_extension("json.tmp");
    // `sync_all` до `rename`: иначе при обрыве питания (или убитом
    // эмуляторе) переименование долетает до диска раньше данных, и вместо
    // настроек остаётся пустой файл — f2fs и ext4 так умеют.
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&temporary).map_err(fail)?;
        file.write_all(contents.as_bytes()).map_err(fail)?;
        file.sync_all().map_err(fail)?;
    }
    std::fs::rename(&temporary, path).map_err(fail)
}

/// Общее хранилище секретов под видом своего — чтобы `load_recovering`
/// мог отдать его `load` и оставить себе.
#[derive(Debug)]
struct SharedSecrets(Arc<dyn SecretStore>);

impl SecretStore for SharedSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError> {
        self.0.get(key)
    }
    fn set(&self, key: &str, value: &str) -> Result<(), ConfigError> {
        self.0.set(key, value)
    }
    fn delete(&self, key: &str) -> Result<(), ConfigError> {
        self.0.delete(key)
    }
}

/// Один и тот же запрос без оглядки на регистр — и кириллицы тоже:
/// `eq_ignore_ascii_case` держал «Наруто» и «наруто» двумя записями.
fn same_query(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    fn store(dir: &tempfile::TempDir) -> Store {
        Store::load(
            dir.path().join("settings.json"),
            Box::new(MemoryStore::new()),
        )
        .unwrap()
    }

    fn account(id: i64) -> Account {
        Account {
            id,
            login: format!("user{id}"),
            avatar: None,
        }
    }

    #[test]
    fn missing_file_means_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        assert_eq!(store.settings().preferred_quality, 1080);
        assert!(store.settings().accounts.is_empty());
    }

    #[test]
    fn cleared_search_history_comes_back_after_newer_queries() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.remember_search("наруто").unwrap();
        store.remember_search("ван пис").unwrap();
        let before = store.settings().search_history.clone();
        store.clear_search_history().unwrap();
        store.remember_search("Наруто").unwrap();
        store.restore_search_history(&before).unwrap();
        assert_eq!(store.settings().search_history, ["Наруто", "ван пис"]);
    }

    #[test]
    fn settings_survive_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        store.update(|s| s.preferred_quality = 720).unwrap();

        let reloaded = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        assert_eq!(reloaded.settings().preferred_quality, 720);
    }

    #[test]
    fn partial_file_fills_missing_fields_with_defaults() {
        // Файл от предыдущей версии, где половины полей ещё не существовало.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"preferred_quality": 480}"#).unwrap();

        let store = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        assert_eq!(store.settings().preferred_quality, 480);
        assert_eq!(store.settings().ui_zoom, 100);
        assert_eq!(store.settings().base_url, Settings::default().base_url);
    }

    #[test]
    fn token_never_reaches_the_settings_file() {
        // Главный инвариант крейта. В anixapp токен лежит в открытом auth.json.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        store
            .remember_account(account(7), "очень-секретный-токен")
            .unwrap();

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("очень-секретный-токен"),
            "токен утёк в настройки:\n{raw}"
        );
        assert!(raw.contains("user7"), "аккаунт должен сохраниться:\n{raw}");
        assert_eq!(
            store.active_token().unwrap().as_deref(),
            Some("очень-секретный-токен")
        );
    }

    #[test]
    fn dismissed_hint_is_remembered_and_can_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.set_hint_dismissed("schedule", true).unwrap();
        // Повтор ничего не дублирует: список ключей, а не журнал нажатий.
        store.set_hint_dismissed("schedule", true).unwrap();
        assert_eq!(store.settings().dismissed_hints, vec!["schedule"]);

        let reloaded = Store::load(
            dir.path().join("settings.json"),
            Box::new(MemoryStore::new()),
        )
        .expect("настройки читаются");
        assert_eq!(reloaded.settings().dismissed_hints, vec!["schedule"]);

        store.set_hint_dismissed("schedule", false).unwrap();
        assert!(store.settings().dismissed_hints.is_empty());
    }

    #[test]
    fn remembering_the_same_account_twice_updates_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.remember_account(account(7), "первый").unwrap();
        let renamed = Account {
            login: "переименован".into(),
            ..account(7)
        };
        store.remember_account(renamed, "второй").unwrap();

        assert_eq!(store.settings().accounts.len(), 1);
        assert_eq!(store.settings().active().unwrap().login, "переименован");
        assert_eq!(store.active_token().unwrap().as_deref(), Some("второй"));
    }

    #[test]
    fn forgetting_active_account_switches_to_another() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.remember_account(account(1), "т1").unwrap();
        store.remember_account(account(2), "т2").unwrap();
        assert_eq!(store.settings().active_account, Some(2));

        store.forget_account(2).unwrap();
        assert_eq!(store.settings().active_account, Some(1));
        assert_eq!(store.token(2).unwrap(), None, "токен должен быть удалён");
    }

    #[test]
    fn forgetting_the_last_account_logs_out() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.remember_account(account(1), "т").unwrap();
        store.forget_account(1).unwrap();
        assert_eq!(store.settings().active_account, None);
        assert!(store.active_token().unwrap().is_none());
    }

    fn watched(seconds: f64, duration: Option<f64>) -> ProgressUpdate {
        ProgressUpdate {
            seconds,
            duration,
            voiceover_id: 2,
            title: "Наруто".into(),
            image: None,
            ending_start: None,
        }
    }

    fn progress(seconds: f64, duration: Option<f64>) -> Progress {
        Progress {
            seconds,
            duration,
            updated_at: 0,
            voiceover_id: 0,
            title: String::new(),
            image: None,
            ending_start: None,
        }
    }

    /// Прогресс с заданной отметкой времени: часы в тестах не годятся.
    fn stamped(updated_at: i64, seconds: f64) -> Progress {
        Progress {
            updated_at,
            ..progress(seconds, Some(1440.0))
        }
    }

    #[test]
    fn progress_survives_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        store
            .set_progress(609, 7, 3, watched(421.5, Some(1440.0)))
            .unwrap();

        let reloaded = Store::load(&path, Box::new(MemoryStore::new())).unwrap();
        let saved = reloaded.progress(609, 7, 3).expect("прогресс сохранён");
        assert_eq!(saved.seconds, 421.5);
        assert_eq!(saved.title, "Наруто");
        assert_eq!(saved.voiceover_id, 2, "озвучка нужна, чтобы открыть серию");
        assert!(saved.is_resumable());
        assert!(saved.updated_at > 0, "отметка времени должна проставиться");
    }

    #[test]
    fn non_finite_progress_is_stored_as_absent_not_crashing() {
        // `video.currentTime` до загрузки метаданных равен NaN, а serde_json
        // отказывается сериализовать NaN — раньше это роняло приложение.
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);

        store
            .set_progress(1, 1, 1, watched(f64::NAN, Some(f64::INFINITY)))
            .expect("запись не должна падать");

        let saved = store.progress(1, 1, 1).unwrap();
        assert_eq!(saved.seconds, 0.0);
        assert_eq!(saved.duration, None);
        assert!(!saved.is_resumable(), "нулевую позицию продолжать нечего");

        // И файл читается обратно.
        let reloaded = Store::load(
            dir.path().join("settings.json"),
            Box::new(MemoryStore::new()),
        )
        .unwrap();
        assert_eq!(reloaded.progress(1, 1, 1).unwrap().seconds, 0.0);
    }

    #[test]
    fn progress_is_scoped_to_release_source_and_episode() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.set_progress(609, 7, 1, watched(100.0, None)).unwrap();

        // Другой источник или другая серия — другой прогресс.
        assert!(store.progress(609, 8, 1).is_none());
        assert!(store.progress(609, 7, 2).is_none());
        assert!(store.progress(610, 7, 1).is_none());
        assert_eq!(store.progress(609, 7, 1).unwrap().seconds, 100.0);
    }

    #[test]
    fn finished_episode_is_not_offered_to_resume() {
        // Досмотрено до титров — предлагать «продолжить» бессмысленно.
        assert!(progress(1400.0, Some(1440.0)).is_finished());
        assert!(!progress(1400.0, Some(1440.0)).is_resumable());

        // Первые полминуты тоже не запоминаем.
        assert!(!progress(12.0, Some(1440.0)).is_resumable());

        assert!(progress(700.0, Some(1440.0)).is_resumable());
    }

    #[test]
    fn progress_without_duration_is_resumable_but_never_finished() {
        // Нативный путь плеера может не сообщить длительность.
        assert!(!progress(700.0, None).is_finished());
        assert!(progress(700.0, None).is_resumable());
    }

    #[test]
    fn unfinished_lists_recent_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store
            .settings
            .progress
            .insert("1:1:1".into(), stamped(100, 300.0));
        store
            .settings
            .progress
            .insert("2:1:1".into(), stamped(300, 300.0));
        store
            .settings
            .progress
            .insert("3:1:1".into(), stamped(200, 300.0));

        let ids: Vec<i64> = store.unfinished(10).iter().map(|u| u.release_id).collect();
        assert_eq!(ids, vec![2, 3, 1]);
    }

    #[test]
    fn unfinished_keeps_one_episode_per_release() {
        // Показывать пять серий одного тайтла бессмысленно — нужна последняя.
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        for (key, updated_at) in [("609:7:1", 100), ("609:7:2", 200), ("609:7:3", 150)] {
            store
                .settings
                .progress
                .insert(key.into(), stamped(updated_at, 300.0));
        }

        let list = store.unfinished(10);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].position, 2, "должна остаться самая свежая серия");
    }

    #[test]
    fn unfinished_skips_finished_and_respects_limit() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store
            .settings
            .progress
            .insert("1:1:1".into(), stamped(100, 1430.0));
        store
            .settings
            .progress
            .insert("2:1:1".into(), stamped(200, 300.0));
        store
            .settings
            .progress
            .insert("3:1:1".into(), stamped(300, 300.0));

        assert_eq!(store.unfinished(10).len(), 2, "досмотренное не показываем");
        assert_eq!(store.unfinished(1).len(), 1);
    }

    #[test]
    fn progress_for_source_filters_by_release_and_source() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        for key in ["609:7:1", "609:7:2", "609:8:1", "610:7:1", "битый"] {
            store
                .settings
                .progress
                .insert(key.into(), stamped(1, 300.0));
        }

        let mut positions: Vec<i32> = store
            .progress_for_source(609, 7)
            .into_iter()
            .map(|(position, _)| position)
            .collect();
        positions.sort_unstable();
        assert_eq!(positions, vec![1, 2]);
    }

    #[test]
    fn malformed_progress_keys_are_ignored() {
        // Файл мог быть отредактирован руками — падать из-за этого нельзя.
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store
            .settings
            .progress
            .insert("мусор".into(), stamped(9, 300.0));
        store
            .settings
            .progress
            .insert("1:1:1".into(), stamped(5, 300.0));

        let list = store.unfinished(10);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].release_id, 1);
    }

    #[test]
    fn corrupted_file_is_reported_not_silently_reset() {
        // Молча затирать чужие настройки нельзя: там может быть список аккаунтов.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{это не json").unwrap();
        assert!(matches!(
            Store::load(&path, Box::new(MemoryStore::new())),
            Err(ConfigError::Malformed { .. })
        ));
    }

    #[test]
    fn corrupted_file_is_set_aside_on_recovering_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // Так выглядит файл после обрыва посреди записи без `fsync`.
        std::fs::write(&path, "").unwrap();
        let store = Store::load_recovering(&path, Box::new(MemoryStore::new())).unwrap();
        assert_eq!(store.settings(), &Settings::default());
        let aside = dir.path().join("settings.json.broken");
        assert!(aside.is_file(), "испорченный файл отложен, а не стёрт");
        assert!(!path.exists(), "на его месте ничего нет до первой записи");
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        store.update(|s| s.ui_zoom = 125).unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "остался мусор: {leftovers:?}");
    }

    #[test]
    fn selection_prefers_explicit_choice_then_last_watched() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = store(&dir);
        assert_eq!(
            store.selection(609),
            None,
            "ничего не смотрели и не выбирали"
        );

        let watched = |voiceover_id| ProgressUpdate {
            seconds: 10.0,
            duration: Some(1400.0),
            voiceover_id,
            title: "Тест".into(),
            image: None,
            ending_start: None,
        };
        store.set_progress(609, 7, 1, watched(2)).unwrap();
        assert_eq!(
            store.selection(609),
            Some(Selection {
                voiceover_id: 2,
                source_id: Some(7)
            }),
            "по последней серии"
        );

        let chosen = Selection {
            voiceover_id: 5,
            source_id: None,
        };
        store.remember_selection(609, chosen).unwrap();
        assert_eq!(
            store.selection(609),
            Some(chosen),
            "явный выбор важнее истории"
        );
        assert_eq!(store.selection(17052), None, "чужой релиз не задет");

        store
            .update(|settings| settings.remember_selection = false)
            .unwrap();
        assert_eq!(store.selection(609), None, "память выключена");
        store
            .remember_selection(
                609,
                Selection {
                    voiceover_id: 9,
                    source_id: None,
                },
            )
            .unwrap();
        store
            .update(|settings| settings.remember_selection = true)
            .unwrap();
        assert_eq!(
            store.selection(609),
            Some(chosen),
            "с выключенной памятью не пишем"
        );
    }
}
