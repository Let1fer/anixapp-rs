//! Вход по QR-коду: сторона устройства, которое **показывает** код.
//!
//! Появился в Anixart 11 (`AuthApi.createQrAuth` / `qrAuthStatus`, разбор
//! `QrSignInPresenter` в dex). Устройство без входа просит код, рисует
//! ссылку с ключом QR-кодом и опрашивает состояние; телефон, где вход уже
//! выполнен, открывает ссылку, человек вводит на нём четыре цифры с экрана
//! устройства и подтверждает — тогда опрос возвращает профиль и токен.
//!
//! Сторона телефона (`auth/qr/open`, `confirm`, `decline`) требует токена и
//! здесь не реализована: мы — устройство, на которое входят.
//!
//! Оба запроса идут мимо кассеты ([`Request::off_tape`]): в ответах секрет
//! кода и токен профиля.

use std::fmt;

use serde::Deserialize;

use crate::auth::Session;
use crate::client::{Body, CODE_OK, Client, Request};
use crate::error::ApiError;
use crate::models::Profile;

/// Сайт, на который ведёт ссылка в коде, когда сервер не назвал другой.
///
/// В оригинале это настройка `BASE_URL` со значением по умолчанию
/// `https://anixart-app.com/` (строка в dex зашифрована, расшифрована
/// 2026-12-19). Хост — из тех, что манифест оригинала перехватывает как
/// App Link с путём `/sign-in/qr`, поэтому камера телефона открывает по
/// ссылке сразу приложение.
pub const QR_SITE_URL: &str = "https://anixart-app.com/";

/// Сколько живёт код, если сервер не сказал (`QrSignInPresenter`), с.
const DEFAULT_EXPIRES_IN: u64 = 600;
/// Как часто спрашивать состояние, если сервер не сказал, с.
const DEFAULT_POLL_INTERVAL: u64 = 3;
/// Чаще оригинал не спрашивает, что бы ни ответил сервер, с.
const MIN_POLL_INTERVAL: u64 = 2;

/// Коды ответа `auth/qr/*` (`QrAuthResponse`).
const CODE_EXPIRED: i32 = 2;
const CODE_DECLINED: i32 = 3;
const CODE_TOO_MANY_ATTEMPTS: i32 = 4;
const CODE_TOO_MANY_REQUESTS: i32 = 6;

/// Поле `status` при `code == 0`.
const STATUS_SCANNED: i32 = 1;
const STATUS_CONFIRMED: i32 = 2;

/// Выданный код входа.
#[derive(Clone, PartialEq, Eq)]
pub struct QrCode {
    /// Открытая часть: уходит в ссылку и в сам QR-код.
    pub key: String,
    /// Закрытая часть: с ней устройство спрашивает состояние. В ссылку,
    /// в лог и во фронт не попадает.
    secret: String,
    /// Четыре цифры, которые человек вводит на телефоне.
    pub pin: String,
    /// Сколько код действует, с.
    pub expires_in: u64,
    /// Как часто спрашивать состояние, с.
    pub poll_interval: u64,
}

impl QrCode {
    /// Собирает код из частей — для тестов выше по стеку и подставного
    /// кода самопроверки.
    pub fn new(
        key: impl Into<String>,
        secret: impl Into<String>,
        pin: impl Into<String>,
        expires_in: u64,
        poll_interval: u64,
    ) -> Self {
        Self {
            key: key.into(),
            secret: secret.into(),
            pin: pin.into(),
            expires_in,
            poll_interval,
        }
    }

    /// Ссылка, которую кодирует QR: `<сайт>/sign-in/qr?key=<ключ>`.
    ///
    /// Собирается так же, как в оригинале: путь, запрос и якорь сайта
    /// отбрасываются. Не разобрался сайт — берётся [`QR_SITE_URL`].
    pub fn link(&self, site: &str) -> String {
        let mut url = url::Url::parse(site)
            .ok()
            .filter(|url| url.has_host())
            .unwrap_or_else(|| url::Url::parse(QR_SITE_URL).expect("константа — верный адрес"));
        url.set_path("/sign-in/qr");
        url.set_fragment(None);
        url.query_pairs_mut().clear().append_pair("key", &self.key);
        url.into()
    }
}

/// Секрет в отладочный вывод не попадает.
impl fmt::Debug for QrCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QrCode")
            .field("expires_in", &self.expires_in)
            .field("poll_interval", &self.poll_interval)
            .finish_non_exhaustive()
    }
}

/// Что ответил опрос.
#[derive(Clone)]
pub enum QrStatus {
    /// Ссылку ещё не открывали.
    Waiting,
    /// Ссылка открыта на телефоне, ждём цифры и подтверждение.
    Scanned,
    /// Вход подтверждён: сессия та же, что у входа по паролю.
    Confirmed(Box<Session>),
    /// Код устарел или не существует: сервер не различает (код 2 приходит
    /// и на неверный ключ, и на неверный секрет — замер 2026-12-19).
    Expired,
    /// На телефоне нажали «Отклонить».
    Declined,
    /// Цифры ввели неверно слишком много раз.
    TooManyAttempts,
}

/// Токен в отладочный вывод не попадает.
impl fmt::Debug for QrStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Waiting => "Waiting",
            Self::Scanned => "Scanned",
            Self::Confirmed(_) => "Confirmed(..)",
            Self::Expired => "Expired",
            Self::Declined => "Declined",
            Self::TooManyAttempts => "TooManyAttempts",
        })
    }
}

/// Почему не вышло получить код или спросить состояние.
#[derive(Debug, thiserror::Error)]
pub enum QrError {
    /// Сервер просит подождать (код 6).
    #[error("слишком много запросов кода входа")]
    TooManyRequests,

    /// Код, которого нет в известном перечне.
    #[error("вход по QR отклонён с кодом {code}")]
    Rejected { code: i32 },

    /// Успех без ключа, секрета или цифр — или подтверждение без токена
    /// либо без профиля.
    #[error("сервер ответил успехом, но без данных кода")]
    Malformed,

    /// Ответ не разобрался. Ни начала тела, ни текста ошибки разбора здесь
    /// нет намеренно: у `auth/qr/create` тело — это ключ, секрет и цифры, у
    /// `auth/qr/status` — токен профиля, а serde цитирует в своей ошибке
    /// значение, на котором споткнулся.
    #[error("{path} вернул ответ, который не разобрался")]
    Unreadable { path: String },

    /// Остальные сбои запроса. [`ApiError::Malformed`] сюда не попадает
    /// (см. [`sealed`]), поэтому `From` нет: ошибку клиента сюда кладёт
    /// только `sealed`.
    #[error(transparent)]
    Api(ApiError),
}

/// Ошибка клиента → ошибка входа по QR, без тела ответа.
///
/// Общий клиент кладёт в [`ApiError::Malformed`] первые 200 знаков тела —
/// для каталога это и нужно, а здесь в них секрет кода или токен, и первая
/// же строка лога их бы записала (ADR-014).
fn sealed(error: ApiError) -> QrError {
    match error {
        ApiError::Malformed { path, .. } => QrError::Unreadable { path },
        other => QrError::Api(other),
    }
}

#[derive(Deserialize)]
struct QrResponse {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    secret: Option<String>,
    #[serde(default)]
    pin: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    poll_interval: Option<i64>,
    #[serde(default)]
    status: Option<i32>,
    #[serde(default)]
    profile: Option<Profile>,
    #[serde(rename = "profileToken", default)]
    profile_token: Option<ProfileToken>,
}

#[derive(Deserialize)]
struct ProfileToken {
    token: String,
}

/// Ответ `auth/qr/create` → код. Сроки приводятся как в оригинале: срок
/// жизни без значения или не больше нуля — 600 с, интервал опроса без
/// значения — 3 с и никогда не чаще 2 с.
fn code_from(code: i32, response: QrResponse) -> Result<QrCode, QrError> {
    match code {
        CODE_OK => {}
        CODE_TOO_MANY_REQUESTS => return Err(QrError::TooManyRequests),
        code => return Err(QrError::Rejected { code }),
    }
    let (Some(key), Some(secret), Some(pin)) = (response.key, response.secret, response.pin) else {
        return Err(QrError::Malformed);
    };
    if key.is_empty() || secret.is_empty() {
        return Err(QrError::Malformed);
    }
    let expires_in = response
        .expires_in
        .filter(|seconds| *seconds > 0)
        .map_or(DEFAULT_EXPIRES_IN, i64::unsigned_abs);
    let poll_interval = response
        .poll_interval
        .map_or(DEFAULT_POLL_INTERVAL, |seconds| {
            seconds.max(0).unsigned_abs().max(MIN_POLL_INTERVAL)
        });
    Ok(QrCode {
        key,
        secret,
        pin,
        expires_in,
        poll_interval,
    })
}

/// Ответ `auth/qr/status` → состояние.
fn status_from(code: i32, response: QrResponse) -> Result<QrStatus, QrError> {
    match code {
        CODE_OK => {}
        CODE_EXPIRED => return Ok(QrStatus::Expired),
        CODE_DECLINED => return Ok(QrStatus::Declined),
        CODE_TOO_MANY_ATTEMPTS => return Ok(QrStatus::TooManyAttempts),
        CODE_TOO_MANY_REQUESTS => return Err(QrError::TooManyRequests),
        code => return Err(QrError::Rejected { code }),
    }
    Ok(match response.status {
        Some(STATUS_CONFIRMED) => {
            // Как оригинал, ждём и токен, и профиль. Без профиля вход
            // запомнился бы аккаунтом с номером 0 и пустым логином — у
            // входа по паролю логин хотя бы набран человеком, — и никто
            // бы его потом не дочитал.
            let token = response
                .profile_token
                .map(|token| token.token)
                .filter(|token| !token.is_empty())
                .ok_or(QrError::Malformed)?;
            let profile = response.profile.ok_or(QrError::Malformed)?;
            QrStatus::Confirmed(Box::new(Session {
                token,
                profile: Some(profile),
            }))
        }
        Some(STATUS_SCANNED) => QrStatus::Scanned,
        // Ноль и всё незнакомое — «ждём»: оригинал на них не реагирует.
        _ => QrStatus::Waiting,
    })
}

impl Client {
    /// Просит код входа. `device` — имя устройства, которое телефон покажет
    /// в вопросе «Войти на другом устройстве?»; без него там «Неизвестное
    /// устройство». Работает без токена.
    pub async fn qr_create(&self, device: &str) -> Result<QrCode, QrError> {
        let request = Request::post(
            "auth/qr/create",
            Body::Form(vec![("device".to_owned(), device.to_owned())]),
        )
        .off_tape();
        let (code, response): (i32, QrResponse) = self.call_raw(request).await.map_err(sealed)?;
        code_from(code, response)
    }

    /// Спрашивает состояние кода. Токен в клиент не подставляется — как и
    /// у [`Client::sign_in`], запоминает сессию вызывающий.
    pub async fn qr_status(&self, code: &QrCode) -> Result<QrStatus, QrError> {
        let request = Request::post(
            "auth/qr/status",
            Body::Form(vec![
                ("key".to_owned(), code.key.clone()),
                ("secret".to_owned(), code.secret.clone()),
            ]),
        )
        .off_tape();
        let (status, response): (i32, QrResponse) = self.call_raw(request).await.map_err(sealed)?;
        status_from(status, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> QrResponse {
        serde_json::from_str(raw).unwrap()
    }

    #[test]
    fn created_code_parses_as_the_server_sends_it() {
        // Форма живого ответа (2026-12-19), значения подставные.
        let code = code_from(
            0,
            parse(
                r#"{"code":0,"key":"k32","secret":"s43","pin":"1370",
                    "expires_in":600,"poll_interval":3}"#,
            ),
        )
        .unwrap();
        assert_eq!(code.key, "k32");
        assert_eq!(code.pin, "1370");
        assert_eq!(code.expires_in, 600);
        assert_eq!(code.poll_interval, 3);
    }

    #[test]
    fn missing_terms_fall_back_like_the_original() {
        let code = code_from(0, parse(r#"{"key":"k","secret":"s","pin":"0001"}"#)).unwrap();
        assert_eq!(code.expires_in, 600);
        assert_eq!(code.poll_interval, 3);
        // Ноль и минус — не срок; чаще двух секунд не спрашиваем.
        let code = code_from(
            0,
            parse(r#"{"key":"k","secret":"s","pin":"0001","expires_in":0,"poll_interval":1}"#),
        )
        .unwrap();
        assert_eq!(code.expires_in, 600);
        assert_eq!(code.poll_interval, 2);
        let code = code_from(
            0,
            parse(r#"{"key":"k","secret":"s","pin":"0001","expires_in":-5,"poll_interval":-1}"#),
        )
        .unwrap();
        assert_eq!(code.expires_in, 600);
        assert_eq!(code.poll_interval, 2);
    }

    #[test]
    fn create_failures_are_told_apart() {
        assert!(matches!(
            code_from(6, parse(r#"{"code":6}"#)),
            Err(QrError::TooManyRequests)
        ));
        assert!(matches!(
            code_from(9, parse(r#"{"code":9}"#)),
            Err(QrError::Rejected { code: 9 })
        ));
        // Успех без секрета кодом не считается.
        assert!(matches!(
            code_from(0, parse(r#"{"code":0,"key":"k","pin":"1"}"#)),
            Err(QrError::Malformed)
        ));
    }

    #[test]
    fn link_is_built_like_the_original_builds_it() {
        let code = QrCode::new("6vSW rj&Q", "s", "1370", 600, 3);
        assert_eq!(
            code.link(QR_SITE_URL),
            "https://anixart-app.com/sign-in/qr?key=6vSW+rj%26Q"
        );
        // Путь, запрос и якорь сайта отбрасываются.
        assert_eq!(
            QrCode::new("abc", "s", "1", 1, 2).link("https://mirror.anixart.tv/x/y?z=1#top"),
            "https://mirror.anixart.tv/sign-in/qr?key=abc"
        );
        // Мусор вместо сайта — сайт по умолчанию.
        assert_eq!(
            QrCode::new("abc", "s", "1", 1, 2).link("не адрес"),
            "https://anixart-app.com/sign-in/qr?key=abc"
        );
    }

    #[test]
    fn secret_and_token_stay_out_of_debug_output() {
        let code = QrCode::new("ключ-открытый", "секрет-закрытый", "1370", 600, 3);
        let printed = format!("{code:?}");
        assert!(!printed.contains("секрет-закрытый"), "{printed}");
        assert!(
            !code.link(QR_SITE_URL).contains("секрет"),
            "секрет в ссылке"
        );

        let status = status_from(
            0,
            parse(
                r#"{"code":0,"status":2,"profile":{"id":42,"login":"кто-то"},
                    "profileToken":{"token":"токен-профиля"}}"#,
            ),
        )
        .unwrap();
        assert!(!format!("{status:?}").contains("токен-профиля"));
    }

    #[test]
    fn unreadable_answer_never_carries_the_body() {
        // Тела, на которых разбор спотыкается: срок строкой у `create` и
        // токен числом у `status`. serde цитирует значение, клиент — начало
        // тела; ни то ни другое не должно дойти до текста ошибки.
        for (path, body) in [
            (
                "auth/qr/create",
                r#"{"code":0,"key":"ключ-кода","secret":"секрет-кода","pin":"1370","expires_in":"срок-600"}"#,
            ),
            (
                "auth/qr/status",
                r#"{"code":0,"status":2,"profileToken":{"token":770077}}"#,
            ),
        ] {
            let source = serde_json::from_str::<QrResponse>(body)
                .err()
                .expect("тело обязано не разобраться");
            let raw = ApiError::Malformed {
                path: path.to_owned(),
                preview: body.to_owned(),
                source,
            };
            // Сам клиент тело печатает — иначе тест ничего бы не проверял.
            assert!(raw.to_string().contains("pin") || raw.to_string().contains("770077"));

            let error = sealed(raw);
            assert!(matches!(error, QrError::Unreadable { .. }));
            for printed in [format!("{error}"), format!("{error:?}")] {
                assert!(printed.contains(path), "{printed}");
                for secret in [
                    "ключ-кода",
                    "секрет-кода",
                    "1370",
                    "срок-600",
                    "770077",
                    "secret",
                    "token",
                ] {
                    assert!(!printed.contains(secret), "«{secret}» в «{printed}»");
                }
            }
        }
    }

    #[test]
    fn other_request_failures_keep_their_kind() {
        let error = sealed(ApiError::Http {
            path: "auth/qr/create".to_owned(),
            status: 502,
        });
        assert!(matches!(
            error,
            QrError::Api(ApiError::Http { status: 502, .. })
        ));
    }

    #[test]
    fn status_codes_map_to_states() {
        let status = |code, raw| status_from(code, parse(raw));
        assert!(matches!(
            status(0, r#"{"code":0,"status":0}"#),
            Ok(QrStatus::Waiting)
        ));
        assert!(matches!(status(0, r#"{"code":0}"#), Ok(QrStatus::Waiting)));
        assert!(matches!(
            status(0, r#"{"code":0,"status":1}"#),
            Ok(QrStatus::Scanned)
        ));
        assert!(matches!(status(2, r#"{"code":2}"#), Ok(QrStatus::Expired)));
        assert!(matches!(status(3, r#"{"code":3}"#), Ok(QrStatus::Declined)));
        assert!(matches!(
            status(4, r#"{"code":4}"#),
            Ok(QrStatus::TooManyAttempts)
        ));
        assert!(matches!(
            status(6, r#"{"code":6}"#),
            Err(QrError::TooManyRequests)
        ));
        assert!(matches!(
            status(401, r#"{"code":401}"#),
            Err(QrError::Rejected { code: 401 })
        ));
    }

    #[test]
    fn confirmation_yields_the_same_session_as_password_sign_in() {
        let status = status_from(
            0,
            parse(
                r#"{"code":0,"status":2,
                    "profile":{"id":42,"login":"кто-то","avatar":null},
                    "profileToken":{"token":"abc123"}}"#,
            ),
        )
        .unwrap();
        let QrStatus::Confirmed(session) = status else {
            panic!("ожидали подтверждение");
        };
        assert_eq!(session.token, "abc123");
        assert_eq!(session.profile.unwrap().login, "кто-то");

        // Подтверждение без токена — не вход.
        assert!(matches!(
            status_from(0, parse(r#"{"code":0,"status":2}"#)),
            Err(QrError::Malformed)
        ));
        // И без профиля тоже: запоминать было бы некого.
        for raw in [
            r#"{"code":0,"status":2,"profileToken":{"token":"abc123"}}"#,
            r#"{"code":0,"status":2,"profile":null,"profileToken":{"token":"abc123"}}"#,
        ] {
            assert!(matches!(
                status_from(0, parse(raw)),
                Err(QrError::Malformed)
            ));
        }
    }
}
