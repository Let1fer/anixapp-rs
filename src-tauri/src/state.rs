//! Состояние приложения: то, что живёт всё время работы и разделяется командами.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anix_api::Client;
use anix_config::{Account, SecretStore, Store};
use anix_download::queue::Queue;
use anix_proxy::Proxy;
use tokio::sync::{Mutex, RwLock};

/// Сколько ждём токен, прежде чем уйти в сеть анонимно.
const AUTH_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Всё, к чему обращаются команды моста.
pub struct App {
    /// Клиент API. За `RwLock`, потому что токен меняется при входе и выходе.
    api: RwLock<Client>,
    /// Отдельный HTTP-клиент для резолверов: у них свои заголовки и своя
    /// политика редиректов, мешать их с клиентом API незачем.
    http: reqwest::Client,
    proxy: Proxy,
    store: Mutex<Store>,
    /// Очередь под обычным мьютексом, а не под асинхронным.
    ///
    /// Продвижение сообщается синхронным колбэком из середины загрузки, и
    /// `block_on` там означает панику «Cannot start a runtime from within
    /// a runtime». Держать этот замок через `await` **нельзя** — все обращения
    /// короткие и заканчиваются в том же выражении.
    queue: std::sync::Mutex<Queue>,
    /// Флаги отмены по идентификатору загрузки.
    ///
    /// Отмена приходит из интерфейса, а проверяется внутри загрузки, поэтому
    /// нужен разделяемый флаг, а не возврат значения.
    cancellations: std::sync::Mutex<BTreeMap<u64, Arc<AtomicBool>>>,
    /// Подставлен ли уже сохранённый токен.
    ///
    /// Чтение из связки ключей вынесено из запуска: на macOS система может
    /// показать модальный запрос доступа (он появляется заново после каждой
    /// пересборки — у бинарника меняется подпись) и ждать ответа сколько
    /// угодно. Раньше на этом застревал весь запуск: окна не было, лог
    /// обрывался на строке про настройки, и снаружи это выглядело зависанием.
    /// Теперь окно и прокси поднимаются сразу, а запросы к API ждут вот
    /// этого флага — иначе первый же уйдёт анонимным и «мои списки» окажутся
    /// пустыми на ровном месте.
    authorized: tokio::sync::watch::Sender<bool>,
    /// Ссылка `anixart://`, которую фронт ещё не забрал.
    ///
    /// При холодном старте событие уходит раньше, чем вебвью успевает
    /// подписаться, и пропадает. Поэтому ссылка лежит здесь, пока фронт не
    /// спросит `take_deep_link` на старте; в работающее окно она доходит
    /// событием, и фронт очищает слот сам.
    pending_link: std::sync::Mutex<Option<anix_api::DeepLink>>,
    /// Регистрация или восстановление, ждущие код из письма.
    ///
    /// Здесь, а не во фронте: второй шаг повторяет первый целиком (логин,
    /// почта, пароль, `hash`), и фронт иначе держал бы пароль в памяти всё
    /// время, пока человек идёт за письмом. Так он присылает только код.
    /// Не переживает перезапуск — и не должен: пароль на диск не пишется.
    pending_auth: std::sync::Mutex<Option<PendingAuth>>,
    /// Размотки серий по адресу эмбеда — смена качества и повтор не ходят
    /// к видеохосту заново, пока ссылка свежая.
    playables: std::sync::Mutex<crate::bridge::playback::PlayableCache>,
    /// Начало эндинга в конце серии по ключу прогресса. Его знает
    /// `playback_layout`, а нужен он записи прогресса: с ним «досмотрено»
    /// считается так же, как в плеере.
    endings: std::sync::Mutex<BTreeMap<String, f64>>,
    /// Серий подряд, включённых автопереходом без единого действия человека.
    /// Живёт в приложении, а не в плеере: плеер пересоздаётся с экраном, а
    /// «Вы ещё смотрите?» считает серии, а не экраны.
    autoplays: std::sync::atomic::AtomicU32,
}

impl App {
    /// Откладывает ссылку до запроса фронта. Новая замещает старую: открыть
    /// надо то, что просили последним.
    pub fn stash_link(&self, link: anix_api::DeepLink) {
        if let Ok(mut slot) = self.pending_link.lock() {
            *slot = Some(link);
        }
    }

    /// Отдаёт отложенную ссылку — один раз.
    pub fn take_link(&self) -> Option<anix_api::DeepLink> {
        self.pending_link
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Собирает состояние: читает настройки, подставляет сохранённый токен,
    /// поднимает прокси.
    pub async fn start(
        config_path: PathBuf,
        secrets: Box<dyn SecretStore>,
        downloads_dir: PathBuf,
        // Куда прокси складывает уменьшенные картинки; `None` — без кэша.
        cache_dir: Option<PathBuf>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        // Повреждённый файл не роняет запуск — откладывается рядом.
        let store = Store::load_recovering(&config_path, secrets)?;

        // Каталог загрузок можно переназначить в настройках.
        let downloads_root = store
            .settings()
            .downloads_dir
            .clone()
            .map(PathBuf::from)
            .unwrap_or(downloads_dir);
        let queue_path = config_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("downloads.json");
        let queue = Queue::load_recovering(queue_path, downloads_root)?;

        // Токен здесь не читаем: см. поле `authorized`.
        let mut builder = Client::builder().base_url(store.settings().base_url.clone());
        // Сохранённые ответы вместо сети — только для самопроверки (ADR-016):
        // `ANIX_CASSETTE=replay:<каталог>` или `record:<каталог>`. Ставит его
        // `scripts/smoke.sh`; в обычном запуске переменной нет.
        if let Ok(value) = std::env::var("ANIX_CASSETTE") {
            match anix_api::Cassette::parse(&value) {
                Some(cassette) => {
                    log::warn!(
                        "кассета API: {:?} из {}",
                        cassette.mode(),
                        cassette.dir().display()
                    );
                    builder = builder.cassette(cassette);
                }
                None => log::error!("ANIX_CASSETTE не разобрана: {value}"),
            }
        }
        let api = builder.build()?;

        // Кэш картинок: постеры приезжают вчетверо больше, чем показываются
        // (замеры в docs/UX.md), а без кэша каждый запуск качает их заново.
        let proxy = match cache_dir {
            Some(dir) => Proxy::start_with_cache(dir.join("images")).await?,
            None => Proxy::start().await?,
        };
        log::info!("прокси слушает 127.0.0.1:{}", proxy.port());

        Ok(Self {
            api: RwLock::new(api),
            // Размотка и сегменты загрузок: молчащий узел CDN не должен
            // держать серию вечно. Общего таймаута нет — сегмент на
            // медленной сети качается дольше любого разумного предела, —
            // только на соединение и на тишину между байтами.
            http: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .read_timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            proxy,
            store: Mutex::new(store),
            queue: std::sync::Mutex::new(queue),
            cancellations: std::sync::Mutex::new(BTreeMap::new()),
            authorized: tokio::sync::watch::Sender::new(false),
            pending_link: std::sync::Mutex::new(None),
            pending_auth: std::sync::Mutex::new(None),
            playables: std::sync::Mutex::new(Default::default()),
            endings: std::sync::Mutex::new(BTreeMap::new()),
            autoplays: std::sync::atomic::AtomicU32::new(0),
        })
    }

    /// Подставляет сохранённый токен и открывает запросы к API.
    ///
    /// Зовётся сразу после `start` и работает в фоне: обращение к системному
    /// хранилищу может ждать ответа пользователя.
    pub fn restore_token(self: &Arc<Self>, handle: tauri::AppHandle) {
        let app = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            app.load_token().await;
            // Экраны, нарисованные до ответа системы, показывают «не вошли»
            // и чужие данные не подставляют — пусть перечитают себя.
            let _ = tauri::Emitter::emit(&handle, "auth://ready", ());
        });
    }

    /// Само чтение токена, без окна и без фона.
    ///
    /// Отдельно от `restore_token` не ради красоты: `AppHandle` бывает только
    /// у живого приложения, и без этого шва ни один тест не может привести
    /// состояние в то же положение, в каком его застаёт команда моста —
    /// токен прочитан, запросы открыты.
    pub async fn load_token(&self) {
        let started = std::time::Instant::now();
        // Замок над настройками держим ровно до чтения: под ним стоит
        // каждая команда моста, а связка ключей может ждать человека.
        let (tokens, active) = {
            let store = self.store().await;
            (store.tokens(), store.settings().active_account)
        };
        let token = match active {
            // Синхронное обращение к связке ключей внутри асинхронной
            // задачи: оно занимает рабочий поток, но остальные продолжают
            // крутиться.
            Some(id) => tokens.get(id),
            None => Ok(None),
        };
        match token {
            Ok(token) => {
                let known = token.is_some();
                self.api.write().await.set_token(token);
                if started.elapsed() > std::time::Duration::from_secs(2) {
                    log::info!(
                        "токен ждали {:.0} с — похоже, система спрашивала разрешение",
                        started.elapsed().as_secs_f32()
                    );
                }
                log::info!(
                    "{}",
                    if known {
                        "токен подставлен"
                    } else {
                        "сохранённого токена нет, работаем анонимно"
                    }
                );
            }
            // Отказ хранилища — не повод не работать: анонимно доступен
            // и каталог, и поиск, и страница релиза.
            Err(error) => log::warn!("токен не прочитан, работаем анонимно: {error}"),
        }
        self.authorized.send_replace(true);
    }

    /// Вошли ли мы на самом деле.
    ///
    /// Не по записи аккаунта в настройках: токен лежит отдельно (ADR-014) и
    /// может быть недоступен — файл удалён, секреты выключены (`ANIX_SECRETS=off`).
    /// Ждёт подстановки токена, как и любой запрос к API: до неё ответ «нет»
    /// означал бы всего лишь «спросили раньше фоновой задачи».
    pub async fn signed_in(&self) -> bool {
        self.api().await.signed_in()
    }

    /// Клиент API для чтения.
    ///
    /// Ждёт, пока подставлен сохранённый токен (см. поле `authorized`).
    ///
    /// Отдаёт копию, а не замок: `Client` дешёво копируется (внутри — `Arc`),
    /// а замок, удержанный на время запроса, ставил вход и выход в очередь
    /// за ним — и честный `RwLock` следом за ждущим писателем останавливал
    /// все остальные запросы приложения.
    pub async fn api(&self) -> Client {
        let wait = async {
            let mut ready = self.authorized.subscribe();
            while !*ready.borrow_and_update() {
                // Отправитель живёт столько же, сколько состояние: ошибка тут
                // означала бы, что ждать больше нечего.
                if ready.changed().await.is_err() {
                    break;
                }
            }
        };
        // Ждём не вечно. Модальный запрос доступа к связке ключей может
        // висеть, пока человек не подойдёт к машине, и всё это время
        // приложение показывало бы пустой каталог с вертушкой. Каталог,
        // поиск и страница релиза работают анонимно; личные разделы без
        // токена честно ответят отказом, а не пустотой.
        if tokio::time::timeout(AUTH_WAIT, wait).await.is_err() {
            log::warn!(
                "токен не подставлен за {} с — запрос уходит анонимно",
                AUTH_WAIT.as_secs()
            );
        }
        self.api.read().await.clone()
    }

    /// Кэш размоток. Держать замок через `await` нельзя — все обращения
    /// короткие.
    pub fn playables(&self) -> std::sync::MutexGuard<'_, crate::bridge::playback::PlayableCache> {
        self.playables
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Запоминает начало эндинга серии (или забывает, если его нет).
    pub fn remember_ending(
        &self,
        release_id: i64,
        source_id: i64,
        position: i32,
        start: Option<f64>,
    ) {
        let key = anix_config::progress_key(release_id, source_id, position);
        let mut endings = self
            .endings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match start {
            Some(start) => endings.insert(key, start),
            None => endings.remove(&key),
        };
    }

    /// Счётчик автопереходов подряд.
    pub fn autoplays(&self) -> &std::sync::atomic::AtomicU32 {
        &self.autoplays
    }

    /// Начало эндинга серии, если `playback_layout` его сообщал.
    pub fn ending_for(&self, release_id: i64, source_id: i64, position: i32) -> Option<f64> {
        let key = anix_config::progress_key(release_id, source_id, position);
        self.endings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&key)
            .copied()
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn proxy(&self) -> &Proxy {
        &self.proxy
    }

    pub async fn store(&self) -> tokio::sync::MutexGuard<'_, Store> {
        self.store.lock().await
    }

    /// Очередь загрузок.
    ///
    /// Отравленный мьютекс не повод падать: под ним обычная структура,
    /// паника в чужом потоке не могла оставить её противоречивой.
    pub fn queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Флаг отмены для загрузки. Создаётся при первом обращении.
    pub fn cancellation(&self, id: u64) -> Arc<AtomicBool> {
        Arc::clone(
            self.cancellations
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .entry(id)
                .or_insert_with(|| Arc::new(AtomicBool::new(false))),
        )
    }

    /// Кладёт начатую регистрацию или восстановление.
    pub fn set_pending_auth(&self, pending: Option<PendingAuth>) {
        *self
            .pending_auth
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = pending;
    }

    /// Начатая регистрация или восстановление — копией.
    pub fn pending_auth(&self) -> Option<PendingAuth> {
        self.pending_auth
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Забывает флаг отмены: загрузка закончилась или её повторяют.
    /// Без этого флаг оставался `true` до перезапуска, и «Повторить» после
    /// «Отменить» падал на первом же сегменте с «загрузка отменена».
    pub fn forget_cancellation(&self, id: u64) {
        self.cancellations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&id);
    }

    /// Просит загрузку прерваться.
    pub fn cancel(&self, id: u64) {
        self.cancellation(id)
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Запоминает вход: токен в хранилище секретов, аккаунт в настройки,
    /// и он же подставляется в клиент API.
    pub async fn sign_in(
        &self,
        account: Account,
        token: String,
    ) -> Result<(), anix_config::ConfigError> {
        self.store().await.remember_account(account, &token)?;
        self.api.write().await.set_token(Some(token));
        Ok(())
    }

    /// Новый токен того же аккаунта — после смены пароля прежний не годится.
    pub async fn replace_token(&self, token: String) -> Result<(), anix_config::ConfigError> {
        let account = self.store().await.settings().active().cloned();
        if let Some(account) = account {
            self.store().await.remember_account(account, &token)?;
        }
        self.api.write().await.set_token(Some(token));
        Ok(())
    }

    /// Забывает аккаунт и переключает клиент на токен следующего, если он есть.
    pub async fn sign_out(&self, account_id: i64) -> Result<(), anix_config::ConfigError> {
        let mut store = self.store().await;
        store.forget_account(account_id)?;
        let next = store.active_token()?;
        drop(store);
        self.api.write().await.set_token(next);
        Ok(())
    }
}

/// Какой путь ждёт код из письма.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFlow {
    SignUp,
    Restore,
}

/// Начатая регистрация или восстановление. У восстановления `login` — то,
/// что человек ввёл («никнейм или почта»), почты нет, а пароль приходит
/// только на втором шаге вместе с кодом.
#[derive(Clone)]
pub struct PendingAuth {
    pub flow: AuthFlow,
    pub login: String,
    pub email: String,
    pub password: String,
    pub hash: String,
}

// Пароль в отладочный вывод не попадает (ADR-014): `Debug` руками.
impl std::fmt::Debug for PendingAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingAuth")
            .field("flow", &self.flow)
            .field("login", &self.login)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod pending_auth_tests {
    use super::*;

    #[test]
    fn password_is_not_in_debug_output() {
        let pending = PendingAuth {
            flow: AuthFlow::SignUp,
            login: "кто-то".into(),
            email: "a@b.c".into(),
            password: "секрет-123".into(),
            hash: "h".into(),
        };
        let text = format!("{pending:?}");
        assert!(!text.contains("секрет-123"), "{text}");
        assert!(!text.contains("a@b.c"), "почта тоже личное: {text}");
    }
}
