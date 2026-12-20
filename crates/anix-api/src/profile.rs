//! Профиль: `GET /profile/{id}`.
//!
//! Модель живёт в `models::Profile` вместе с той, что приходит при входе:
//! это одна и та же сущность, и разводить их по двум типам значит однажды
//! показать в шапке одно, а на экране профиля другое.

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::models::{Friend, Page, Profile, Release};

#[derive(Debug, Deserialize)]
struct ProfileResponse {
    #[serde(default)]
    profile: Option<Profile>,
    /// Свой ли это профиль — сервер решает по токену.
    #[serde(default)]
    is_my_profile: bool,
}

/// Профиль и признак «это я».
#[derive(Debug, Clone, serde::Serialize)]
pub struct ProfileView {
    pub profile: Option<Profile>,
    /// Определяет сервер по токену; повторять его логику во фронте нельзя.
    pub is_mine: bool,
    /// Кто мы друг другу. Считает мост: нужен свой номер профиля
    /// (`crate::relation`), а клиент API его не знает.
    pub relation: crate::Relation,
}

/// Порядок в разделе «Оценки релизов».
///
/// Семь значений — ровно столько в меню `vote_sort`, и код это индекс плюс
/// единица (`ExtraReleaseVoteModel` читает `getItem(sort - 1)`). Отбор по
/// числу звёзд живёт в том же параметре: это не фильтр, а сортировка,
/// которая заодно отбрасывает всё лишнее (замер 2026-09-12 — при
/// `sort=5` в выдаче осталась одна тройка из двадцати пяти оценок).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoteSort {
    /// Сначала последние.
    #[default]
    Newest,
    Oldest,
    FiveStars,
    FourStars,
    ThreeStars,
    TwoStars,
    OneStar,
}

impl VoteSort {
    fn code(self) -> i32 {
        match self {
            Self::Newest => 1,
            Self::Oldest => 2,
            Self::FiveStars => 3,
            Self::FourStars => 4,
            Self::ThreeStars => 5,
            Self::TwoStars => 6,
            Self::OneStar => 7,
        }
    }
}

impl Client {
    /// Профиль по идентификатору. `profile: None` — профиля нет либо удалён.
    pub async fn profile(&self, id: i64) -> Result<ProfileView, ApiError> {
        let response: ProfileResponse = self.call(Request::get(format!("profile/{id}"))).await?;
        let relation = if response.is_my_profile {
            crate::Relation::Me
        } else {
            crate::Relation::None
        };
        Ok(ProfileView {
            profile: response.profile,
            is_mine: response.is_my_profile,
            relation,
        })
    }

    /// Поиск профилей по логину. Страницы считаются с нуля.
    ///
    /// Путь **во множественном числе** — `search/profiles/{page}`;
    /// `search/profile/{page}` отвечает 404 (замер 2026-09-13). Тело — тот
    /// же `SearchRequest`, что у поиска релизов и коллекций:
    /// `{"query": "..."}`. Поле `searchBy` сервер принимает, но выдача с
    /// ним и без него совпадает — не шлём его вовсе.
    ///
    /// Токен не нужен: без входа отвечает то же самое.
    ///
    /// Объект профиля здесь **беднее** всех прочих: десять полей против 91
    /// у `profile/{id}` — только то, из чего складывается строка выдачи.
    /// Ни счётчиков, ни статуса, ни `last_activity_time` в нём нет, и
    /// строить по этой выдаче что-либо, кроме строки, нельзя. Разбирается
    /// она нашей обычной [`Profile`]: у той всё необязательное помечено
    /// `#[serde(default)]`.
    pub async fn search_profiles(&self, query: &str, page: i64) -> Result<Page<Profile>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/profiles/{page}"),
                Body::Json(serde_json::json!({ "query": query })),
            ),
            page,
        )
        .await
    }

    /// Друзья профиля. Читается без токена, если профиль открыт.
    pub async fn profile_friends(
        &self,
        profile_id: i64,
        page: i64,
    ) -> Result<Page<Friend>, ApiError> {
        self.call_page(
            Request::get(format!("profile/friend/all/{profile_id}/{page}")),
            page,
        )
        .await
    }

    /// Оценённые релизы профиля — раздел «Оценки релизов».
    ///
    /// `sort` обязателен: без него сервер отвечает не JSON-ом, а пустотой,
    /// и разбор падает (замер 2026-09-12). Оценка приезжает в `my_vote`,
    /// дата — в `voted_at`; оба читает [`Release::own_vote`].
    pub async fn profile_release_votes(
        &self,
        profile_id: i64,
        page: i64,
        sort: VoteSort,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!("profile/vote/release/voted/{profile_id}/{page}"))
                .query("sort", sort.code()),
            page,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_counts_do_not_leak_through_the_sum() {
        let raw = r#"{
            "id": 100, "login": "spyrospb",
            "watching_count": 2, "plan_count": 3, "completed_count": 2,
            "is_counts_hidden": true
        }"#;
        let profile: Profile = serde_json::from_str(raw).unwrap();
        assert_eq!(
            profile.total_in_lists(),
            0,
            "скрытые счётчики не должны просачиваться суммой"
        );
    }

    #[test]
    fn counts_add_up_when_visible() {
        let raw = r#"{
            "id": 100, "login": "spyrospb",
            "watching_count": 2, "plan_count": 3, "completed_count": 2,
            "hold_on_count": 1, "dropped_count": 4
        }"#;
        let profile: Profile = serde_json::from_str(raw).unwrap();
        assert_eq!(profile.total_in_lists(), 12);
    }

    #[test]
    fn vote_sort_codes_match_the_menu() {
        assert_eq!(VoteSort::Newest.code(), 1);
        assert_eq!(VoteSort::Oldest.code(), 2);
        assert_eq!(VoteSort::FiveStars.code(), 3);
        assert_eq!(VoteSort::OneStar.code(), 7);
    }

    #[test]
    fn deleted_profile_answers_with_null() {
        // Так отвечает `/profile/2`: код 2 и пустой профиль.
        let raw = r#"{"code": 2, "profile": null, "is_my_profile": false}"#;
        let response: ProfileResponse = serde_json::from_str(raw).unwrap();
        assert!(response.profile.is_none());
        assert!(!response.is_my_profile);
    }
}
