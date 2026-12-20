//! Свой профиль и приватность (`ProfilePreferenceApi` оригинала,
//! `docs/SOCIAL.md`, §4).

use serde::{Deserialize, Serialize};

use crate::client::{Body, CODE_OK, Client, Request};
use crate::error::ApiError;

/// Кто видит: 0 — все, 1 — только друзья, 2 — только я. У заявок в друзья
/// только 0 — все и 1 — никто (`privacy_values`,
/// `privacy_friend_requests_values` в ресурсах оригинала).
pub type Permission = i32;

/// Настройки своего профиля (`profile/preference/my`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Preferences {
    /// Комментарии, коллекции, видео и друзья.
    #[serde(default)]
    pub privacy_counts: Permission,
    /// Статистика, оценки и история просмотра.
    #[serde(default)]
    pub privacy_stats: Permission,
    /// Соцсети.
    #[serde(default)]
    pub privacy_social: Permission,
    /// Кто может звать в друзья: 0 — все, 1 — никто.
    #[serde(default)]
    pub privacy_friend_requests: Permission,
    /// Скрывать онлайн и время последнего визита.
    #[serde(default)]
    pub is_incognito: bool,
    /// Менять аватар временно запрещено — и до какого времени (мс эпохи).
    #[serde(default)]
    pub is_change_avatar_banned: bool,
    #[serde(default)]
    pub ban_change_avatar_expires: i64,
    #[serde(default)]
    pub is_change_login_banned: bool,
    #[serde(default)]
    pub ban_change_login_expires: i64,
    /// Подсказка почты аккаунта («a***@mail.ru»).
    #[serde(default)]
    pub email_hint: Option<String>,
}

/// Что настраивается выбором «кто видит».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyField {
    Counts,
    Stats,
    Social,
    FriendRequests,
}

impl PrivacyField {
    fn path(self) -> &'static str {
        match self {
            Self::Counts => "counts",
            Self::Stats => "stats",
            Self::Social => "social",
            Self::FriendRequests => "friendRequests",
        }
    }
}

/// Ссылки на соцсети (`profile/preference/social`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocialPages {
    #[serde(default)]
    pub vk_page: String,
    #[serde(default)]
    pub tg_page: String,
    #[serde(default)]
    pub inst_page: String,
    #[serde(default)]
    pub tt_page: String,
    #[serde(default)]
    pub discord_page: String,
}

/// Можно ли сменить ник и когда (`profile/preference/login/info`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginInfo {
    #[serde(default)]
    pub is_change_available: bool,
    /// Секунды эпохи.
    #[serde(default)]
    pub next_change_available_at: i64,
    #[serde(default)]
    pub last_change_at: i64,
}

/// Почему правка профиля не прошла.
#[derive(Debug, thiserror::Error)]
pub enum PreferenceError {
    #[error("ник указан некорректно")]
    InvalidLogin,
    #[error("ник уже занят")]
    LoginTaken,
    #[error("ник пока нельзя сменить")]
    LoginTooSoon,
    #[error("новый пароль не подходит")]
    InvalidPassword,
    #[error("текущий пароль неверен")]
    WrongCurrentPassword,
    /// Неверная ссылка на соцсеть: какая — по имени поля.
    #[error("неверная ссылка: {0}")]
    InvalidSocial(&'static str),
    #[error("сервер отклонил правку с кодом {code}")]
    Rejected { code: i32 },
    #[error(transparent)]
    Api(#[from] ApiError),
}

#[derive(Deserialize)]
struct TokenAnswer {
    #[serde(default)]
    token: Option<String>,
}

fn check(code: i32, table: fn(i32) -> Option<PreferenceError>) -> Result<(), PreferenceError> {
    if code == CODE_OK {
        return Ok(());
    }
    Err(table(code).unwrap_or(PreferenceError::Rejected { code }))
}

impl Client {
    /// Свои настройки и приватность.
    pub async fn preferences(&self) -> Result<Preferences, ApiError> {
        self.call(Request::get("profile/preference/my")).await
    }

    /// «Кто видит» одного раздела.
    pub async fn set_privacy(
        &self,
        field: PrivacyField,
        permission: Permission,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::post(
                format!("profile/preference/privacy/{}/edit", field.path()),
                Body::Json(serde_json::json!({ "permission": permission })),
            ))
            .await?;
        Ok(())
    }

    /// Переключает инкогнито: запрос без параметров переворачивает признак.
    pub async fn toggle_incognito(&self) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get("profile/preference/privacy/incognito/edit"))
            .await?;
        Ok(())
    }

    /// Статус под ником.
    pub async fn set_status(&self, status: &str) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::post(
                "profile/preference/status/edit",
                Body::Json(serde_json::json!({ "status": status })),
            ))
            .await?;
        Ok(())
    }

    /// Свои ссылки на соцсети.
    pub async fn social_pages(&self) -> Result<SocialPages, ApiError> {
        self.call(Request::get("profile/preference/social")).await
    }

    /// Правка ссылок на соцсети (`SocialEditResponse`: 2–6 — неверная ссылка).
    pub async fn set_social_pages(&self, pages: &SocialPages) -> Result<(), PreferenceError> {
        let body = serde_json::json!({
            "vkPage": pages.vk_page,
            "tgPage": pages.tg_page,
            "instPage": pages.inst_page,
            "ttPage": pages.tt_page,
            "discordPage": pages.discord_page,
        });
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(Request::post(
                "profile/preference/social/edit",
                Body::Json(body),
            ))
            .await?;
        check(code, |code| match code {
            2 => Some(PreferenceError::InvalidSocial("ВКонтакте")),
            3 => Some(PreferenceError::InvalidSocial("Telegram")),
            4 => Some(PreferenceError::InvalidSocial("Instagram")),
            5 => Some(PreferenceError::InvalidSocial("TikTok")),
            6 => Some(PreferenceError::InvalidSocial("Discord")),
            _ => None,
        })
    }

    /// Можно ли сейчас сменить ник.
    pub async fn login_info(&self) -> Result<LoginInfo, ApiError> {
        self.call(Request::post(
            "profile/preference/login/info",
            Body::Form(Vec::new()),
        ))
        .await
    }

    /// Смена ника (`ChangeLoginResponse`: 2 — неверный, 3 — занят, 4 — рано).
    pub async fn change_login(&self, login: &str) -> Result<(), PreferenceError> {
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(
                Request::post("profile/preference/login/change", Body::Form(Vec::new()))
                    .query("login", login),
            )
            .await?;
        check(code, |code| match code {
            2 => Some(PreferenceError::InvalidLogin),
            3 => Some(PreferenceError::LoginTaken),
            4 => Some(PreferenceError::LoginTooSoon),
            _ => None,
        })
    }

    /// Смена пароля. Сервер выдаёт новый токен — прежний после смены не
    /// годится, и его надо подставить и сохранить (`ChangePasswordResponse`:
    /// 2 — неверный новый, 3 — неверный текущий).
    pub async fn change_password(
        &self,
        current: &str,
        new: &str,
    ) -> Result<Option<String>, PreferenceError> {
        let (code, answer): (i32, TokenAnswer) = self
            .call_raw(Request::post(
                "profile/preference/password/change",
                Body::Form(vec![
                    ("current".to_owned(), current.to_owned()),
                    ("new".to_owned(), new.to_owned()),
                ]),
            ))
            .await?;
        check(code, |code| match code {
            2 => Some(PreferenceError::InvalidPassword),
            3 => Some(PreferenceError::WrongCurrentPassword),
            _ => None,
        })?;
        Ok(answer.token.filter(|token| !token.is_empty()))
    }

    /// Новый аватар: картинка формой `multipart`, как у оригинала.
    pub async fn set_avatar(
        &self,
        file_name: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::post(
                "profile/preference/avatar/edit",
                Body::File {
                    field: "image".to_owned(),
                    file_name: file_name.to_owned(),
                    mime: mime.to_owned(),
                    bytes,
                },
            ))
            .await?;
        Ok(())
    }

    /// Убрать аватар.
    pub async fn delete_avatar(&self) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get("profile/preference/avatar/delete"))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_parse_privacy_and_bans() {
        let raw = r#"{"code":0,"privacy_counts":1,"privacy_stats":2,"privacy_social":0,
            "privacy_friend_requests":1,"is_incognito":true,"is_change_login_banned":false,
            "email_hint":"a***@mail.ru"}"#;
        let parsed: Preferences = serde_json::from_str(raw).unwrap();
        assert_eq!((parsed.privacy_counts, parsed.privacy_stats), (1, 2));
        assert_eq!(parsed.privacy_friend_requests, 1);
        assert!(parsed.is_incognito);
        assert_eq!(parsed.email_hint.as_deref(), Some("a***@mail.ru"));
    }

    #[test]
    fn privacy_paths_match_the_api() {
        assert_eq!(PrivacyField::FriendRequests.path(), "friendRequests");
        assert_eq!(PrivacyField::Counts.path(), "counts");
    }
}
