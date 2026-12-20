//! HTTP-сервер прокси.
//!
//! URL имеет вид `http://127.0.0.1:<port>/<token>/<scheme>/<host>/<путь>?<query>`.
//! Такая форма выбрана намеренно: структура пути повторяет структуру origin, поэтому
//! относительные ссылки внутри HLS-манифеста разрешаются сами и манифест не надо
//! переписывать.
//!
//! Ограничение: абсолютные ссылки на другой хост внутри манифеста пройдут мимо прокси
//! и уедут без подменённых заголовков. Для kodik это не встречается (сегменты
//! относительные); общий случай закрывается перезаписью манифеста в фазе 1.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use tokio::net::TcpListener;
use url::Url;

use crate::documents::{self, Documents};
use crate::images;
use crate::local::{self, LocalFiles};
use crate::rules;

#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("не удалось занять порт на 127.0.0.1: {0}")]
    Bind(#[source] std::io::Error),
    #[error("не удалось определить адрес прокси: {0}")]
    LocalAddr(#[source] std::io::Error),
    #[error("не удалось создать HTTP-клиент: {0}")]
    Client(#[source] reqwest::Error),
}

/// Сколько раз пытаться достучаться до апстрима.
///
/// Грани CDN kodik нестабильны: часть 302 уходит на узел, который висит или рвёт
/// соединение, и это не зависит от заголовков (замеры в `docs/API.md`).
/// Каждая попытка получает новый 302, то есть с высокой вероятностью другую грань.
const MAX_ATTEMPTS: u32 = 3;

/// Ожидание установки соединения.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Ожидание очередной порции данных.
///
/// Именно per-read, а не на весь запрос: серия весит сотни мегабайт, и общий
/// таймаут обрывал бы нормальную загрузку.
///
/// Пять секунд, а не больше: основной CDN Anixart соединяется мгновенно, но
/// потом молчит по двадцать секунд (замер в `docs/API.md`), и `connect_timeout`
/// такое не ловит. Пока не сработает этот таймаут, прокси не уйдёт на зеркало,
/// а пользователь смотрит на пустой постер. Для медиа пять секунд без единого
/// байта — это уже затык, который стоит перезапросить.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Заголовки ответа, которые имеет смысл прокинуть клиенту.
/// Всё остальное отбрасываем: hop-by-hop, куки и заголовки сжатия, которое
/// reqwest уже развернул.
const PASS_THROUGH: &[header::HeaderName] = &[
    header::CONTENT_TYPE,
    header::CONTENT_LENGTH,
    header::CONTENT_RANGE,
    header::ACCEPT_RANGES,
    header::LAST_MODIFIED,
    header::ETAG,
    header::CACHE_CONTROL,
];

/// Поиск правила по хосту. Вынесено в тип, чтобы тесты могли подставить
/// свою таблицу — реальная ключуется по доменам, а тестовый апстрим живёт
/// на 127.0.0.1.
pub type RuleLookup = fn(&str) -> Option<rules::HostRule>;

/// Сколько байт картинок прокси отдал и сколько раз.
///
/// Считаем здесь, а не во фронте: Resource Timing в WKWebView отдаёт нули
/// для чужого источника даже с `Timing-Allow-Origin`, а проверять ресайз
/// надо числом, а не ощущением.
#[derive(Debug, Default)]
pub struct ImageStats {
    pub bytes: std::sync::atomic::AtomicU64,
    pub count: std::sync::atomic::AtomicU64,
    pub from_cache: std::sync::atomic::AtomicU64,
    /// Ширина → (байты, штуки). Общее среднее смешивает постер карточки
    /// с обложкой «Обзора» в 720 и баннером профиля в 1280 — и о весе
    /// страницы каталога ничего не говорит.
    pub by_width: std::sync::Mutex<std::collections::BTreeMap<u32, (u64, u64)>>,
    /// Сколько картинок записано в кэш — счётчик для обрезки.
    pub written: std::sync::atomic::AtomicU64,
}

struct Inner {
    token: String,
    client: reqwest::Client,
    lookup: RuleLookup,
    /// Куда складывать уменьшенные картинки. `None` — кэша нет, ресайз всё
    /// равно работает: это ускоряет показ, но не является его условием.
    cache_dir: Option<std::path::PathBuf>,
    stats: Arc<ImageStats>,
    /// Скачанные файлы, которые ядро разрешило отдать (`local.rs`).
    local: Arc<LocalFiles>,
    /// Документы, составленные ядром (`documents.rs`).
    documents: Arc<Documents>,
}

/// Работающий прокси. Живёт, пока жив хендл: при уходе из области видимости
/// tokio-задача сервера снимается.
#[derive(Debug)]
pub struct Proxy {
    port: u16,
    token: String,
    task: tokio::task::JoinHandle<()>,
    stats: Arc<ImageStats>,
    local: Arc<LocalFiles>,
    documents: Arc<Documents>,
    /// Каталог кэша картинок — для размера и очистки в настройках.
    cache_dir: Option<std::path::PathBuf>,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Proxy {
    /// Поднимает прокси на 127.0.0.1 со случайным портом и случайным токеном сессии.
    pub async fn start() -> Result<Self, ProxyError> {
        Self::start_with(rules::rule_for, None).await
    }

    /// То же, но с кэшем картинок на диске.
    pub async fn start_with_cache(cache_dir: std::path::PathBuf) -> Result<Self, ProxyError> {
        Self::start_with(rules::rule_for, Some(cache_dir)).await
    }

    /// То же, но с собственной таблицей правил. Нужно тестам.
    pub async fn start_with_rules(lookup: RuleLookup) -> Result<Self, ProxyError> {
        Self::start_with(lookup, None).await
    }

    async fn start_with(
        lookup: RuleLookup,
        cache_dir: Option<std::path::PathBuf>,
    ) -> Result<Self, ProxyError> {
        let token = uuid::Uuid::new_v4().simple().to_string();
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .map_err(ProxyError::Client)?;

        if let Some(dir) = &cache_dir {
            // Промах кэша не смертелен, поэтому неудача создания каталога —
            // повод для записи в лог, а не для отказа запускаться.
            if let Err(error) = std::fs::create_dir_all(dir) {
                tracing::warn!(%error, "кэш картинок недоступен, работаем без него");
            }
            // Обрезка на старте — в фоне: каталог может быть большим.
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || {
                let freed = images::trim(&dir, images::CACHE_LIMIT);
                if freed > 0 {
                    tracing::info!(freed, "кэш картинок обрезан до потолка");
                }
            });
        }

        let stats = Arc::new(ImageStats::default());
        let local = Arc::new(LocalFiles::default());
        let documents = Arc::new(Documents::default());
        let cache_copy = cache_dir.clone();
        let inner = Arc::new(Inner {
            token: token.clone(),
            client,
            lookup,
            cache_dir,
            stats: Arc::clone(&stats),
            local: Arc::clone(&local),
            documents: Arc::clone(&documents),
        });
        let app = Router::new()
            .fallback(handle)
            .with_state(Arc::clone(&inner));

        // Порт 0 — ядро выдаёт свободный. Слушаем только loopback.
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .map_err(ProxyError::Bind)?;
        let port = listener.local_addr().map_err(ProxyError::LocalAddr)?.port();

        let task = tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, app).await {
                tracing::error!(%err, "прокси остановился");
            }
        });

        tracing::info!(port, "прокси запущен");
        Ok(Self {
            port,
            token,
            task,
            stats,
            local,
            documents,
            cache_dir: cache_copy,
        })
    }

    /// Сколько байт картинок отдано, сколько штук и сколько из кэша.
    pub fn image_stats(&self) -> (u64, u64, u64) {
        use std::sync::atomic::Ordering::Relaxed;
        (
            self.stats.bytes.load(Relaxed),
            self.stats.count.load(Relaxed),
            self.stats.from_cache.load(Relaxed),
        )
    }

    /// Байты и штуки картинок по ширине ресайза, по возрастанию ширины.
    pub fn image_stats_by_width(&self) -> Vec<(u32, u64, u64)> {
        self.stats
            .by_width
            .lock()
            .map(|map| map.iter().map(|(w, (b, c))| (*w, *b, *c)).collect())
            .unwrap_or_default()
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Префикс, из которого фронт собирает проксированные адреса сам.
    ///
    /// Нужен для `<img src>`: команда моста асинхронна, а атрибут надо
    /// подставить сразу. Токен сессии при этом попадает в вебвью — это
    /// свои, а защищаемся мы от чужих страниц в системе.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/{}", self.port, self.token)
    }

    /// Размер кэша картинок: байты и число файлов. Без кэша — нули.
    pub fn image_cache_usage(&self) -> (u64, u64) {
        let Some(dir) = &self.cache_dir else {
            return (0, 0);
        };
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| entry.metadata().ok())
                    .filter(std::fs::Metadata::is_file)
                    .fold((0, 0), |(bytes, files), meta| {
                        (bytes + meta.len(), files + 1)
                    })
            })
            .unwrap_or((0, 0))
    }

    /// Удаляет картинки из кэша. Возвращает освобождённые байты. Каталог
    /// остаётся: прокси продолжает в него писать.
    pub fn clear_image_cache(&self) -> u64 {
        let Some(dir) = &self.cache_dir else {
            return 0;
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let meta = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
                std::fs::remove_file(entry.path()).ok().map(|()| meta.len())
            })
            .sum()
    }

    /// Какие скачанные файлы прокси вправе отдать.
    pub fn local_files(&self) -> &LocalFiles {
        &self.local
    }

    /// Адрес скачанного файла под номером `id`. Отвечать по нему прокси
    /// будет, только если ядро разрешило номер в [`Proxy::local_files`].
    pub fn local_url(&self, id: u64) -> String {
        format!("http://127.0.0.1:{}/{}/local/{id}", self.port, self.token)
    }

    /// Кладёт документ, составленный ядром, и возвращает его адрес.
    pub fn document_url(&self, body: String, content_type: &'static str) -> String {
        let id = self.documents.put(body, content_type);
        format!("http://127.0.0.1:{}/{}/doc/{id}", self.port, self.token)
    }

    /// Проксированный URL для `target`.
    pub fn url_for(&self, target: &Url) -> String {
        let prefix = format!("{}://", target.scheme());
        let rest = target
            .as_str()
            .strip_prefix(&prefix)
            .unwrap_or(target.as_str());
        format!(
            "http://127.0.0.1:{}/{}/{}/{}",
            self.port,
            self.token,
            target.scheme(),
            rest
        )
    }
}

/// Разбирает `/<токен>/<вид>/<номер>`: `local/` — скачанный файл,
/// `doc/` — документ ядра.
fn parse_numbered<'a>(uri: &'a Uri, kind: &str) -> Option<(&'a str, u64)> {
    let (token, rest) = uri.path().trim_start_matches('/').split_once('/')?;
    let id = rest.strip_prefix(kind)?.parse().ok()?;
    Some((token, id))
}

/// Разбирает путь `/<токен>[/img/<ширина>]/<схема>/<хост>/<путь>`.
fn parse_path(uri: &Uri) -> Option<(&str, Option<u32>, Url)> {
    let (token, rest) = uri.path().trim_start_matches('/').split_once('/')?;
    // Режим картинки: ширина показа, а не оригинала.
    let (width, rest) = match rest.strip_prefix("img/") {
        Some(tail) => {
            let (value, tail) = tail.split_once('/')?;
            (Some(value.parse::<u32>().ok()?), tail)
        }
        None => (None, rest),
    };
    let (scheme, rest) = rest.split_once('/')?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let mut target = format!("{scheme}://{rest}");
    if let Some(query) = uri.query() {
        target.push('?');
        target.push_str(query);
    }
    Url::parse(&target).ok().map(|url| (token, width, url))
}

/// Отдаёт картинку уменьшенной и, если есть куда, кладёт в кэш.
///
/// Диапазоны здесь не поддерживаются намеренно: картинку берут целиком,
/// а Range усложнил бы кэш ради ничего.
async fn serve_image(
    state: &Arc<Inner>,
    method: &Method,
    target: &Url,
    rule: &rules::HostRule,
    requested_width: u32,
) -> Response {
    let width = images::normalize_width(requested_width);
    let cached = state
        .cache_dir
        .as_ref()
        .map(|dir| images::cache_path(dir, target.as_str(), width));

    // Пустой файл — не попадание: так выглядит запись, оборванная до
    // атомарной записи (`images::store`).
    if let Some(path) = &cached
        && let Ok(bytes) = tokio::fs::read(path).await
        && !bytes.is_empty()
    {
        let touched = path.clone();
        tokio::task::spawn_blocking(move || images::touch(&touched));
        state
            .stats
            .from_cache
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        count_image(state, bytes.len(), width);
        return image_response(bytes, "HIT");
    }

    let upstream = match send_with_retry(state, method, target, rule, None).await {
        Ok(response) => response,
        Err(reason) => {
            tracing::warn!(%target, %reason, "картинка недоступна");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    if !upstream.status().is_success() {
        return StatusCode::from_u16(upstream.status().as_u16())
            .unwrap_or(StatusCode::BAD_GATEWAY)
            .into_response();
    }
    let Ok(bytes) = upstream.bytes().await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };

    // Декодирование блокирует поток: уносим в отдельный. Одновременно — не
    // больше, чем ядер: экран комментариев с десятками аватаров иначе
    // запускал десятки декодеров разом. Огромное (больше `MAX_RESIZE`) не
    // декодируем вовсе — отдаём как есть.
    let resized = if bytes.len() > images::MAX_RESIZE {
        None
    } else {
        let _permit = resize_slots().acquire().await.ok();
        let source = bytes.to_vec();
        tokio::task::spawn_blocking(move || images::resize(&source, width))
            .await
            .ok()
            .flatten()
    };

    // Не разобралась — отдаём как есть: тяжёлый постер лучше пустого места.
    let Some(resized) = resized else {
        tracing::debug!(%target, "картинка не разобралась, отдаём оригинал");
        count_image(state, bytes.len(), width);
        return image_response(bytes.to_vec(), "RAW");
    };
    count_image(state, resized.len(), width);

    if let Some(path) = cached {
        let copy = resized.clone();
        let state = Arc::clone(state);
        tokio::task::spawn_blocking(move || {
            if let Err(error) = images::store(&path, &copy) {
                tracing::debug!(%error, "не удалось записать картинку в кэш");
            }
            // Раз в `TRIM_EVERY` записей — обрезка до потолка.
            let written = state
                .stats
                .written
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if written % images::TRIM_EVERY == images::TRIM_EVERY - 1
                && let Some(dir) = path.parent()
            {
                let freed = images::trim(dir, images::CACHE_LIMIT);
                if freed > 0 {
                    tracing::info!(freed, "кэш картинок обрезан до потолка");
                }
            }
        });
    }

    image_response(resized, "MISS")
}

/// Места для одновременных ресайзов — по числу ядер.
fn resize_slots() -> &'static tokio::sync::Semaphore {
    static SLOTS: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    SLOTS.get_or_init(|| {
        tokio::sync::Semaphore::new(
            std::thread::available_parallelism().map_or(2, std::num::NonZero::get),
        )
    })
}

fn count_image(state: &Arc<Inner>, bytes: usize, width: u32) {
    use std::sync::atomic::Ordering::Relaxed;
    state.stats.bytes.fetch_add(bytes as u64, Relaxed);
    state.stats.count.fetch_add(1, Relaxed);
    if let Ok(mut map) = state.stats.by_width.lock() {
        let entry = map.entry(width).or_default();
        entry.0 += bytes as u64;
        entry.1 += 1;
    }
}

fn image_response(bytes: Vec<u8>, cache_state: &'static str) -> Response {
    let mime = images::mime(&bytes);
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    cors(headers);
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    // Адрес прокси меняется на каждом запуске, поэтому кэш вебвью всё равно
    // промахнётся; заголовок нужен на случай, когда порт совпал.
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=604800, immutable"),
    );
    headers.insert(
        HeaderName::from_static("x-anix-cache"),
        HeaderValue::from_static(cache_state),
    );
    response
}

pub(crate) fn cors(headers: &mut HeaderMap) {
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    // hls.js читает Content-Length и Content-Range напрямую.
    headers.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("content-length, content-range, accept-ranges"),
    );
    // Без этого Resource Timing обнуляет размеры и тайминги чужого источника,
    // и самопроверка не видит веса собственных картинок.
    headers.insert(
        HeaderName::from_static("timing-allow-origin"),
        HeaderValue::from_static("*"),
    );
}

async fn handle(
    axum::extract::State(state): axum::extract::State<Arc<Inner>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    if method == Method::OPTIONS {
        let mut res = StatusCode::NO_CONTENT.into_response();
        let h = res.headers_mut();
        cors(h);
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, HEAD, OPTIONS"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("range"),
        );
        return res;
    }

    // Скачанный файл: `/<токен>/local/<номер>`. Токен проверяется так же.
    if let Some((token, id)) = parse_numbered(&uri, "local/") {
        if token != state.token {
            tracing::warn!(id, "просьба о скачанном файле с неверным токеном");
            return StatusCode::FORBIDDEN.into_response();
        }
        if !matches!(method, Method::GET | Method::HEAD) {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        return local::serve(&state.local, &method, id, &headers).await;
    }
    if let Some((token, id)) = parse_numbered(&uri, "doc/") {
        if token != state.token {
            tracing::warn!(id, "просьба о документе с неверным токеном");
            return StatusCode::FORBIDDEN.into_response();
        }
        if !matches!(method, Method::GET | Method::HEAD) {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        return documents::serve(&state.documents, &method, id);
    }

    let Some((token, width, target)) = parse_path(&uri) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    // Без этой проверки любая страница в системе получила бы прокси с подменой
    // Referer (см. ADR-005).
    if token != state.token {
        tracing::warn!(%target, "запрос с неверным токеном сессии");
        return StatusCode::FORBIDDEN.into_response();
    }

    if !matches!(method, Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }

    let host = target.host_str().unwrap_or_default().to_owned();
    let rule = (state.lookup)(&host).unwrap_or_default();

    if let Some(width) = width {
        return serve_image(&state, &method, &target, &rule, width).await;
    }

    let range = headers.get(header::RANGE).cloned();

    let upstream = match send_with_retry(&state, &method, &target, &rule, range.as_ref()).await {
        Ok(res) => res,
        Err(reason) => {
            tracing::warn!(%target, %reason, "апстрим недоступен после {MAX_ATTEMPTS} попыток");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    let status = upstream.status();
    let mut res = Response::builder().status(status);
    {
        let out = res.headers_mut().expect("билдер только что создан");
        for name in PASS_THROUGH {
            if let Some(value) = upstream.headers().get(name) {
                out.insert(name.clone(), value.clone());
            }
        }
        cors(out);
    }

    // Тело стримим, а не буферизуем: серия — это сотни мегабайт.
    match res.body(Body::from_stream(upstream.bytes_stream())) {
        Ok(res) => res,
        Err(err) => {
            tracing::error!(%err, "не удалось собрать ответ");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// Адреса, по которым стоит пробовать: сам хост и его зеркало.
///
/// Основной CDN Anixart отвечает через раз, и повтор к тому же хосту не помогает —
/// нужен другой. Для видеохостов зеркал нет, там список из одного элемента.
fn candidates(target: &Url) -> Vec<Url> {
    let mut list = vec![target.clone()];
    if let Some(host) = target.host_str()
        && let Some(mirror) = rules::mirror_for(host)
    {
        let mut alternative = target.clone();
        if alternative.set_host(Some(&mirror)).is_ok() {
            list.push(alternative);
        }
    }
    list
}

/// Запрос к апстриму с повтором при обрыве и 5xx.
///
/// Повторяем только GET и HEAD — других методов прокси и не пропускает.
/// Повтор возможен лишь до начала стриминга тела: как только пошли байты,
/// откатываться некуда, дальше ретраями занимается плеер.
///
/// Попытки чередуют адреса из [`candidates`]: если у хоста есть зеркало,
/// вторая попытка уйдёт на него, а не на тот же не отвечающий узел.
async fn send_with_retry(
    state: &Inner,
    method: &Method,
    target: &Url,
    rule: &rules::HostRule,
    range: Option<&HeaderValue>,
) -> Result<reqwest::Response, String> {
    let hosts = candidates(target);
    let mut last = String::from("попыток не было");
    for attempt in 1..=MAX_ATTEMPTS {
        let url = &hosts[(attempt as usize - 1) % hosts.len()];
        let mut req = state.client.request(method.clone(), url.clone());
        if let Some(referer) = rule.referer {
            req = req.header(header::REFERER, referer);
        }
        if let Some(origin) = rule.origin {
            req = req.header(header::ORIGIN, origin);
        }
        if let Some(ua) = rule.user_agent {
            req = req.header(header::USER_AGENT, ua);
        }
        // Range обязателен: без него плеер не может искать по таймлайну.
        if let Some(range) = range {
            req = req.header(header::RANGE, range);
        }

        match req.send().await {
            Ok(res) if res.status().is_server_error() => {
                last = format!("HTTP {}", res.status());
            }
            Ok(res) => return Ok(res),
            Err(err) => last = err.to_string(),
        }
        tracing::debug!(attempt, %url, %last, "повтор запроса к апстриму");
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_round_trips_through_url_for() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let proxy = Proxy {
            port: 4321,
            token: "tok".into(),
            task: rt.spawn(async {}),
            stats: Arc::new(ImageStats::default()),
            local: Arc::new(LocalFiles::default()),
            documents: Arc::new(Documents::default()),
            cache_dir: None,
        };
        let target =
            Url::parse("https://cloud.kodik-storage.com/a/b/720.mp4:hls:manifest.m3u8").unwrap();
        let proxied = proxy.url_for(&target);
        assert_eq!(
            proxied,
            "http://127.0.0.1:4321/tok/https/cloud.kodik-storage.com/a/b/720.mp4:hls:manifest.m3u8"
        );

        let uri: Uri = proxied.parse().unwrap();
        let (token, _, parsed) = parse_path(&uri).expect("путь должен разбираться");
        assert_eq!(token, "tok");
        assert_eq!(parsed, target);
    }

    #[test]
    fn query_survives_round_trip() {
        let uri: Uri = "http://127.0.0.1:1/tok/https/h.com/p/seg.ts?e=1&h=abc"
            .parse()
            .unwrap();
        let (_, _, target) = parse_path(&uri).unwrap();
        assert_eq!(target.as_str(), "https://h.com/p/seg.ts?e=1&h=abc");
    }

    #[test]
    fn image_mode_is_parsed_and_optional() {
        let plain: Uri = "http://127.0.0.1:1/tok/https/h.com/a.jpg".parse().unwrap();
        let (_, width, target) = parse_path(&plain).unwrap();
        assert_eq!(width, None, "обычный запрос — без ресайза");
        assert_eq!(target.as_str(), "https://h.com/a.jpg");

        let sized: Uri = "http://127.0.0.1:1/tok/img/240/https/h.com/a.jpg"
            .parse()
            .unwrap();
        let (_, width, target) = parse_path(&sized).unwrap();
        assert_eq!(width, Some(240));
        assert_eq!(
            target.as_str(),
            "https://h.com/a.jpg",
            "ширина не должна попадать в адрес источника"
        );
    }

    #[test]
    fn mirror_is_tried_as_a_second_candidate() {
        let target = Url::parse("https://s.anixmirai.com/posters/abc.jpg").unwrap();
        let list = candidates(&target);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].host_str(), Some("s.anixmirai.com"));
        assert_eq!(list[1].host_str(), Some("mirror-s.anixmirai.com"));
        // Путь и запрос сохраняются: подменяется только хост.
        assert_eq!(list[1].path(), "/posters/abc.jpg");
    }

    #[test]
    fn hosts_without_mirrors_get_a_single_candidate() {
        let target = Url::parse("https://cloud.solodcdn.com/a/720.mp4").unwrap();
        assert_eq!(candidates(&target).len(), 1);
    }

    #[test]
    fn malformed_paths_are_rejected() {
        for raw in [
            "http://127.0.0.1:1/",
            "http://127.0.0.1:1/tok",
            "http://127.0.0.1:1/tok/https",
            "http://127.0.0.1:1/tok/ftp/h.com/x",
        ] {
            let uri: Uri = raw.parse().unwrap();
            assert!(parse_path(&uri).is_none(), "должно отклоняться: {raw}");
        }
    }
}
