//! Списки профиля: «смотрю», «в планах», «просмотрено», «отложено», «брошено».
//!
//! Чужие публичные списки читаются без токена, свои — только с ним: без токена
//! API отвечает `{"code":401}`.

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::models::{Page, Release};

/// Порядок в списках профиля.
///
/// Восемь значений: «измерение × направление», четыре пары. Сортировка по
/// рейтингу у списков **есть** — это исправление: раньше здесь было записано,
/// что её нет. В меню оригинала (`bookmarks_sort`) она четвёртым пунктом, а
/// коды взяты из `ExtraBookmarksModel`, который переводит код в подпись:
/// 1/2 — по добавлению, 3/4 — по году, 5/6 — по алфавиту, 7/8 — по рейтингу.
/// Проверено живьём 2026-09-12: `sort=7` поднимает наверх 4.91, `sort=8` —
/// 3.69 в одном и том же списке из 306 записей.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookmarkSort {
    /// Сначала недавно добавленные — как в приложении по умолчанию.
    #[default]
    AddedNew,
    AddedOld,
    YearNew,
    YearOld,
    TitleAsc,
    TitleDesc,
    /// Сначала с высокой оценкой.
    RatingHigh,
    RatingLow,
}

impl BookmarkSort {
    fn code(self) -> i32 {
        match self {
            Self::AddedNew => 1,
            Self::AddedOld => 2,
            Self::YearNew => 3,
            Self::YearOld => 4,
            Self::TitleAsc => 5,
            Self::TitleDesc => 6,
            Self::RatingHigh => 7,
            Self::RatingLow => 8,
        }
    }
}

/// Что делать с анонсами в списке.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnounceFilter {
    #[default]
    Show,
    Hide,
    /// Только анонсы — так удобно смотреть, что скоро выйдет из «в планах».
    Only,
}

impl AnnounceFilter {
    fn code(self) -> i32 {
        match self {
            Self::Show => 0,
            Self::Hide => 1,
            Self::Only => 2,
        }
    }
}

/// Список, в который добавлен релиз.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum BookmarkList {
    Watching,
    Planned,
    Completed,
    OnHold,
    Dropped,
}

impl BookmarkList {
    fn code(self) -> i32 {
        match self {
            Self::Watching => 1,
            Self::Planned => 2,
            Self::Completed => 3,
            Self::OnHold => 4,
            Self::Dropped => 5,
        }
    }

    /// Список по коду из ответа API.
    pub fn from_code(code: i32) -> Option<Self> {
        Self::all().into_iter().find(|list| list.code() == code)
    }

    /// Все списки в порядке, в котором их показывают в приложении.
    pub fn all() -> [Self; 5] {
        [
            Self::Watching,
            Self::Planned,
            Self::Completed,
            Self::OnHold,
            Self::Dropped,
        ]
    }
}

/// `code`, которым API отвечает на промах случайного выбора.
const RANDOM_MISS: i32 = 2;

impl Client {
    /// Свой список. Требует токена: без него API отвечает
    /// [`ApiError::is_unauthorized`].
    pub async fn bookmarks(
        &self,
        list: BookmarkList,
        page: i64,
        sort: BookmarkSort,
        announce: AnnounceFilter,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!("profile/list/all/{}/{page}", list.code()))
                .query("sort", sort.code())
                .query("filter_announce", announce.code()),
            page,
        )
        .await
    }

    /// «Избранное» — отдельная сущность, а не шестой список профиля.
    pub async fn favorites(
        &self,
        page: i64,
        sort: BookmarkSort,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!("favorite/all/{page}")).query("sort", sort.code()),
            page,
        )
        .await
    }

    pub async fn add_favorite(&self, release_id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!("favorite/add/{release_id}")))
            .await?;
        Ok(())
    }

    pub async fn remove_favorite(&self, release_id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!("favorite/delete/{release_id}")))
            .await?;
        Ok(())
    }

    /// История просмотров. Порядка у неё нет: она и так по времени.
    pub async fn history(&self, page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(Request::get(format!("history/{page}")), page)
            .await
    }

    /// Поиск внутри своего списка — серверный, отдельным эндпоинтом.
    pub async fn search_in_list(
        &self,
        list: BookmarkList,
        query: &str,
        page: i64,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/profile/list/{}/{page}", list.code()),
                Body::Json(serde_json::json!({ "query": query })),
            ),
            page,
        )
        .await
    }

    pub async fn search_favorites(
        &self,
        query: &str,
        page: i64,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/favorites/{page}"),
                Body::Json(serde_json::json!({ "query": query })),
            ),
            page,
        )
        .await
    }

    pub async fn search_history(&self, query: &str, page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/history/{page}"),
                Body::Json(serde_json::json!({ "query": query })),
            ),
            page,
        )
        .await
    }

    /// Список чужого профиля. Работает и без токена, если профиль открыт.
    ///
    /// Порядок здесь тот же, что у своего списка: эндпоинт принимает `sort`
    /// (dex, `ProfileListApi.profileListByProfile`), и раньше мы его просто
    /// не слали.
    pub async fn profile_bookmarks(
        &self,
        profile_id: i64,
        list: BookmarkList,
        page: i64,
        sort: BookmarkSort,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!(
                "profile/list/all/{profile_id}/{}/{page}",
                list.code()
            ))
            .query("sort", sort.code()),
            page,
        )
        .await
    }

    /// Случайный релиз из списка профиля — кнопка «Открыть случайный».
    ///
    /// Читается анонимно, как и сам список: идентификатор профиля в пути,
    /// а не в токене. `Ok(None)` — не нашлось, а не ошибка.
    pub async fn random_from_list(
        &self,
        profile_id: i64,
        list: BookmarkList,
    ) -> Result<Option<Release>, ApiError> {
        self.random_release_at(&format!(
            "release/random/profile/list/{profile_id}/{}",
            list.code()
        ))
        .await
    }

    /// Случайный релиз из своего избранного. Требует токена: профиль здесь
    /// не в пути, сервер берёт его из токена.
    pub async fn random_favorite(&self) -> Result<Option<Release>, ApiError> {
        self.random_release_at("release/random/favorite").await
    }

    /// Случайный релиз из коллекции — большая кнопка внизу её страницы.
    ///
    /// Этот эндпоинт **промахивается**: на тридцати запросах к коллекции 510
    /// четыре ответили `code: 2` с пустым релизом (замер 2026-09-12), то есть
    /// выбрали запись, которой уже нет. Поэтому один повтор — без него
    /// кнопка отказывала бы каждый восьмой раз.
    pub async fn random_from_collection(
        &self,
        collection_id: i64,
    ) -> Result<Option<Release>, ApiError> {
        let path = format!("release/collection/{collection_id}/random");
        match self.random_release_at(&path).await? {
            Some(release) => Ok(Some(release)),
            None => self.random_release_at(&path).await,
        }
    }

    /// Общий разбор ответа «дай случайный релиз».
    ///
    /// `code: 2` здесь значит «не нашлось», а не сбой: так же, как у
    /// [`Client::release`](crate::Client::release) на несуществующем
    /// идентификаторе.
    async fn random_release_at(&self, path: &str) -> Result<Option<Release>, ApiError> {
        #[derive(serde::Deserialize)]
        struct Response {
            #[serde(default)]
            release: Option<Release>,
        }
        let (code, response): (i32, Response) = self.call_raw(Request::get(path)).await?;
        match code {
            crate::client::CODE_OK => Ok(response.release),
            RANDOM_MISS => Ok(None),
            code => Err(ApiError::Api {
                path: path.to_owned(),
                code,
            }),
        }
    }

    /// Добавляет релиз в список.
    pub async fn add_to_list(&self, list: BookmarkList, release_id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "profile/list/add/{}/{release_id}",
                list.code()
            )))
            .await?;
        Ok(())
    }

    /// Убирает релиз из списка.
    pub async fn remove_from_list(
        &self,
        list: BookmarkList,
        release_id: i64,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "profile/list/delete/{}/{release_id}",
                list.code()
            )))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_api() {
        assert_eq!(BookmarkList::Watching.code(), 1);
        assert_eq!(BookmarkList::Planned.code(), 2);
        assert_eq!(BookmarkList::Completed.code(), 3);
        assert_eq!(BookmarkList::OnHold.code(), 4);
        assert_eq!(BookmarkList::Dropped.code(), 5);
    }

    #[test]
    fn sort_codes_cover_all_four_dimensions() {
        // Пары «измерение × направление» из меню `bookmarks_sort`.
        let codes: Vec<i32> = [
            BookmarkSort::AddedNew,
            BookmarkSort::AddedOld,
            BookmarkSort::YearNew,
            BookmarkSort::YearOld,
            BookmarkSort::TitleAsc,
            BookmarkSort::TitleDesc,
            BookmarkSort::RatingHigh,
            BookmarkSort::RatingLow,
        ]
        .iter()
        .map(|sort| sort.code())
        .collect();
        assert_eq!(codes, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn rating_sort_survives_json_round_trip() {
        // Так порядок приезжает из фронта.
        let sort: BookmarkSort = serde_json::from_str(r#""rating_high""#).unwrap();
        assert_eq!(sort, BookmarkSort::RatingHigh);
        assert_eq!(serde_json::to_string(&sort).unwrap(), r#""rating_high""#);
    }

    #[test]
    fn all_lists_are_distinct_and_complete() {
        let codes: Vec<i32> = BookmarkList::all().iter().map(|l| l.code()).collect();
        assert_eq!(codes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn codes_round_trip() {
        for list in BookmarkList::all() {
            assert_eq!(BookmarkList::from_code(list.code()), Some(list));
        }
        // 0 в поле profile_list_status значит «ни в одном списке».
        assert_eq!(BookmarkList::from_code(0), None);
        assert_eq!(BookmarkList::from_code(9), None);
    }

    #[test]
    fn named_variants_survive_json_round_trip() {
        // Так список приезжает из фронта.
        let list: BookmarkList = serde_json::from_str(r#""on_hold""#).unwrap();
        assert_eq!(list, BookmarkList::OnHold);
        assert_eq!(serde_json::to_string(&list).unwrap(), r#""on_hold""#);
    }
}
