//! HTTP-клиент и разбор ответов.

use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::cassette::{self, Cassette, CassetteStats};
use crate::error::ApiError;
use crate::models::Page;
use crate::user_agent::UserAgent;

/// Базовый URL по умолчанию. Альтернативы — в [`crate::mirrors`].
pub const DEFAULT_BASE_URL: &str = "https://api-s.anixsekai.com";

/// Код успеха в поле `code`.
pub const CODE_OK: i32 = 0;

/// Тело POST-запроса.
#[derive(Debug, Clone)]
pub enum Body {
    Json(serde_json::Value),
    Form(Vec<(String, String)>),
    /// Файл формой `multipart` — так оригинал шлёт аватар
    /// (`ProfilePreferenceApi.avatarEdit`: часть `image` и часть `name`).
    File {
        field: String,
        file_name: String,
        mime: String,
        bytes: Vec<u8>,
    },
}

/// Описание одного обращения к API.
#[derive(Debug, Clone)]
pub struct Request {
    path: String,
    query: Vec<(String, String)>,
    body: Option<Body>,
    api_v2: bool,
    /// Мимо кассеты: см. [`Request::off_tape`].
    off_tape: bool,
}

impl Request {
    /// GET по пути вида `release/17052` (ведущий слэш не нужен).
    pub fn get(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            query: Vec::new(),
            body: None,
            api_v2: false,
            off_tape: false,
        }
    }

    /// POST с телом.
    pub fn post(path: impl Into<String>, body: Body) -> Self {
        Self {
            path: path.into(),
            query: Vec::new(),
            body: Some(body),
            api_v2: false,
            off_tape: false,
        }
    }

    /// Добавляет query-параметр.
    pub fn query(mut self, key: impl Into<String>, value: impl ToString) -> Self {
        self.query.push((key.into(), value.to_string()));
        self
    }

    /// Требует заголовок `API-Version: v2`.
    pub fn api_v2(mut self) -> Self {
        self.api_v2 = true;
        self
    }

    /// Запрос мимо кассеты (ADR-016): ни чтения записанного, ни записи.
    ///
    /// Для ответов с секретом и для опроса состояния: вход по QR отдаёт
    /// одноразовый секрет кода, а при подтверждении — токен профиля, и на
    /// диск рядом с репозиторием им нельзя. К тому же записанный код
    /// устарел бы через десять минут и отвечал бы «истёк» каждый прогон.
    pub fn off_tape(mut self) -> Self {
        self.off_tape = true;
        self
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

/// Клиент Anixart API.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: Url,
    token: Option<String>,
    user_agent: String,
    /// Сохранённые ответы для самопроверки (ADR-016). Общие у всех копий
    /// клиента: копия делается на каждую смену токена.
    cassette: Option<Arc<Cassette>>,
    /// Выключатель сети для самопроверки: проверить «нет соединения» иначе
    /// не на чем. Общий у всех копий клиента, как и кассета.
    blackout: Arc<std::sync::atomic::AtomicBool>,
}

/// Куда уходит запрос при выключенной сети: порт 9 (discard) на петле
/// закрыт, и соединение обрывается сразу.
const BLACKOUT_URL: &str = "http://127.0.0.1:9/";

/// Лёгкая проба тела: читает только `code`, игнорируя остальное.
///
/// Нужна, чтобы сообщить о доменной ошибке даже когда полезная нагрузка
/// в ответе отсутствует или имеет другую форму.
#[derive(Deserialize)]
struct CodeProbe {
    code: i32,
}

impl Client {
    /// Клиент с базовым URL по умолчанию и UA текущего APK.
    pub fn new() -> Result<Self, ApiError> {
        Self::builder().build()
    }

    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Токен профиля. Уходит query-параметром `token` — подписи у API нет.
    pub fn set_token(&mut self, token: Option<String>) {
        self.token = token;
    }

    /// Есть ли токен. Сам токен наружу не отдаём: он не должен попасть ни
    /// в лог, ни во фронт.
    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    /// Сколько ответов отдала кассета и сколько пришлось взять из сети.
    pub fn cassette_stats(&self) -> Option<CassetteStats> {
        self.cassette.as_ref().map(|cassette| cassette.stats())
    }

    /// Выключает и включает сеть для всех копий клиента — только для
    /// самопроверки «нет соединения».
    pub fn set_blackout(&self, on: bool) {
        self.blackout
            .store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// Кассета работает только для анонимных запросов: личный ответ нельзя
    /// ни записать на диск, ни подменить анонимным.
    fn active_cassette(&self) -> Option<&Cassette> {
        self.cassette.as_deref().filter(|_| self.token.is_none())
    }

    /// Собирает финальный URL запроса. Отдельно от [`Self::call`], чтобы это
    /// можно было проверить тестом без сети.
    pub(crate) fn build_url(&self, request: &Request) -> Result<Url, ApiError> {
        let mut url = self
            .base_url
            .join(request.path.trim_start_matches('/'))
            .map_err(|source| ApiError::Url {
                path: request.path.clone(),
                source,
            })?;
        // Только при непустом наборе: query_pairs_mut дописывает "?" даже
        // когда пар нет, и URL получается с висящим вопросительным знаком.
        if !request.query.is_empty() || self.token.is_some() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in &request.query {
                pairs.append_pair(key, value);
            }
            if let Some(token) = &self.token {
                pairs.append_pair("token", token);
            }
        }
        Ok(url)
    }

    /// Выполняет запрос и разбирает ответ.
    ///
    /// Ошибается, если `code` в теле не равен [`CODE_OK`]. Эндпоинтам, где
    /// ненулевой код осмыслен (OAuth возвращает `3` на незарегистрированного
    /// пользователя), понадобится отдельный метод — появится вместе с ними.
    pub async fn call<T: DeserializeOwned>(&self, request: Request) -> Result<T, ApiError> {
        let path = request.path.clone();
        let (code, value) = self.execute(request).await?;
        if code != CODE_OK {
            return Err(ApiError::Api { path, code });
        }
        Ok(value)
    }

    /// Выполняет постраничный запрос и приводит пагинацию к запрошенной
    /// странице: в ответах она не заполнена, подробности — у
    /// [`Page::with_requested_page`].
    pub async fn call_page<T: DeserializeOwned>(
        &self,
        request: Request,
        page: i64,
    ) -> Result<Page<T>, ApiError> {
        let result: Page<T> = self.call(request).await?;
        Ok(result.with_requested_page(page))
    }

    /// То же, но без проверки `code`: возвращает его вызывающему.
    ///
    /// Нужно там, где ненулевой код осмыслен, а не ошибка транспорта: вход
    /// отвечает `2` на неверный логин и `3` на неверный пароль.
    /// Тип `T` обязан разбираться и при ошибке, то есть иметь необязательные поля.
    pub async fn call_raw<T: DeserializeOwned>(
        &self,
        request: Request,
    ) -> Result<(i32, T), ApiError> {
        self.execute(request).await
    }

    async fn execute<T: DeserializeOwned>(&self, request: Request) -> Result<(i32, T), ApiError> {
        let path = request.path.clone();
        // Выключенная сеть — раньше кассеты: записанный ответ при обрыве
        // связи тоже не приходит. Запрос уходит на закрытый порт петли, и
        // ошибка выходит настоящая, та же, что у пользователя без сети, —
        // проверяется тот же путь, а не подделка под него.
        if self.blackout.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(match self.http.get(BLACKOUT_URL).send().await {
                Err(source) => ApiError::Network { path, source },
                Ok(_) => ApiError::Http { path, status: 503 },
            });
        }
        let tape = self.active_cassette().filter(|_| !request.off_tape);
        let tape_key = tape.map(|cassette| {
            let (method, body) = match &request.body {
                None => ("GET", String::new()),
                // Ключи `Value` упорядочены (`BTreeMap`), так что одно и то же
                // тело всегда пишется одинаково.
                Some(Body::Json(value)) => ("POST", value.to_string()),
                Some(Body::Form(pairs)) => {
                    let mut pairs = pairs.clone();
                    pairs.sort();
                    let joined = pairs
                        .iter()
                        .map(|(name, value)| format!("{name}={value}"))
                        .collect::<Vec<_>>()
                        .join("&");
                    ("POST", joined)
                }
                // Файл в кассету не пишем целиком: ключ — имя и размер.
                Some(Body::File {
                    file_name, bytes, ..
                }) => ("POST", format!("file={file_name}:{}", bytes.len())),
            };
            // У POST `API-Version: v2` меняет форму ответа при тех же пути и
            // теле (поиск: `{releases, related}` вместо страницы), и без
            // пометки запись одного вида отвечала бы на запрос другого. У GET
            // заголовок форму не меняет — их ключи прежние.
            let method = if request.api_v2 && method == "POST" {
                "POST v2"
            } else {
                method
            };
            cassette.turn(&cassette::key(method, &request.path, &request.query, &body))
        });
        if let (Some(cassette), Some(key)) = (tape, &tape_key)
            && let Some(tape) = cassette.play(key)
        {
            return parse_body(&path, tape.status, &tape.body);
        }

        let url = self.build_url(&request)?;

        let mut builder = match &request.body {
            None => self.http.get(url),
            Some(Body::Json(value)) => self.http.post(url).json(value),
            Some(Body::Form(pairs)) => self.http.post(url).form(pairs),
            Some(Body::File {
                field,
                file_name,
                mime,
                bytes,
            }) => {
                let part = reqwest::multipart::Part::bytes(bytes.clone())
                    .file_name(file_name.clone())
                    .mime_str(mime)
                    .map_err(|source| ApiError::Network {
                        path: path.clone(),
                        source: source.without_url(),
                    })?;
                let form = reqwest::multipart::Form::new()
                    .part(field.clone(), part)
                    .text("name", file_name.clone());
                self.http.post(url).multipart(form)
            }
        };
        builder = builder.header(reqwest::header::USER_AGENT, &self.user_agent);
        if request.api_v2 {
            builder = builder.header("API-Version", "v2");
        }

        // `without_url`: reqwest дописывает к тексту ошибки полный адрес,
        // а в нём `token=` — так токен попадал в тост и в лог (ADR-014).
        let response = builder.send().await.map_err(|source| ApiError::Network {
            path: path.clone(),
            source: source.without_url(),
        })?;

        let status = response.status();
        let text = response.text().await.map_err(|source| ApiError::Network {
            path: path.clone(),
            source: source.without_url(),
        })?;

        // Пишем ответ API — то, у чего есть `code`, в том числе доменную
        // ошибку («нужен вход»): она так же постоянна, как успех, и
        // самопроверка ждёт именно её. Сбой транспорта — пустое тело, HTML
        // от прокси — не пишем: он повторялся бы потом каждый прогон.
        if let (Some(cassette), Some(key)) = (tape, &tape_key)
            && serde_json::from_str::<CodeProbe>(&text).is_ok()
        {
            cassette.store(key, status.as_u16(), &text);
        }
        parse_body(&path, status.as_u16(), &text)
    }
}

/// Разбор тела, вынесенный из [`Client::execute`] ради тестируемости без сети.
///
/// Код возвращается, а не превращается в ошибку: решает вызывающий.
fn parse_body<T: DeserializeOwned>(
    path: &str,
    status: u16,
    text: &str,
) -> Result<(i32, T), ApiError> {
    if text.trim().is_empty() {
        // HTTP-статус проверяем только здесь: при непустом теле важнее `code`,
        // потому что API отдаёт доменные ошибки с кодом 200.
        return Err(if (200..300).contains(&status) {
            ApiError::Empty {
                path: path.to_owned(),
                status,
            }
        } else {
            ApiError::Http {
                path: path.to_owned(),
                status,
            }
        });
    }

    let probe: CodeProbe = serde_json::from_str(text).map_err(|source| ApiError::Malformed {
        path: path.to_owned(),
        preview: preview(text),
        source,
    })?;

    let value = serde_json::from_str(text).map_err(|source| ApiError::Malformed {
        path: path.to_owned(),
        preview: preview(text),
        source,
    })?;
    Ok((probe.code, value))
}

fn preview(text: &str) -> String {
    const LIMIT: usize = 200;
    match text.char_indices().nth(LIMIT) {
        Some((idx, _)) => format!("{}…", &text[..idx]),
        None => text.to_owned(),
    }
}

/// Сборка [`Client`].
#[derive(Debug, Clone)]
pub struct ClientBuilder {
    base_url: String,
    token: Option<String>,
    user_agent: UserAgent,
    cassette: Option<Arc<Cassette>>,
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            token: None,
            user_agent: UserAgent::default(),
            cassette: None,
        }
    }
}

impl ClientBuilder {
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    pub fn user_agent(mut self, user_agent: UserAgent) -> Self {
        self.user_agent = user_agent;
        self
    }

    /// Сохранённые ответы вместо сети — для самопроверки (ADR-016).
    pub fn cassette(mut self, cassette: Cassette) -> Self {
        self.cassette = Some(Arc::new(cassette));
        self
    }

    pub fn build(self) -> Result<Client, ApiError> {
        // Трейлинг-слэш обязателен: без него Url::join затирает последний сегмент.
        let normalized = if self.base_url.ends_with('/') {
            self.base_url.clone()
        } else {
            format!("{}/", self.base_url)
        };
        let base_url = Url::parse(&normalized).map_err(|source| ApiError::Url {
            path: self.base_url.clone(),
            source,
        })?;

        Ok(Client {
            // Без таймаутов молчащий сервер держал запрос вечно: у фронта —
            // вечная крутилка (в docs/API.md замерены молчания по 20 с).
            http: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            base_url,
            token: self.token,
            user_agent: self.user_agent.to_string(),
            cassette: self.cassette,
            blackout: Arc::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Client {
        Client::new().unwrap()
    }

    #[test]
    fn base_url_without_trailing_slash_keeps_path() {
        // Классическая ловушка Url::join: "https://host/api" + "release/1"
        // без слэша даёт "https://host/release/1".
        let c = Client::builder()
            .base_url("https://example.com/api")
            .build()
            .unwrap();
        let url = c.build_url(&Request::get("release/1")).unwrap();
        assert_eq!(url.as_str(), "https://example.com/api/release/1");
    }

    #[test]
    fn leading_slash_in_path_is_tolerated() {
        let url = client().build_url(&Request::get("/release/1")).unwrap();
        assert_eq!(url.as_str(), "https://api-s.anixsekai.com/release/1");
    }

    #[test]
    fn query_params_and_token_are_appended() {
        let mut c = client();
        c.set_token(Some("secret".into()));
        let url = c
            .build_url(&Request::get("release/1").query("extended_mode", true))
            .unwrap();
        assert_eq!(
            url.as_str(),
            "https://api-s.anixsekai.com/release/1?extended_mode=true&token=secret"
        );
    }

    #[tokio::test]
    async fn network_error_text_has_no_token() {
        // Порт 9 закрыт: соединение отклоняется сразу, сети не нужно.
        let mut c = Client::builder()
            .base_url("http://127.0.0.1:9/")
            .build()
            .unwrap();
        c.set_token(Some("very-secret-token".into()));
        let error = c
            .call::<serde_json::Value>(Request::get("profile/1"))
            .await
            .expect_err("порт закрыт");
        let text = format!("{error} {error:?}");
        assert!(
            !text.contains("very-secret-token"),
            "токен в ошибке: {text}"
        );
    }

    #[test]
    fn no_token_means_no_token_param() {
        let url = client().build_url(&Request::get("release/random")).unwrap();
        assert!(!url.as_str().contains("token"), "{url}");
    }

    #[derive(Debug, serde::Deserialize, PartialEq)]
    struct Sample {
        release: Option<i32>,
    }

    #[test]
    fn non_zero_code_is_returned_not_swallowed() {
        // Реальный ответ на несуществующий релиз. Решение, ошибка это или нет,
        // принимает вызывающий: для входа код 3 — это «неверный пароль».
        let (code, body) =
            parse_body::<Sample>("release/999999999", 200, r#"{"code":2,"release":null}"#).unwrap();
        assert_eq!(code, 2);
        assert_eq!(body, Sample { release: None });
    }

    #[test]
    fn zero_code_yields_payload() {
        let (code, ok) =
            parse_body::<Sample>("release/1", 200, r#"{"code":0,"release":7}"#).unwrap();
        assert_eq!(code, CODE_OK);
        assert_eq!(ok, Sample { release: Some(7) });
    }

    #[test]
    fn empty_body_is_distinguished_from_http_error() {
        assert!(matches!(
            parse_body::<Sample>("x", 200, "   ").unwrap_err(),
            ApiError::Empty { .. }
        ));
        assert!(matches!(
            parse_body::<Sample>("x", 502, "").unwrap_err(),
            ApiError::Http { status: 502, .. }
        ));
    }

    #[test]
    fn html_instead_of_json_is_reported_with_preview() {
        let err = parse_body::<Sample>("x", 200, "<html>502 Bad Gateway</html>").unwrap_err();
        match err {
            ApiError::Malformed { preview, .. } => assert!(preview.contains("502")),
            other => panic!("ожидался Malformed, получено {other:?}"),
        }
    }

    #[test]
    fn preview_truncates_without_splitting_utf8() {
        // Описания релизов — кириллица; обрезка по байтам паниковала бы.
        let long = "я".repeat(500);
        let short = preview(&long);
        assert!(short.ends_with('…'));
        assert_eq!(short.chars().count(), 201);

        // Короткое тело не трогаем.
        assert_eq!(preview("привет"), "привет");
    }

    #[tokio::test]
    async fn blackout_fails_even_recorded_answers() {
        let dir = std::env::temp_dir().join(format!("anix-blackout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cassette = Cassette::new(&dir, crate::CassetteMode::Replay);
        cassette.store("GET type/all", 200, r#"{"code":0,"types":[]}"#);
        let client = Client::builder().cassette(cassette).build().unwrap();

        let answer: Result<serde_json::Value, _> = client.call(Request::get("type/all")).await;
        assert!(answer.is_ok(), "с кассетой ответ приходит без сети");

        client.set_blackout(true);
        let answer: Result<serde_json::Value, _> = client.call(Request::get("type/all")).await;
        assert!(
            matches!(answer, Err(ApiError::Network { .. })),
            "выключенная сеть — настоящая сетевая ошибка, а не ответ из кассеты: {answer:?}"
        );

        // Выключатель общий у копий: клиент копируется на каждую смену токена.
        let copy = client.clone();
        copy.set_blackout(false);
        let answer: Result<serde_json::Value, _> = client.call(Request::get("type/all")).await;
        assert!(answer.is_ok(), "сеть вернулась");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
