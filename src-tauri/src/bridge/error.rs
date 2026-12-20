//! Ошибки моста.
//!
//! Наружу уходят структурой `{ kind, message }`, а не строкой: по `kind` фронт
//! принимает решение (показать форму входа, предложить повтор), а `message`
//! только показывает.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    // From пишем руками: код 401 должен становиться NotSignedIn.
    #[error(transparent)]
    Api(anix_api::ApiError),

    #[error(transparent)]
    SignIn(#[from] anix_api::SignInError),

    /// Регистрация и восстановление пароля: у каждой причины свой `kind`,
    /// по нему фронт выбирает текст и поле, которое подсветить.
    #[error(transparent)]
    Auth(#[from] anix_api::AuthError),

    #[error(transparent)]
    Comment(anix_api::CommentError),

    #[error(transparent)]
    Friend(anix_api::FriendError),

    #[error(transparent)]
    Preference(anix_api::PreferenceError),

    #[error(transparent)]
    Resolve(#[from] anix_resolve::ResolveError),

    #[error(transparent)]
    Config(#[from] anix_config::ConfigError),

    #[error(transparent)]
    Queue(#[from] anix_download::queue::QueueError),

    #[error("{0}")]
    BadInput(String),

    /// API отказал по токену. Отдельно от [`Self::Api`], потому что реакция
    /// другая: предложить вход, а не показать «ошибка API».
    #[error("требуется вход")]
    NotSignedIn,
}

impl BridgeError {
    /// Машиночитаемый вид ошибки.
    fn kind(&self) -> &'static str {
        match self {
            Self::SignIn(anix_api::SignInError::InvalidLogin) => "invalid_login",
            Self::SignIn(anix_api::SignInError::InvalidPassword) => "invalid_password",
            Self::SignIn(_) => "sign_in",
            Self::Auth(error) => auth_kind(error),
            Self::Comment(error) => comment_kind(error),
            Self::Friend(error) => friend_kind(error),
            Self::Preference(error) => preference_kind(error),
            Self::Api(anix_api::ApiError::Network { .. }) => "network",
            Self::Api(_) => "api",
            Self::NotSignedIn => "not_signed_in",
            Self::Resolve(_) => "resolve",
            Self::Config(_) | Self::Queue(_) => "config",
            Self::BadInput(_) => "bad_input",
        }
    }
}

fn comment_kind(error: &anix_api::CommentError) -> &'static str {
    use anix_api::CommentError::*;
    match error {
        TooShort => "comment_too_short",
        TooLong => "comment_too_long",
        LimitReached => "comment_limit",
        Blocked => "comment_blocked",
        NotFound | Deleted => "comment_gone",
        NotOwned => "comment_not_owned",
        TargetNotFound => "comment_target",
        Api(anix_api::ApiError::Network { .. }) => "network",
        Rejected { .. } | Api(_) => "comment_rejected",
    }
}

fn friend_kind(error: &anix_api::FriendError) -> &'static str {
    use anix_api::FriendError::*;
    match error {
        YouBlocked => "friend_you_blocked",
        BlockedYou => "friend_blocked_you",
        LimitReached => "friend_limit",
        TargetLimitReached => "friend_target_limit",
        Disallowed => "friend_disallowed",
        RequestLimitReached => "friend_request_limit",
        Rejected { .. } | Api(_) => "friend_rejected",
    }
}

fn preference_kind(error: &anix_api::PreferenceError) -> &'static str {
    use anix_api::PreferenceError::*;
    match error {
        InvalidLogin => "login_invalid",
        LoginTaken => "login_taken",
        LoginTooSoon => "login_too_soon",
        InvalidPassword => "password_invalid",
        WrongCurrentPassword => "password_current_wrong",
        InvalidSocial(_) => "social_invalid",
        Rejected { .. } | Api(_) => "preference_rejected",
    }
}

impl From<anix_api::PreferenceError> for BridgeError {
    fn from(error: anix_api::PreferenceError) -> Self {
        match error {
            anix_api::PreferenceError::Api(api) => Self::from(api),
            other => Self::Preference(other),
        }
    }
}

impl From<anix_api::FriendError> for BridgeError {
    fn from(error: anix_api::FriendError) -> Self {
        match error {
            anix_api::FriendError::Api(api) => Self::from(api),
            other => Self::Friend(other),
        }
    }
}

/// 401 внутри ошибки комментария — тот же «нужен вход».
impl From<anix_api::CommentError> for BridgeError {
    fn from(error: anix_api::CommentError) -> Self {
        match error {
            anix_api::CommentError::Api(api) => Self::from(api),
            other => Self::Comment(other),
        }
    }
}

fn auth_kind(error: &anix_api::AuthError) -> &'static str {
    use anix_api::AuthError::*;
    match error {
        InvalidLogin => "login_invalid",
        LoginTaken => "login_taken",
        InvalidEmail => "email_invalid",
        EmailTaken => "email_taken",
        EmailDisallowed => "email_disallowed",
        InvalidPassword => "password_invalid",
        CodeAlreadySent => "code_already_sent",
        CodeCannotSend => "code_cannot_send",
        TooMany => "too_many",
        CodeInvalid => "code_invalid",
        CodeExpired => "code_expired",
        InvalidHash => "hash_invalid",
        ProfileNotFound => "profile_not_found",
        Api(anix_api::ApiError::Network { .. }) => "network",
        Rejected { .. } | NoToken | Api(_) => "auth_rejected",
    }
}

impl From<anix_api::ApiError> for BridgeError {
    fn from(error: anix_api::ApiError) -> Self {
        if error.is_unauthorized() {
            Self::NotSignedIn
        } else {
            Self::Api(error)
        }
    }
}

impl Serialize for BridgeError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("BridgeError", 2)?;
        state.serialize_field("kind", self.kind())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_in_failures_get_distinct_kinds() {
        let login = BridgeError::from(anix_api::SignInError::InvalidLogin);
        let password = BridgeError::from(anix_api::SignInError::InvalidPassword);
        assert_eq!(login.kind(), "invalid_login");
        assert_eq!(password.kind(), "invalid_password");
    }

    #[test]
    fn unauthorized_api_error_becomes_not_signed_in() {
        // Реальный ответ на запрос своего списка без токена.
        let api = anix_api::ApiError::Api {
            path: "profile/list/all/1/0".into(),
            code: anix_api::CODE_UNAUTHORIZED,
        };
        assert_eq!(BridgeError::from(api).kind(), "not_signed_in");
    }

    #[test]
    fn other_api_errors_stay_api() {
        let api = anix_api::ApiError::Api {
            path: "release/1".into(),
            code: 2,
        };
        assert_eq!(BridgeError::from(api).kind(), "api");
    }

    #[test]
    fn auth_failures_get_distinct_kinds() {
        let taken = BridgeError::from(anix_api::AuthError::LoginTaken);
        assert_eq!(taken.kind(), "login_taken");
        let code = BridgeError::from(anix_api::AuthError::CodeExpired);
        assert_eq!(code.kind(), "code_expired");
        let odd = BridgeError::from(anix_api::AuthError::Rejected { code: 99 });
        assert_eq!(odd.kind(), "auth_rejected");
    }

    #[test]
    fn serializes_as_kind_and_message() {
        let json = serde_json::to_value(BridgeError::BadInput("пустая ссылка".into())).unwrap();
        assert_eq!(json["kind"], "bad_input");
        assert_eq!(json["message"], "пустая ссылка");
    }
}
