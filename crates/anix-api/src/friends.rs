//! Друзья и чёрный список (`ProfileFriendApi`, `ProfileBlockListApi`).
//!
//! Заявка и принятие — один запрос (`request/send`): сервер сам решает,
//! отправить ли заявку или подтвердить встречную, и говорит об этом кодом.
//! Отозвать свою заявку и удалить из друзей — тоже один (`request/remove`).

use crate::client::{CODE_OK, Client, Request};
use crate::error::ApiError;
use crate::models::{Page, Profile};

/// Чем кончилась заявка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FriendOutcome {
    /// Встречная заявка подтверждена — теперь друзья.
    Confirmed,
    /// Заявка отправлена.
    Sent,
    /// Своя заявка отозвана.
    RequestRemoved,
    /// Дружба удалена.
    FriendshipRemoved,
    /// Сервер ответил успехом без уточнения.
    Done,
}

/// Почему заявка не прошла (`SendFriendRequestResponse`).
#[derive(Debug, thiserror::Error)]
pub enum FriendError {
    #[error("вы заблокировали этот профиль")]
    YouBlocked,
    #[error("этот профиль заблокировал вас")]
    BlockedYou,
    #[error("у вас максимум друзей")]
    LimitReached,
    #[error("у него максимум друзей")]
    TargetLimitReached,
    #[error("он не принимает заявки в друзья")]
    Disallowed,
    #[error("слишком много заявок")]
    RequestLimitReached,
    #[error("сервер отклонил заявку с кодом {code}")]
    Rejected { code: i32 },
    #[error(transparent)]
    Api(#[from] ApiError),
}

/// Входящие или исходящие заявки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FriendRequests {
    Incoming,
    Outgoing,
}

impl Client {
    /// Заявка в друзья или принятие встречной (`profile/friend/request/send/{id}`).
    pub async fn friend_request_send(&self, profile_id: i64) -> Result<FriendOutcome, FriendError> {
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(Request::get(format!(
                "profile/friend/request/send/{profile_id}"
            )))
            .await?;
        match code {
            CODE_OK => Ok(FriendOutcome::Done),
            2 => Ok(FriendOutcome::Confirmed),
            3 => Ok(FriendOutcome::Sent),
            4 => Err(FriendError::YouBlocked),
            5 => Err(FriendError::BlockedYou),
            6 => Err(FriendError::LimitReached),
            7 => Err(FriendError::TargetLimitReached),
            8 => Err(FriendError::Disallowed),
            9 => Err(FriendError::RequestLimitReached),
            code => Err(FriendError::Rejected { code }),
        }
    }

    /// Отозвать свою заявку или удалить из друзей (`…/request/remove/{id}`).
    pub async fn friend_request_remove(
        &self,
        profile_id: i64,
    ) -> Result<FriendOutcome, FriendError> {
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(Request::get(format!(
                "profile/friend/request/remove/{profile_id}"
            )))
            .await?;
        match code {
            CODE_OK => Ok(FriendOutcome::Done),
            2 => Ok(FriendOutcome::RequestRemoved),
            3 => Ok(FriendOutcome::FriendshipRemoved),
            code => Err(FriendError::Rejected { code }),
        }
    }

    /// Отклонить входящую заявку (`…/request/hide/{id}`).
    pub async fn friend_request_hide(&self, profile_id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "profile/friend/request/hide/{profile_id}"
            )))
            .await?;
        Ok(())
    }

    /// Входящие или исходящие заявки, страницами.
    pub async fn friend_requests(
        &self,
        which: FriendRequests,
        page: i64,
    ) -> Result<Page<Profile>, ApiError> {
        let side = match which {
            FriendRequests::Incoming => "in",
            FriendRequests::Outgoing => "out",
        };
        self.call_page(
            Request::get(format!("profile/friend/requests/{side}/{page}")),
            page,
        )
        .await
    }

    /// Чёрный список, страницами.
    pub async fn blocklist(&self, page: i64) -> Result<Page<Profile>, ApiError> {
        self.call_page(Request::get(format!("profile/blocklist/all/{page}")), page)
            .await
    }

    /// Добавить в чёрный список или убрать из него.
    pub async fn set_blocked(&self, profile_id: i64, blocked: bool) -> Result<(), ApiError> {
        let action = if blocked { "add" } else { "remove" };
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "profile/blocklist/{action}/{profile_id}"
            )))
            .await?;
        Ok(())
    }
}
