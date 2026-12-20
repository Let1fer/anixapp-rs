//! Регистрация по почте и восстановление пароля.
//!
//! Обе дороги двухшаговые, как у оригинала (`AuthApi.java`): первый запрос
//! отправляет код на почту и возвращает `hash`, второй — тот же набор полей,
//! `hash` и код из письма — отвечает профилем и токеном, то есть сразу
//! входом. Отправить код ещё раз — третий запрос с тем же `hash`.
//!
//! Firebase здесь не участвует: это вход по паролю, а не через соцсети.
//!
//! Коды ответов у каждого эндпоинта свои (`SignUpResponse`,
//! `VerifyResponse`, `RestoreResponse`…), одно число значит разное: 3 у
//! регистрации — неверная почта, у восстановления — «код уже отправлен».
//! Поэтому коды переводятся в [`AuthError`] таблицей на эндпоинт.

use serde::Deserialize;

use crate::auth::Session;
use crate::client::{Body, CODE_OK, Client, Request};
use crate::error::ApiError;
use crate::models::Profile;

/// Почему шаг регистрации или восстановления не прошёл.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("никнейм указан некорректно")]
    InvalidLogin,
    #[error("никнейм уже занят")]
    LoginTaken,
    #[error("неверная почта")]
    InvalidEmail,
    #[error("почта уже занята")]
    EmailTaken,
    #[error("регистрация через эту почту невозможна")]
    EmailDisallowed,
    #[error("пароль не подходит")]
    InvalidPassword,
    #[error("код уже отправлен")]
    CodeAlreadySent,
    #[error("код не может быть отправлен")]
    CodeCannotSend,
    #[error("слишком много регистраций")]
    TooMany,
    #[error("неверный код")]
    CodeInvalid,
    #[error("код больше не действует")]
    CodeExpired,
    #[error("проверка не прошла, начните заново")]
    InvalidHash,
    #[error("профиль не найден")]
    ProfileNotFound,
    /// Код, которого нет в таблице: новое поведение сервера не должно
    /// выдавать себя за знакомую ошибку.
    #[error("сервер отклонил запрос с кодом {code}")]
    Rejected { code: i32 },
    #[error("сервер ответил успехом, но без токена")]
    NoToken,
    #[error(transparent)]
    Api(#[from] ApiError),
}

/// Код отправлен: чем подтверждать и до какого времени он действует.
#[derive(Debug, Clone)]
pub struct CodeSent {
    pub hash: String,
    /// Когда код перестанет действовать, миллисекунды эпохи. Ноль — сервер
    /// не сказал.
    pub expires_at: i64,
}

#[derive(Deserialize)]
struct CodeResponse {
    #[serde(default)]
    hash: String,
    #[serde(rename = "codeTimestampExpires", default)]
    code_expires: i64,
    #[serde(rename = "timestampExpires", default)]
    expires: i64,
}

#[derive(Deserialize)]
struct TokenResponse {
    #[serde(default)]
    profile: Option<Profile>,
    #[serde(rename = "profileToken", default)]
    profile_token: Option<ProfileToken>,
}

#[derive(Deserialize)]
struct ProfileToken {
    token: String,
}

/// Таблицы кодов по эндпоинтам — из классов ответов оригинала.
mod codes {
    use super::AuthError::{self, *};

    pub fn sign_up(code: i32) -> AuthError {
        match code {
            2 => InvalidLogin,
            3 => InvalidEmail,
            4 => InvalidPassword,
            5 => LoginTaken,
            6 => EmailTaken,
            7 => CodeAlreadySent,
            8 => CodeCannotSend,
            9 => EmailDisallowed,
            10 => TooMany,
            code => Rejected { code },
        }
    }

    pub fn verify(code: i32) -> AuthError {
        match code {
            2 => InvalidLogin,
            3 => InvalidEmail,
            4 => InvalidPassword,
            5 => LoginTaken,
            6 => EmailTaken,
            7 => CodeInvalid,
            8 => CodeExpired,
            9 => InvalidHash,
            10 => EmailDisallowed,
            11 => TooMany,
            code => Rejected { code },
        }
    }

    pub fn resend(code: i32) -> AuthError {
        match code {
            2 => InvalidLogin,
            3 => InvalidEmail,
            4 => InvalidPassword,
            5 => InvalidHash,
            6 => CodeCannotSend,
            code => Rejected { code },
        }
    }

    pub fn restore(code: i32) -> AuthError {
        match code {
            2 => ProfileNotFound,
            3 => CodeAlreadySent,
            4 => CodeCannotSend,
            code => Rejected { code },
        }
    }

    pub fn restore_verify(code: i32) -> AuthError {
        match code {
            2 => ProfileNotFound,
            3 => InvalidPassword,
            4 => CodeInvalid,
            5 => CodeExpired,
            6 => InvalidHash,
            code => Rejected { code },
        }
    }

    pub fn restore_resend(code: i32) -> AuthError {
        match code {
            2 => ProfileNotFound,
            3 => InvalidHash,
            4 => CodeCannotSend,
            code => Rejected { code },
        }
    }
}

fn form(fields: &[(&str, &str)]) -> Body {
    Body::Form(
        fields
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    )
}

impl Client {
    async fn code_step(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        table: fn(i32) -> AuthError,
    ) -> Result<CodeSent, AuthError> {
        let (code, response): (i32, CodeResponse) =
            self.call_raw(Request::post(path, form(fields))).await?;
        if code != CODE_OK {
            return Err(table(code));
        }
        Ok(CodeSent {
            hash: response.hash,
            expires_at: response.code_expires.max(response.expires),
        })
    }

    async fn token_step(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        table: fn(i32) -> AuthError,
    ) -> Result<Session, AuthError> {
        let (code, response): (i32, TokenResponse) =
            self.call_raw(Request::post(path, form(fields))).await?;
        if code != CODE_OK {
            return Err(table(code));
        }
        let token = response
            .profile_token
            .map(|token| token.token)
            .ok_or(AuthError::NoToken)?;
        Ok(Session {
            token,
            profile: response.profile,
        })
    }

    /// Регистрация, шаг первый: на почту уходит код (`auth/signUp`).
    pub async fn sign_up(
        &self,
        login: &str,
        email: &str,
        password: &str,
    ) -> Result<CodeSent, AuthError> {
        self.code_step(
            "auth/signUp",
            &[("login", login), ("email", email), ("password", password)],
            codes::sign_up,
        )
        .await
    }

    /// Регистрация, шаг второй: код из письма — и сразу вход (`auth/verify`).
    pub async fn sign_up_verify(
        &self,
        login: &str,
        email: &str,
        password: &str,
        hash: &str,
        code: &str,
    ) -> Result<Session, AuthError> {
        self.token_step(
            "auth/verify",
            &[
                ("login", login),
                ("email", email),
                ("password", password),
                ("hash", hash),
                ("code", code),
            ],
            codes::verify,
        )
        .await
    }

    /// Отправить код регистрации ещё раз (`auth/resend`).
    pub async fn sign_up_resend(
        &self,
        login: &str,
        email: &str,
        password: &str,
        hash: &str,
    ) -> Result<CodeSent, AuthError> {
        let sent = self
            .code_step(
                "auth/resend",
                &[
                    ("login", login),
                    ("email", email),
                    ("password", password),
                    ("hash", hash),
                ],
                codes::resend,
            )
            .await?;
        // Повтор `hash` не меняет и в ответе его не присылает.
        Ok(CodeSent {
            hash: if sent.hash.is_empty() {
                hash.to_owned()
            } else {
                sent.hash
            },
            ..sent
        })
    }

    /// Восстановление, шаг первый: никнейм или почта — код уходит на почту
    /// профиля (`auth/restore`).
    pub async fn restore_password(&self, data: &str) -> Result<CodeSent, AuthError> {
        self.code_step("auth/restore", &[("data", data)], codes::restore)
            .await
    }

    /// Восстановление, шаг второй: новый пароль и код — и сразу вход
    /// (`auth/restore/verify`).
    pub async fn restore_verify(
        &self,
        data: &str,
        password: &str,
        hash: &str,
        code: &str,
    ) -> Result<Session, AuthError> {
        self.token_step(
            "auth/restore/verify",
            &[
                ("data", data),
                ("password", password),
                ("hash", hash),
                ("code", code),
            ],
            codes::restore_verify,
        )
        .await
    }

    /// Отправить код восстановления ещё раз (`auth/restore/resend`).
    pub async fn restore_resend(
        &self,
        data: &str,
        password: &str,
        hash: &str,
    ) -> Result<CodeSent, AuthError> {
        let sent = self
            .code_step(
                "auth/restore/resend",
                &[("data", data), ("password", password), ("hash", hash)],
                codes::restore_resend,
            )
            .await?;
        Ok(CodeSent {
            hash: if sent.hash.is_empty() {
                hash.to_owned()
            } else {
                sent.hash
            },
            ..sent
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_number_means_different_things_per_endpoint() {
        assert!(matches!(codes::sign_up(3), AuthError::InvalidEmail));
        assert!(matches!(codes::restore(3), AuthError::CodeAlreadySent));
        assert!(matches!(codes::verify(7), AuthError::CodeInvalid));
        assert!(matches!(codes::restore_verify(5), AuthError::CodeExpired));
        assert!(matches!(
            codes::sign_up(42),
            AuthError::Rejected { code: 42 }
        ));
    }

    #[test]
    fn code_response_reads_both_expiry_names() {
        let sign_up: CodeResponse =
            serde_json::from_str(r#"{"code":0,"hash":"h","codeTimestampExpires":5}"#).unwrap();
        assert_eq!((sign_up.hash.as_str(), sign_up.code_expires), ("h", 5));
        let resend: CodeResponse =
            serde_json::from_str(r#"{"code":0,"timestampExpires":9}"#).unwrap();
        assert_eq!(resend.expires, 9);
        assert!(resend.hash.is_empty());
    }
}
