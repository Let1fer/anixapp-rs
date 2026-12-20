//! Вход по логину и паролю.
//!
//! OAuth (VK, Google, Telegram, Yandex) не реализован: он требует
//! `FIREBASE_API_KEY` от чужого проекта, см. открытые вопросы в
//! `docs/DECISIONS.md`.

use serde::Deserialize;

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::models::Profile;

/// Коды, которыми `auth/signIn` отвечает на неудачу.
const CODE_INVALID_LOGIN: i32 = 2;
const CODE_INVALID_PASSWORD: i32 = 3;

/// Почему не удалось войти.
#[derive(Debug, thiserror::Error)]
pub enum SignInError {
    #[error("неверный логин")]
    InvalidLogin,

    #[error("неверный пароль")]
    InvalidPassword,

    /// Код, которого нет в известном перечне. Держим отдельно, чтобы новое
    /// поведение сервера не выглядело как неверный пароль.
    #[error("вход отклонён с кодом {code}")]
    Rejected { code: i32 },

    #[error("сервер ответил успехом, но без токена")]
    NoToken,

    #[error(transparent)]
    Api(#[from] ApiError),
}

/// Успешный вход.
#[derive(Debug, Clone)]
pub struct Session {
    pub token: String,
    pub profile: Option<Profile>,
}

#[derive(Deserialize)]
struct SignInResponse {
    #[serde(default)]
    profile: Option<Profile>,
    #[serde(rename = "profileToken", default)]
    profile_token: Option<ProfileToken>,
}

#[derive(Deserialize)]
struct ProfileToken {
    token: String,
}

impl Client {
    /// Вход по логину и паролю.
    ///
    /// Токен в клиент не подставляется: решение, запоминать ли сессию,
    /// принимает вызывающий вместе с `anix-config`.
    pub async fn sign_in(&self, login: &str, password: &str) -> Result<Session, SignInError> {
        let request = Request::post(
            "auth/signIn",
            Body::Form(vec![
                ("login".to_owned(), login.to_owned()),
                ("password".to_owned(), password.to_owned()),
            ]),
        );

        // call_raw, а не call: код 2 и 3 здесь — это ответ по существу,
        // а не сбой запроса.
        let (code, response): (i32, SignInResponse) = self.call_raw(request).await?;
        match code {
            crate::client::CODE_OK => {}
            CODE_INVALID_LOGIN => return Err(SignInError::InvalidLogin),
            CODE_INVALID_PASSWORD => return Err(SignInError::InvalidPassword),
            code => return Err(SignInError::Rejected { code }),
        }

        let token = response
            .profile_token
            .map(|t| t.token)
            .ok_or(SignInError::NoToken)?;
        Ok(Session {
            token,
            profile: response.profile,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Разбор ответа проверяем отдельно от сети: подставлять реальные учётные
    /// данные в тесты нельзя, а форму ответа знать надо.
    fn parse(raw: &str) -> SignInResponse {
        serde_json::from_str(raw).unwrap()
    }

    #[test]
    fn failed_sign_in_body_parses_with_nulls() {
        // Реальный ответ на пустые логин и пароль.
        let response = parse(r#"{"code":3,"profile":null,"profileToken":null}"#);
        assert!(response.profile.is_none());
        assert!(response.profile_token.is_none());
    }

    #[test]
    fn successful_sign_in_body_yields_token_and_profile() {
        let response = parse(
            r#"{"code":0,
                "profile":{"id":42,"login":"кто-то","avatar":null},
                "profileToken":{"token":"abc123"}}"#,
        );
        assert_eq!(response.profile_token.unwrap().token, "abc123");
        assert_eq!(response.profile.unwrap().login, "кто-то");
    }

    #[test]
    fn token_without_profile_is_still_usable() {
        let response = parse(r#"{"code":0,"profileToken":{"token":"abc"}}"#);
        assert!(response.profile.is_none());
        assert_eq!(response.profile_token.unwrap().token, "abc");
    }
}
