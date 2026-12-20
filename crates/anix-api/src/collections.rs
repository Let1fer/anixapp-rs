//! Коллекции: подборки релизов, которые ведут пользователи.
//!
//! Пагинация здесь честная, в отличие от `/filter`: `/collection/all` отдаёт и
//! `total_page_count` (5987 страниц на замере 2026-09-06), и `total_count`.
//! Поэтому счётчики выдачи в интерфейсе показывать можно — но только у
//! коллекций (`docs/UX.md`).
//!
//! Убрать релиз из коллекции до версии 11 API не умел: было только
//! «переслать весь список». В 11 появился `collectionMy/release/remove`
//! (dex, `CollectionMyApi.releaseRemove`) — им пользуется шторка «В
//! коллекцию» на релизе, и «Отменить» в её тосте — это он же.

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::models::{Page, Profile, Release};

/// Порядок выдачи коллекций.
///
/// Набор сверен с оригиналом 2026-09-12 и оказался другим, чем мы думали:
/// у Anixart популярность **с горизонтом времени**, а сортировок «по
/// обновлению», «по обсуждаемости» и «по алфавиту» нет вовсе. Коды — индекс
/// в меню `collections_sort` плюс единица (`ExtraCollectionModel` берёт
/// `getItem(sort - 1)`), а `sort=4` подтверждён живым замером: он отдаёт
/// 235 коллекций против 149 790 у `sort=1`, то есть это другая выборка, а
/// не другой порядок.
///
/// Прежние имена вариантов остались псевдонимами разбора: фронт шлёт их
/// строками, и без псевдонимов команда сломалась бы на «unknown variant».
/// Каждый ведёт к тому же коду, что и раньше, — то есть к тому, что
/// на самом деле происходило.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectionSort {
    /// Лидеры рейтинга — то, что оригинал показывает по умолчанию.
    #[default]
    #[serde(alias = "last_update")]
    Leaders,
    #[serde(alias = "popular")]
    PopularYear,
    #[serde(alias = "newest")]
    PopularSeason,
    #[serde(alias = "oldest")]
    PopularWeek,
    /// Недавно добавленные.
    #[serde(alias = "discussed")]
    Recent,
    /// Случайные: сервер тасует выдачу сам.
    #[serde(alias = "alphabet")]
    Random,
}

impl CollectionSort {
    fn code(self) -> i32 {
        match self {
            Self::Leaders => 1,
            Self::PopularYear => 2,
            Self::PopularSeason => 3,
            Self::PopularWeek => 4,
            Self::Recent => 5,
            Self::Random => 6,
        }
    }
}

/// Область выдачи `collection/all`: 1 — все коллекции, 2 — подборка недели.
///
/// Параметра `where` у нас раньше не было, и сервер как-то обходился без
/// него; оригинал шлёт его всегда (`CollectionListPresenter` — единицу,
/// «Обзор» — двойку).
const WHERE_ALL: i32 = 1;
const WHERE_WEEK: i32 = 2;

/// Сколько коллекций отдаёт подборка недели. Страница там одна.
const WEEK_PAGE: i64 = -1;

/// Порядок коллекций, в которые входит релиз. Вариантов ровно два —
/// столько же в меню оригинала (`release_collections_sort`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseCollectionSort {
    /// Сначала популярные.
    #[default]
    Popular,
    /// Недавно добавленные.
    Recent,
}

impl ReleaseCollectionSort {
    fn code(self) -> i32 {
        match self {
            Self::Popular => 1,
            Self::Recent => 2,
        }
    }
}

/// Коллекция. Полей столько, сколько показывает карточка и страница.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Готовый URL обложки.
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub creator: Option<Profile>,
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub comment_count: i64,
    #[serde(default)]
    pub favorites_count: i64,
    #[serde(default)]
    pub creation_date: i64,
    #[serde(default)]
    pub last_update_date: i64,
    /// Сколько релизов в коллекции. В выдаче списка приходит пустым — API
    /// кладёт туда сами релизы только на странице коллекции.
    #[serde(default)]
    pub release_count: Option<i64>,
    /// Лежит ли в коллекции релиз, о котором спросили (`release_id` в
    /// запросе своих коллекций, версия 11). Без вопроса — пусто.
    #[serde(default)]
    pub has_release: Option<bool>,
    /// Сколько релизов коллекции человек уже посмотрел. Поле появилось в
    /// оригинале 11 (`collection_watched_caption` — «Просмотрено N из M»);
    /// без входа и у старых ответов его нет.
    #[serde(default)]
    pub watched_count: Option<i64>,
    /// Чем релизы коллекции заняты у вошедшего. Собирает ядро из ответа
    /// страницы коллекции ([`Client::collection`]); в выдаче списков и без
    /// входа — `None`.
    #[serde(default)]
    pub mine: Option<CollectionMine>,
}

/// Релизы коллекции в списках вошедшего: «Просмотрено N» и доли по спискам.
///
/// Считает ядро, а не фронт: сервер отдаёт пять счётчиков рядом с
/// коллекцией (`CollectionResponse` оригинала), а фронт раньше собирал то
/// же самое по загруженным страницам — то есть врал, пока не долистаешь.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollectionMine {
    /// Сколько релизов просмотрено: `watched_count` коллекции, а где его
    /// нет — счётчик списка «Просмотрено».
    pub watched: i64,
    /// Сколько релизов коллекции лежит в списках всего.
    pub in_lists: i64,
    /// Пять списков в порядке приложения; доли — от `in_lists`.
    pub lists: Vec<ListShare>,
}

/// Один список в сводке коллекции.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListShare {
    pub list: crate::bookmarks::BookmarkList,
    pub count: i64,
    /// Доля в процентах от всех релизов коллекции, лежащих в списках.
    pub percent: f64,
}

impl CollectionMine {
    /// Сводка по счётчикам ответа. `None` — в списках нет ни одного релиза
    /// и просмотренных тоже: так отвечает сервер и без входа, и вошедшему,
    /// который коллекции не касался, — показывать в обоих случаях нечего.
    fn gather(counts: [i64; 5], watched: Option<i64>) -> Option<Self> {
        let counts = counts.map(|count| count.max(0));
        let in_lists: i64 = counts.iter().sum();
        // Индекс 2 — «Просмотрено» в порядке `BookmarkList::all()`.
        let watched = watched.unwrap_or(counts[2]).max(0);
        if in_lists == 0 && watched == 0 {
            return None;
        }
        let lists = crate::bookmarks::BookmarkList::all()
            .into_iter()
            .zip(counts)
            .map(|(list, count)| ListShare {
                list,
                count,
                percent: if in_lists > 0 {
                    count as f64 * 100.0 / in_lists as f64
                } else {
                    0.0
                },
            })
            .collect();
        Some(Self {
            watched,
            in_lists,
            lists,
        })
    }
}

/// Ответ с одной коллекцией.
///
/// Приватная и удалённая коллекции — это коды 3 и 4, а не HTTP-ошибка:
/// у них свои экраны, и различать их обязано ядро.
///
/// Пять счётчиков рядом с коллекцией — сколько её релизов лежит в каждом
/// списке у вошедшего; без входа все нули (кассета, `collection/56`).
#[derive(Debug, Deserialize)]
struct CollectionResponse {
    #[serde(default)]
    collection: Option<Collection>,
    #[serde(default)]
    watching_count: i64,
    #[serde(default)]
    plan_count: i64,
    #[serde(default)]
    completed_count: i64,
    #[serde(default)]
    hold_on_count: i64,
    #[serde(default)]
    dropped_count: i64,
}

impl CollectionResponse {
    /// Коллекция со сводкой по спискам вошедшего.
    fn into_collection(self) -> Option<Collection> {
        let counts = [
            self.watching_count,
            self.plan_count,
            self.completed_count,
            self.hold_on_count,
            self.dropped_count,
        ];
        let mut collection = self.collection?;
        collection.mine = CollectionMine::gather(counts, collection.watched_count);
        Some(collection)
    }
}

/// Чем закончился запрос одной коллекции.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "collection")]
pub enum CollectionView {
    Found(Box<Collection>),
    /// Владелец закрыл её от посторонних.
    Private,
    Deleted,
    Missing,
}

/// Коды ответа, которые для коллекций значат не «ошибка», а состояние.
const CODE_PRIVATE: i32 = 3;
const CODE_DELETED: i32 = 4;

/// Запрос «добавить релиз в коллекцию».
///
/// Вынесен из метода намеренно: вызов меняет чужие данные, живым тестом его
/// не проверить, а ошибиться в имени параметра легко — он `release_id`
/// в query, а не сегмент пути, как у всех соседей (dex, `CollectionMyApi`).
fn add_release_request(collection_id: i64, release_id: i64) -> Request {
    Request::get(format!("collectionMy/release/add/{collection_id}"))
        .query("release_id", release_id)
}

/// Запрос «убрать релиз из коллекции» — зеркало добавления (dex 11,
/// `CollectionMyApi.releaseRemove`): релиз так же в query.
fn remove_release_request(collection_id: i64, release_id: i64) -> Request {
    Request::get(format!("collectionMy/release/remove/{collection_id}"))
        .query("release_id", release_id)
}

/// Порядок своих коллекций в шторке выбора: оригинал 11 шлёт `sort=7`
/// (`CollectionPickerPresenter`), в меню сортировок такого пункта нет.
const PICKER_SORT: i32 = 7;

/// Свои коллекции с отметкой, лежит ли в каждой релиз: тот же
/// `collection/all/profile`, но с `release_id` — тогда сервер заполняет
/// `has_release` и `release_count` (dex 11, `CollectionApi.profileCollections`).
fn own_for_release_request(profile_id: i64, release_id: i64, page: i64) -> Request {
    Request::get(format!("collection/all/profile/{profile_id}/{page}"))
        .query("sort", PICKER_SORT)
        .query("release_id", release_id)
}

/// Поиск среди своих коллекций для той же шторки (dex 11,
/// `SearchApi.profileCollectionSearch`). Тело — `SearchRequest(query, 0)`.
fn search_own_for_release_request(
    profile_id: i64,
    release_id: i64,
    query: &str,
    page: i64,
) -> Request {
    Request::post(
        format!("search/profileCollections/{profile_id}/{page}"),
        Body::Json(search_own_body(query)),
    )
    .query("release_id", release_id)
}

fn search_own_body(query: &str) -> serde_json::Value {
    serde_json::json!({ "query": query, "searchBy": 0 })
}

/// Путь создания коллекции.
const CREATE_PATH: &str = "collectionMy/create";

/// Тело «создать коллекцию» (dex, `CollectionCreateEditRequest`).
fn create_body(
    title: &str,
    description: &str,
    releases: &[i64],
    is_private: bool,
) -> serde_json::Value {
    serde_json::json!({
        "title": title,
        "description": description,
        "releases": releases,
        "is_private": is_private,
    })
}

/// Сколько релизов вмещает коллекция: оригинал не даёт добавить сто первый
/// (`CollectionPickerPresenter`: `releaseCount >= 100`) и пишет «Заполнена:
/// 100 из 100».
pub const COLLECTION_CAPACITY: i64 = 100;

/// Границы названия коллекции (`collection_title_helper`: «От 10 до 60
/// символов»).
pub const COLLECTION_TITLE_MIN: usize = 10;
pub const COLLECTION_TITLE_MAX: usize = 60;

/// Годится ли название: считаем знаки, а не байты, и без пробелов по краям.
pub fn collection_title_fits(title: &str) -> bool {
    (COLLECTION_TITLE_MIN..=COLLECTION_TITLE_MAX).contains(&title.trim().chars().count())
}

/// Чем закончилось «положить в коллекцию» или «убрать из неё».
///
/// Коды ответа здесь — состояния, а не сбои (`ReleaseAddCollectionResponse`
/// и `ReleaseRemoveCollectionResponse` оригинала): «уже лежит» после
/// повторного нажатия — не ошибка, а «заполнена» — причина, которую надо
/// назвать человеку словами.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectionChange {
    Changed,
    /// Уже лежит (при добавлении) или уже не лежит (при удалении).
    Unchanged,
    /// В коллекции предел релизов.
    Full,
    /// Последний релиз убрать нельзя: пустых коллекций не бывает.
    LastRelease,
    /// Коллекции больше нет: удалена или не найдена.
    Gone,
}

/// Код ответа → исход. `None` — настоящий отказ (чужая коллекция,
/// негодный релиз, неизвестный код): его отдаём ошибкой.
fn change_outcome(code: i32, adding: bool) -> Option<CollectionChange> {
    match code {
        crate::client::CODE_OK => Some(CollectionChange::Changed),
        // RELEASE_ALREADY_IN_COLLECTION / RELEASE_NOT_IN_COLLECTION
        5 => Some(CollectionChange::Unchanged),
        // RELEASE_LIMIT_REACHED / LAST_RELEASE
        7 if adding => Some(CollectionChange::Full),
        7 => Some(CollectionChange::LastRelease),
        // COLLECTION_NOT_FOUND, COLLECTION_DELETED
        2 | 6 => Some(CollectionChange::Gone),
        _ => None,
    }
}

/// Исход правки коллекции и она сама после правки, если сервер её вернул:
/// по ней шторка обновляет число релизов в строке.
#[derive(Debug, Clone, Serialize)]
pub struct CollectionUpdate {
    pub outcome: CollectionChange,
    pub collection: Option<Collection>,
}

/// Чем закончилось создание коллекции (`CollectionCreateEditResponse`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "collection")]
pub enum CollectionCreated {
    Created(Box<Collection>),
    /// Название не от 10 до 60 знаков.
    InvalidTitle,
    InvalidDescription,
    InvalidReleases,
    /// Предел новых коллекций за неделю (зависит от репутации).
    LimitReached,
}

impl Client {
    /// Все коллекции.
    pub async fn collections(
        &self,
        page: i64,
        sort: CollectionSort,
    ) -> Result<Page<Collection>, ApiError> {
        self.call_page(
            Request::get(format!("collection/all/{page}"))
                .query("where", WHERE_ALL)
                .query("sort", sort.code()),
            page,
        )
        .await
    }

    /// «Коллекции недели» для «Обзора» — пять штук, страницы у них нет.
    ///
    /// Это тот же `collection/all`, но с `where=2` и номером страницы −1;
    /// сортировка зашита в «популярные за неделю», как в оригинале
    /// (`DiscoverPresenter`). `previous_page` — то, что уже показывали:
    /// сервер учитывает его, чтобы не повторяться.
    pub async fn collections_week(&self, previous_page: i64) -> Result<Vec<Collection>, ApiError> {
        let page: Page<Collection> = self
            .call_page(
                Request::get(format!("collection/all/{WEEK_PAGE}"))
                    .query("previous_page", previous_page)
                    .query("where", WHERE_WEEK)
                    .query("sort", CollectionSort::PopularWeek.code()),
                0,
            )
            .await?;
        Ok(page.content)
    }

    /// Поиск коллекций по названию. Страницы считаются с нуля.
    ///
    /// Путь во множественном числе — `search/collections/{page}`, а не
    /// `search/collection`: последний отвечает 404 (замер 2026-09-13). Тело —
    /// тот же `SearchRequest`, что у поиска релизов, но `searchBy` здесь
    /// ничего не меняет: выдача одинакова и с ним, и без него, поэтому не
    /// шлём его вовсе.
    ///
    /// Токен не нужен: выдача одна и та же и без входа.
    pub async fn search_collections(
        &self,
        query: &str,
        page: i64,
    ) -> Result<Page<Collection>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/collections/{page}"),
                Body::Json(serde_json::json!({ "query": query })),
            ),
            page,
        )
        .await
    }

    /// Избранные коллекции. Требует входа.
    pub async fn favorite_collections(&self, page: i64) -> Result<Page<Collection>, ApiError> {
        self.call_page(Request::get(format!("collectionFavorite/all/{page}")), page)
            .await
    }

    /// Коллекции профиля. Свои — это профиль текущего аккаунта.
    pub async fn profile_collections(
        &self,
        profile_id: i64,
        page: i64,
    ) -> Result<Page<Collection>, ApiError> {
        self.call_page(
            Request::get(format!("collection/all/profile/{profile_id}/{page}")),
            page,
        )
        .await
    }

    /// Коллекции, в которые входит релиз.
    ///
    /// Порядок здесь не косметика: «популярные» отдают все 9805 коллекций с
    /// «Наруто», а «недавние» — 618 (замер 2026-09-12). Это разные выдачи,
    /// а не разный порядок одной.
    pub async fn release_collections(
        &self,
        release_id: i64,
        page: i64,
        sort: ReleaseCollectionSort,
    ) -> Result<Page<Collection>, ApiError> {
        self.call_page(
            Request::get(format!("collection/all/release/{release_id}/{page}"))
                .query("sort", sort.code()),
            page,
        )
        .await
    }

    /// Добавляет релиз в свою коллекцию.
    ///
    /// Обратной операции у API нет — убрать релиз можно только переслав весь
    /// список заново, поэтому кнопки «убрать» у нас нет (см. заголовок модуля).
    pub async fn add_release_to_collection(
        &self,
        collection_id: i64,
        release_id: i64,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(add_release_request(collection_id, release_id))
            .await?;
        Ok(())
    }

    /// Кладёт релиз в свою коллекцию или убирает из неё (`present`).
    ///
    /// В отличие от `add_release_to_collection`, различает исходы: «уже
    /// лежит», «заполнена», «последний релиз» — это ответы шторке выбора,
    /// а не ошибки.
    pub async fn set_release_in_collection(
        &self,
        collection_id: i64,
        release_id: i64,
        present: bool,
    ) -> Result<CollectionUpdate, ApiError> {
        let request = if present {
            add_release_request(collection_id, release_id)
        } else {
            remove_release_request(collection_id, release_id)
        };
        let (code, response): (i32, CollectionResponse) = self.call_raw(request).await?;
        match change_outcome(code, present) {
            Some(outcome) => Ok(CollectionUpdate {
                outcome,
                collection: response.collection,
            }),
            None => Err(ApiError::Api {
                path: format!(
                    "collectionMy/release/{}/{collection_id}",
                    if present { "add" } else { "remove" }
                ),
                code,
            }),
        }
    }

    /// Свои коллекции для шторки «В коллекцию»: у каждой — `has_release`.
    /// С непустым `query` — поиск среди своих. Требует входа.
    pub async fn own_collections_for_release(
        &self,
        profile_id: i64,
        release_id: i64,
        query: &str,
        page: i64,
    ) -> Result<Page<Collection>, ApiError> {
        let query = query.trim();
        let request = if query.is_empty() {
            own_for_release_request(profile_id, release_id, page)
        } else {
            search_own_for_release_request(profile_id, release_id, query, page)
        };
        self.call_page(request, page).await
    }

    /// Создаёт свою коллекцию с данными релизами. Требует входа.
    ///
    /// Название проверяем до сети: правило известно (`collection_title_fits`),
    /// а сервер на него ответил бы тем же кодом.
    pub async fn create_collection(
        &self,
        title: &str,
        description: &str,
        releases: &[i64],
        is_private: bool,
    ) -> Result<CollectionCreated, ApiError> {
        let title = title.trim();
        if !collection_title_fits(title) {
            return Ok(CollectionCreated::InvalidTitle);
        }
        let request = Request::post(
            CREATE_PATH,
            Body::Json(create_body(title, description.trim(), releases, is_private)),
        );
        let (code, response): (i32, CollectionResponse) = self.call_raw(request).await?;
        match (code, response.collection) {
            (crate::client::CODE_OK, Some(collection)) => {
                Ok(CollectionCreated::Created(Box::new(collection)))
            }
            (2, _) => Ok(CollectionCreated::InvalidTitle),
            (3, _) => Ok(CollectionCreated::InvalidDescription),
            // INVALID_RELEASES и RELEASE_LIMIT_REACHED
            (4 | 9, _) => Ok(CollectionCreated::InvalidReleases),
            (5, _) => Ok(CollectionCreated::LimitReached),
            (code, _) => Err(ApiError::Api {
                path: CREATE_PATH.to_string(),
                code,
            }),
        }
    }

    /// Одна коллекция вместе с её состоянием.
    pub async fn collection(&self, id: i64) -> Result<CollectionView, ApiError> {
        let (code, response): (i32, CollectionResponse) = self
            .call_raw(Request::get(format!("collection/{id}")))
            .await?;
        Ok(match (code, response.into_collection()) {
            (crate::client::CODE_OK, Some(collection)) => {
                CollectionView::Found(Box::new(collection))
            }
            (CODE_PRIVATE, _) => CollectionView::Private,
            (CODE_DELETED, _) => CollectionView::Deleted,
            _ => CollectionView::Missing,
        })
    }

    /// Релизы коллекции. Честен только `total_count`.
    pub async fn collection_releases(&self, id: i64, page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!("collection/{id}/releases/{page}")),
            page,
        )
        .await
    }

    pub async fn add_favorite_collection(&self, id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!("collectionFavorite/add/{id}")))
            .await?;
        Ok(())
    }

    pub async fn remove_favorite_collection(&self, id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!("collectionFavorite/delete/{id}")))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_codes_match_the_menu_of_the_original() {
        // Индекс в `collections_sort` плюс единица.
        assert_eq!(CollectionSort::Leaders.code(), 1);
        assert_eq!(CollectionSort::PopularYear.code(), 2);
        assert_eq!(CollectionSort::PopularSeason.code(), 3);
        assert_eq!(CollectionSort::PopularWeek.code(), 4);
        assert_eq!(CollectionSort::Recent.code(), 5);
        assert_eq!(CollectionSort::Random.code(), 6);
    }

    #[test]
    fn old_names_still_parse_and_mean_the_same_code() {
        // Фронт шлёт прежние строки; сломать их разбор значит сломать экран.
        // Каждая ведёт к тому коду, который она давала и раньше.
        for (old, expected) in [
            ("last_update", CollectionSort::Leaders),
            ("popular", CollectionSort::PopularYear),
            ("newest", CollectionSort::PopularSeason),
            ("oldest", CollectionSort::PopularWeek),
            ("discussed", CollectionSort::Recent),
            ("alphabet", CollectionSort::Random),
        ] {
            let parsed: CollectionSort = serde_json::from_str(&format!("\"{old}\"")).unwrap();
            assert_eq!(parsed, expected, "псевдоним {old} уехал не туда");
        }
    }

    #[test]
    fn new_names_round_trip() {
        let sort: CollectionSort = serde_json::from_str(r#""popular_week""#).unwrap();
        assert_eq!(sort, CollectionSort::PopularWeek);
        assert_eq!(serde_json::to_string(&sort).unwrap(), r#""popular_week""#);
    }

    #[test]
    fn release_collection_sort_codes_match_the_menu() {
        assert_eq!(ReleaseCollectionSort::Popular.code(), 1);
        assert_eq!(ReleaseCollectionSort::Recent.code(), 2);
    }

    #[test]
    fn adding_a_release_puts_the_id_in_the_query() {
        // Единственная проверка записи: дёргать её живьём нельзя — она
        // меняет коллекцию аккаунта.
        let client = crate::Client::builder()
            .base_url("https://example.com")
            .token("secret")
            .build()
            .unwrap();
        let url = client.build_url(&add_release_request(42, 609)).unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.com/collectionMy/release/add/42?release_id=609&token=secret"
        );
    }

    fn client() -> crate::Client {
        crate::Client::builder()
            .base_url("https://example.com")
            .token("secret")
            .build()
            .unwrap()
    }

    #[test]
    fn removing_a_release_mirrors_adding() {
        let url = client()
            .build_url(&remove_release_request(42, 609))
            .unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.com/collectionMy/release/remove/42?release_id=609&token=secret"
        );
    }

    #[test]
    fn own_collections_ask_about_the_release() {
        // Без `release_id` сервер не заполняет `has_release`.
        let url = client()
            .build_url(&own_for_release_request(7, 609, 0))
            .unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.com/collection/all/profile/7/0?sort=7&release_id=609&token=secret"
        );
        let search = search_own_for_release_request(7, 609, "зима", 1);
        let url = client().build_url(&search).unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.com/search/profileCollections/7/1?release_id=609&token=secret"
        );
        assert_eq!(
            search_own_body("зима"),
            serde_json::json!({ "query": "зима", "searchBy": 0 })
        );
    }

    #[test]
    fn creating_sends_the_fields_of_the_original() {
        assert_eq!(
            create_body("Посмотреть зимой", "", &[609], true),
            serde_json::json!({
                "title": "Посмотреть зимой",
                "description": "",
                "releases": [609],
                "is_private": true,
            })
        );
    }

    #[test]
    fn change_codes_are_states_not_errors() {
        use CollectionChange::*;
        assert_eq!(change_outcome(0, true), Some(Changed));
        assert_eq!(change_outcome(5, true), Some(Unchanged));
        assert_eq!(change_outcome(5, false), Some(Unchanged));
        // Семёрка значит разное: предел при добавлении, последний релиз
        // при удалении.
        assert_eq!(change_outcome(7, true), Some(Full));
        assert_eq!(change_outcome(7, false), Some(LastRelease));
        assert_eq!(change_outcome(2, true), Some(Gone));
        assert_eq!(change_outcome(6, false), Some(Gone));
        // Чужая коллекция и негодный релиз — настоящий отказ.
        assert_eq!(change_outcome(3, true), None);
        assert_eq!(change_outcome(4, false), None);
    }

    #[test]
    fn title_is_counted_in_characters() {
        assert!(!collection_title_fits("Коротко"));
        assert!(!collection_title_fits("   Девять зн   "));
        assert!(collection_title_fits("Десять зна"));
        assert!(collection_title_fits(&"я".repeat(60)));
        assert!(!collection_title_fits(&"я".repeat(61)));
    }

    #[test]
    fn has_release_parses_when_asked() {
        let raw = r#"{"id": 5, "title": "Моя", "release_count": 100, "has_release": true}"#;
        let collection: Collection = serde_json::from_str(raw).unwrap();
        assert_eq!(collection.has_release, Some(true));
        assert_eq!(collection.release_count, Some(100));
    }

    #[test]
    fn collection_parses_from_the_live_shape() {
        // Урезанный ответ `/collection/all/0`, замер 2026-09-06.
        let raw = r#"{
            "@id": 1, "id": 510, "title": "18+ Запрещено Для Детей!",
            "description": "Здесь все аниме в жанре этти.",
            "image": "https://s.anixmirai.com/collections/x.jpg",
            "creator": {"id": 79114, "login": "shedbu"},
            "releases": [], "is_private": false, "is_deleted": false,
            "creation_date": 1603875363, "last_update_date": 1756066791,
            "comment_count": 355, "favorites_count": 19868, "is_favorite": false
        }"#;
        let collection: Collection = serde_json::from_str(raw).unwrap();
        assert_eq!(collection.id, 510);
        assert_eq!(collection.favorites_count, 19868);
        assert_eq!(
            collection.creator.map(|creator| creator.login).as_deref(),
            Some("shedbu")
        );
        // Числа релизов в выдаче списка нет — и притворяться, что есть, нельзя.
        assert!(collection.release_count.is_none());
        // Сводку по спискам собирает только страница коллекции.
        assert!(collection.mine.is_none());
    }

    #[test]
    fn anonymous_collection_has_no_summary() {
        // Урезанный ответ `/collection/56` без входа (кассета): пять
        // счётчиков есть, и все нули.
        let raw = r#"{"code":0,"collection":{"@id":1,"id":56,"title":"Лучшая романтика",
            "releases":[],"is_private":false,"is_deleted":false,
            "comment_count":248,"favorites_count":19615,"is_favorite":false},
            "watching_count":0,"plan_count":0,"completed_count":0,
            "hold_on_count":0,"dropped_count":0}"#;
        let response: CollectionResponse = serde_json::from_str(raw).unwrap();
        let collection = response.into_collection().unwrap();
        assert_eq!(collection.id, 56);
        assert!(collection.mine.is_none());
    }

    #[test]
    fn summary_counts_shares_of_what_is_in_lists() {
        let raw = r#"{"code":0,"collection":{"id":56,"title":"x"},
            "watching_count":4,"plan_count":9,"completed_count":34,
            "hold_on_count":2,"dropped_count":1}"#;
        let response: CollectionResponse = serde_json::from_str(raw).unwrap();
        let mine = response.into_collection().unwrap().mine.unwrap();
        assert_eq!(mine.in_lists, 50);
        // `watched_count` нет — просмотренное берётся из списка «Просмотрено».
        assert_eq!(mine.watched, 34);
        let lists: Vec<_> = mine.lists.iter().map(|share| share.list).collect();
        assert_eq!(lists, crate::bookmarks::BookmarkList::all());
        assert_eq!(mine.lists[2].count, 34);
        assert!((mine.lists[2].percent - 68.0).abs() < 1e-9);
        let sum: f64 = mine.lists.iter().map(|share| share.percent).sum();
        assert!((sum - 100.0).abs() < 1e-9, "доли дали {sum}");
    }

    #[test]
    fn watched_count_of_the_collection_wins() {
        // Оригинал 11 пишет «Просмотрено N из M» по `watched_count`.
        let mine = CollectionMine::gather([0, 0, 3, 0, 0], Some(5)).unwrap();
        assert_eq!(mine.watched, 5);
        // Просмотренное есть, а в списках пусто — долей нет, деления на ноль тоже.
        let mine = CollectionMine::gather([0; 5], Some(2)).unwrap();
        assert_eq!(mine.in_lists, 0);
        assert!(mine.lists.iter().all(|share| share.percent == 0.0));
        // Отрицательное от сервера — не число.
        assert!(CollectionMine::gather([-1, 0, 0, 0, 0], None).is_none());
    }

    #[test]
    fn summary_reaches_the_bridge_by_list_name() {
        let mine = CollectionMine::gather([1, 0, 0, 1, 0], None).unwrap();
        let json = serde_json::to_value(&mine).unwrap();
        assert_eq!(json["lists"][3]["list"], "on_hold");
        assert_eq!(json["lists"][3]["percent"], 50.0);
    }
}
