//! Мост между фронтом и ядром.
//!
//! Единственный шов: фронт вызывает эти команды через `invoke`, а всё остальное
//! знать про ядро не обязан (ADR-002). Прямые ссылки на CDN наружу не отдаются —
//! только проксированные (ADR-005).

pub mod downloads;
mod error;
pub mod franchise;
pub mod playback;

use anix_api::{
    AnnounceFilter, BookmarkList, BookmarkSort, CatalogTab, Collection, CollectionSort,
    CollectionView, Comment, CommentSort, DeepLink, Dictionaries, Episode, Friend, Interesting,
    Page, Profile, ProfileView, Release, ReleaseCollectionSort, ReleaseFilter, Schedule, SearchBy,
    Source, Voiceover, VoteSort,
};
use anix_config::{
    Account, CatalogSettings, EpisodeMark, ListsSettings, MyTab, Progress, ProgressUpdate,
    Settings, Unfinished,
};
use anix_download::queue::{Entry, Request};
use std::sync::Arc;

use tauri::State;

use crate::state::App;

pub use error::BridgeError;

type Bridge<T> = Result<T, BridgeError>;

/// Объявляет команды-передатчики к `anix-api`.
///
/// Имя команды совпадает с именем метода клиента: это и есть весь их код,
/// писать сто одинаковых обёрток руками бессмысленно.
macro_rules! api_passthrough {
    ($(
        $(#[$doc:meta])*
        $name:ident ( $($arg:ident : $ty:ty),* $(,)? ) -> $ret:ty;
    )*) => {
        $(
            $(#[$doc])*
            #[tauri::command]
            pub async fn $name(app: State<'_, Arc<App>>, $($arg: $ty),*) -> Bridge<$ret> {
                Ok(app.api().await.$name($($arg),*).await?)
            }
        )*
    };
}

api_passthrough! {
    /// Релиз по идентификатору. `null` — релиза нет.
    release(id: i64) -> Option<Release>;

    /// Случайный релиз.
    random_release() -> Option<Release>;

    /// Справочник озвучек: 392 записи, единственный по сети.
    voiceover_types() -> Vec<Voiceover>;

    /// Озвучки релиза.
    voiceovers(release_id: i64) -> Vec<Voiceover>;

    /// Источники видео для озвучки.
    sources(release_id: i64, voiceover_id: i64) -> Vec<Source>;

    /// Серии для пары «озвучка + источник».
    episodes(release_id: i64, voiceover_id: i64, source_id: i64) -> Vec<Episode>;

    /// Релизы одной франшизы. `franchise_id` — это `release.related.id`,
    /// а не идентификатор релиза.
    related(franchise_id: i64, page: i64) -> Page<Release>;

    /// Своя оценка релизу, 1..5. Повторный вызов заменяет прежнюю.
    vote_release(release_id: i64, vote: u8) -> ();

    /// Снимает свою оценку.
    delete_release_vote(release_id: i64) -> ();
}

/// Поиск релизов. Страницы считаются с нуля.
///
/// `by` — поле, с которым сверяется запрос: название, студия, режиссёр
/// или автор. Область выдачи от него не зависит, это всегда релизы.
/// Ссылка `anixart://`, пришедшая до того, как фронт подписался на события.
///
/// Отдаётся один раз: второй вызов вернёт `null`. Фронт зовёт её на старте,
/// а получив ссылку событием — тоже, чтобы слот не пережил перезапуск и та же
/// ссылка не открылась снова при следующем запуске.
#[tauri::command]
pub async fn take_deep_link(app: State<'_, Arc<App>>) -> Bridge<Option<DeepLink>> {
    Ok(app.take_link())
}

/// Выключает и включает сеть API — только для самопроверки «нет
/// соединения» (`ANIX_SMOKE=1` от `scripts/smoke.sh`). В обычном запуске
/// команда отказывает: выключатель сети в руках у любой страницы вебвью —
/// не то, что стоит оставлять.
#[tauri::command]
pub async fn simulate_offline(app: State<'_, Arc<App>>, on: bool) -> Bridge<()> {
    if !crate::smoke_mode() {
        return Err(BridgeError::BadInput(
            "выключатель сети есть только у самопроверки".into(),
        ));
    }
    app.api().await.set_blackout(on);
    Ok(())
}

/// Сколько ответов отдала кассета и сколько взято из сети (ADR-016).
/// Нужна только самопроверке; без кассеты — `None`.
#[tauri::command]
pub async fn cassette_stats(app: State<'_, Arc<App>>) -> Bridge<Option<anix_api::CassetteStats>> {
    Ok(app.api().await.cassette_stats())
}

#[tauri::command]
pub async fn search_releases(
    app: State<'_, Arc<App>>,
    query: String,
    by: SearchBy,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.search_releases(&query, by, page).await?)
}

/// Поиск релизов сразу по всем четырём полям.
///
/// У API нет «искать по всему»: `searchBy` выбирает **одно** поле, и код 0
/// сверяет только название. Замер 2026-09-13: «MAPPA» при нуле не находит
/// ничего, а при единице — 25 релизов; «Хаяо Миядзаки» виден только при
/// двойке. Поэтому одно поле ввода превращается в четыре запроса, а выдачи
/// склеиваются здесь, в ядре: во фронте этой логики быть не должно (ADR-002).
///
/// Порядок — название, студия, режиссёр, автор; повтор по `id` отбрасывается,
/// то есть первым остаётся то, что нашлось по названию. Ошибка поля-названия
/// — ошибка всего поиска, остальные три только дополняют: сорвавшийся запрос
/// по студии не повод показать «не нашлось» там, где название нашлось.
#[tauri::command]
pub async fn search_releases_any(
    app: State<'_, Arc<App>>,
    query: String,
    page: i64,
) -> Bridge<Page<Release>> {
    let api = app.api().await;
    // Последовательно эти четыре запроса заняли бы вчетверо больше времени,
    // а ждёт их человек, который печатает.
    let (title, studio, director, author) = tokio::join!(
        api.search_releases(&query, SearchBy::Title, page),
        api.search_releases(&query, SearchBy::Studio, page),
        api.search_releases(&query, SearchBy::Director, page),
        api.search_releases(&query, SearchBy::Author, page),
    );

    let mut merged = title?;
    let mut seen: std::collections::HashSet<i64> =
        merged.content.iter().map(|release| release.id).collect();
    for extra in [studio, director, author].into_iter().flatten() {
        merged.has_more |= extra.has_more;
        for release in extra.content {
            if seen.insert(release.id) {
                merged.content.push(release);
            }
        }
    }
    // `total_count` у поиска равен размеру страницы, а не числу найденного
    // (`docs/API.md`), — после склейки честнее назвать то, что отдаём.
    merged.total_count = merged.content.len() as i64;
    Ok(merged)
}

/// Поиск коллекций по названию. Страницы считаются с нуля.
#[tauri::command]
pub async fn search_collections(
    app: State<'_, Arc<App>>,
    query: String,
    page: i64,
) -> Bridge<Page<Collection>> {
    Ok(app.api().await.search_collections(&query, page).await?)
}

/// Поиск профилей по логину. Страницы считаются с нуля.
///
/// Путь во множественном числе (`search/profiles/{page}`), тело — тот же
/// `SearchRequest`, что у поиска релизов и коллекций. Токен не нужен.
/// Объект профиля в этой выдаче беднее всех прочих — десять полей, ровно
/// на строку списка (`docs/API.md`).
#[tauri::command]
pub async fn search_profiles(
    app: State<'_, Arc<App>>,
    query: String,
    page: i64,
) -> Bridge<Page<Profile>> {
    Ok(app.api().await.search_profiles(&query, page).await?)
}

/// Каталог по условиям отбора. Страницы считаются с нуля.
#[tauri::command]
pub async fn filter_releases(
    app: State<'_, Arc<App>>,
    filter: ReleaseFilter,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.filter_releases(&filter, page).await?)
}

/// Свой список. Без токена вернёт ошибку с `kind: "not_signed_in"`.
///
/// Сортировка и фильтр анонсов — параметры запроса, а не отбор во фронте:
/// список постраничный, и отбирать уже полученную страницу значит показывать
/// не то, что просили.
#[tauri::command]
pub async fn bookmarks(
    app: State<'_, Arc<App>>,
    list: BookmarkList,
    page: i64,
    sort: Option<BookmarkSort>,
    announce: Option<AnnounceFilter>,
) -> Bridge<Page<Release>> {
    Ok(app
        .api()
        .await
        .bookmarks(
            list,
            page,
            sort.unwrap_or_default(),
            announce.unwrap_or_default(),
        )
        .await?)
}

/// «Избранное» — отдельная сущность, а не шестой список профиля.
#[tauri::command]
pub async fn favorites(
    app: State<'_, Arc<App>>,
    page: i64,
    sort: Option<BookmarkSort>,
) -> Bridge<Page<Release>> {
    Ok(app
        .api()
        .await
        .favorites(page, sort.unwrap_or_default())
        .await?)
}

/// История просмотров.
#[tauri::command]
pub async fn history(app: State<'_, Arc<App>>, page: i64) -> Bridge<Page<Release>> {
    Ok(app.api().await.history(page).await?)
}

#[tauri::command]
pub async fn add_favorite(app: State<'_, Arc<App>>, release_id: i64) -> Bridge<()> {
    app.api().await.add_favorite(release_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn remove_favorite(app: State<'_, Arc<App>>, release_id: i64) -> Bridge<()> {
    app.api().await.remove_favorite(release_id).await?;
    Ok(())
}

/// Поиск внутри своего списка. Серверный: страницы у списка свои.
#[tauri::command]
pub async fn search_in_list(
    app: State<'_, Arc<App>>,
    list: BookmarkList,
    query: String,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.search_in_list(list, &query, page).await?)
}

#[tauri::command]
pub async fn search_favorites(
    app: State<'_, Arc<App>>,
    query: String,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.search_favorites(&query, page).await?)
}

#[tauri::command]
pub async fn search_history(
    app: State<'_, Arc<App>>,
    query: String,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.search_history(&query, page).await?)
}

/// Баннеры витрины «Обзора».
#[tauri::command]
pub async fn interesting(app: State<'_, Arc<App>>) -> Bridge<Vec<Interesting>> {
    Ok(app.api().await.interesting().await?)
}

/// Что обсуждают.
#[tauri::command]
pub async fn discussing(app: State<'_, Arc<App>>) -> Bridge<Vec<Release>> {
    Ok(app.api().await.discussing().await?)
}

/// Что смотрят сейчас.
#[tauri::command]
pub async fn watching_now(app: State<'_, Arc<App>>, page: i64) -> Bridge<Page<Release>> {
    Ok(app.api().await.watching_now(page).await?)
}

/// Комментарии недели — десять записей с разных релизов.
#[tauri::command]
pub async fn comments_week(app: State<'_, Arc<App>>) -> Bridge<Vec<Comment>> {
    Ok(app.api().await.comments_week().await?)
}

/// Блоки «Обзора» одним ответом. `None` — блок не загрузился: фронт
/// называет его в плашке «Не загрузились», а не показывает пустым.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct OverviewHub {
    pub interesting: Option<Vec<Interesting>>,
    pub discussing: Option<Vec<Release>>,
    pub watching: Option<Vec<Release>>,
    pub collections: Option<Vec<Collection>>,
    pub comments: Option<Vec<Comment>>,
    /// Личные рекомендации. `None` — входа нет (или они не загрузились):
    /// блок не показывается вовсе.
    pub recommendations: Option<Vec<Release>>,
}

impl OverviewHub {
    /// Хоть один общий блок приехал. Рекомендации не в счёт: без входа
    /// их нет и при здоровой сети.
    fn any(&self) -> bool {
        self.interesting.is_some()
            || self.discussing.is_some()
            || self.watching.is_some()
            || self.collections.is_some()
            || self.comments.is_some()
    }
}

/// «Обзор» одним запросом — `discover/hub`, как в оригинале 11.
///
/// Отдельные `discover/interesting`, `discover/discussing` и
/// `discover/comments` из оригинала 11 убраны и однажды перестанут
/// отвечать; пока отвечают — остаются запасным путём, если хаб не ответил
/// (блоки у них те же, сверено 2026-12-19). Не ответило ничего — ошибка
/// хаба, а не пустой экран.
#[tauri::command]
pub async fn overview_hub(app: State<'_, Arc<App>>) -> Bridge<OverviewHub> {
    use anix_api::HUB_FIRST_PAGE;

    let api = app.api().await;
    let signed = api.signed_in();
    let failed = match api.discover_hub(HUB_FIRST_PAGE, HUB_FIRST_PAGE).await {
        Ok(hub) => {
            return Ok(OverviewHub {
                interesting: Some(hub.interesting),
                discussing: Some(hub.discussing),
                watching: Some(hub.watching),
                collections: Some(hub.collections),
                comments: Some(hub.comments),
                recommendations: signed.then_some(hub.recommendations),
            });
        }
        Err(error) => error,
    };
    log::warn!("discover/hub не ответил, «Обзор» собирается по частям: {failed}");

    let recommendations = async {
        if signed {
            api.recommendations(0).await.ok().map(|page| page.content)
        } else {
            None
        }
    };
    let (interesting, discussing, watching, collections, comments, recommendations) = futures_util::join!(
        api.interesting(),
        api.discussing(),
        api.watching_now(0),
        api.collections_week(0),
        api.comments_week(),
        recommendations,
    );
    let parts = OverviewHub {
        interesting: interesting.ok(),
        discussing: discussing.ok(),
        watching: watching.ok().map(|page| page.content),
        collections: collections.ok(),
        comments: comments.ok(),
        recommendations,
    };
    if !parts.any() {
        return Err(failed.into());
    }
    Ok(parts)
}

/// Личные рекомендации. Без входа вернёт ошибку с `kind: "not_signed_in"`.
///
/// `previous_page` — то, что уже показали: сервер учитывает его, чтобы не
/// повторяться. Ноль по умолчанию.
#[tauri::command]
pub async fn recommendations(
    app: State<'_, Arc<App>>,
    previous_page: Option<i64>,
) -> Bridge<Page<Release>> {
    Ok(app
        .api()
        .await
        .recommendations(previous_page.unwrap_or(0))
        .await?)
}

/// «Коллекции недели» — пять подборок для «Обзора».
#[tauri::command]
pub async fn collections_week(
    app: State<'_, Arc<App>>,
    previous_page: Option<i64>,
) -> Bridge<Vec<Collection>> {
    Ok(app
        .api()
        .await
        .collections_week(previous_page.unwrap_or(0))
        .await?)
}

/// Расписание выхода серий: семь списков по дням недели.
#[tauri::command]
pub async fn schedule(app: State<'_, Arc<App>>) -> Bridge<Schedule> {
    Ok(app.api().await.schedule().await?)
}

/// Все коллекции.
#[tauri::command]
pub async fn collections(
    app: State<'_, Arc<App>>,
    page: i64,
    sort: Option<CollectionSort>,
) -> Bridge<Page<Collection>> {
    Ok(app
        .api()
        .await
        .collections(page, sort.unwrap_or_default())
        .await?)
}

/// Избранные коллекции. Требует входа.
#[tauri::command]
pub async fn favorite_collections(app: State<'_, Arc<App>>, page: i64) -> Bridge<Page<Collection>> {
    Ok(app.api().await.favorite_collections(page).await?)
}

/// Коллекции профиля. `profile_id` = `null` — свои.
#[tauri::command]
pub async fn profile_collections(
    app: State<'_, Arc<App>>,
    profile_id: Option<i64>,
    page: i64,
) -> Bridge<Page<Collection>> {
    let id = match profile_id {
        Some(id) => id,
        // Без входа своих коллекций нет, и фронт должен знать причину:
        // «пусто» и «не вошёл» — разные состояния экрана. Решает токен, а не
        // запись аккаунта (см. `own_profile_id`).
        None => match own_profile_id(&app).await {
            Some(id) => id,
            None => return Err(BridgeError::NotSignedIn),
        },
    };
    Ok(app.api().await.profile_collections(id, page).await?)
}

/// Одна коллекция вместе с состоянием: приватная и удалённая — не ошибки,
/// а отдельные экраны.
#[tauri::command]
pub async fn collection(app: State<'_, Arc<App>>, id: i64) -> Bridge<CollectionView> {
    Ok(app.api().await.collection(id).await?)
}

#[tauri::command]
pub async fn collection_releases(
    app: State<'_, Arc<App>>,
    id: i64,
    page: i64,
) -> Bridge<Page<Release>> {
    Ok(app.api().await.collection_releases(id, page).await?)
}

/// Коллекции, в которые входит релиз.
///
/// Порядок по умолчанию — «сначала популярные», как в оригинале: у заметного
/// релиза коллекций тысячи, и «недавние» показывают совсем другую выборку.
#[tauri::command]
pub async fn release_collections(
    app: State<'_, Arc<App>>,
    release_id: i64,
    page: i64,
    sort: Option<ReleaseCollectionSort>,
) -> Bridge<Page<Collection>> {
    Ok(app
        .api()
        .await
        .release_collections(release_id, page, sort.unwrap_or_default())
        .await?)
}

/// Добавляет релиз в свою коллекцию. Требует входа.
///
/// Обратной операции нет: убрать релиз из коллекции API не умеет.
#[tauri::command]
pub async fn add_release_to_collection(
    app: State<'_, Arc<App>>,
    collection_id: i64,
    release_id: i64,
) -> Bridge<()> {
    app.api()
        .await
        .add_release_to_collection(collection_id, release_id)
        .await?;
    Ok(())
}

/// Свои коллекции для шторки «В коллекцию» на релизе.
#[derive(serde::Serialize)]
pub struct OwnCollections {
    /// У каждой коллекции заполнены `has_release` и `release_count`.
    pub page: Page<Collection>,
    /// Сколько релизов вмещает коллекция: заполненную шторка приглушает и
    /// подписывает «Заполнена: 100 из 100». Порог знает ядро, не фронт.
    pub capacity: i64,
}

/// Свои коллекции с отметкой, лежит ли в каждой релиз; с `query` — поиск
/// среди своих. Требует входа: без него причина — «нужен вход», а не «пусто».
#[tauri::command]
pub async fn own_collections_for_release(
    app: State<'_, Arc<App>>,
    release_id: i64,
    query: Option<String>,
    page: i64,
) -> Bridge<OwnCollections> {
    let Some(profile) = own_profile_id(&app).await else {
        return Err(BridgeError::NotSignedIn);
    };
    let page = app
        .api()
        .await
        .own_collections_for_release(profile, release_id, query.as_deref().unwrap_or(""), page)
        .await?;
    Ok(OwnCollections {
        page,
        capacity: anix_api::collections::COLLECTION_CAPACITY,
    })
}

/// Кладёт релиз в свою коллекцию (`present`) или убирает из неё. Исходы
/// «уже лежит», «заполнена», «последний релиз» — ответ, а не ошибка.
#[tauri::command]
pub async fn set_release_in_collection(
    app: State<'_, Arc<App>>,
    collection_id: i64,
    release_id: i64,
    present: bool,
) -> Bridge<anix_api::collections::CollectionUpdate> {
    if own_profile_id(&app).await.is_none() {
        return Err(BridgeError::NotSignedIn);
    }
    Ok(app
        .api()
        .await
        .set_release_in_collection(collection_id, release_id, present)
        .await?)
}

/// Новая своя коллекция с этим релизом («Новая коллекция» в шторке).
/// Негодное название и предел коллекций — состояния ответа.
#[tauri::command]
pub async fn create_collection_with_release(
    app: State<'_, Arc<App>>,
    release_id: i64,
    title: String,
    is_private: bool,
) -> Bridge<anix_api::collections::CollectionCreated> {
    if own_profile_id(&app).await.is_none() {
        return Err(BridgeError::NotSignedIn);
    }
    Ok(app
        .api()
        .await
        .create_collection(&title, "", &[release_id], is_private)
        .await?)
}

#[tauri::command]
pub async fn add_favorite_collection(app: State<'_, Arc<App>>, id: i64) -> Bridge<()> {
    app.api().await.add_favorite_collection(id).await?;
    Ok(())
}

#[tauri::command]
pub async fn remove_favorite_collection(app: State<'_, Arc<App>>, id: i64) -> Bridge<()> {
    app.api().await.remove_favorite_collection(id).await?;
    Ok(())
}

/// Комментарии релиза. Только чтение: писать и голосовать ядро не умеет.
///
/// Порядок по умолчанию — «сначала новые»: так открывается экран
/// комментариев в оригинале.
#[tauri::command]
pub async fn release_comments(
    app: State<'_, Arc<App>>,
    release_id: i64,
    page: i64,
    sort: Option<CommentSort>,
) -> Bridge<Page<Comment>> {
    Ok(app
        .api()
        .await
        .release_comments(release_id, page, sort.unwrap_or_default())
        .await?)
}

/// Ответы на комментарий — ветка под «Показать N ответов».
#[tauri::command]
pub async fn comment_replies(
    app: State<'_, Arc<App>>,
    comment_id: i64,
    page: i64,
    sort: Option<CommentSort>,
) -> Bridge<Page<Comment>> {
    Ok(app
        .api()
        .await
        .comment_replies(comment_id, page, sort.unwrap_or_default())
        .await?)
}

/// Комментарии профиля — к релизам или к коллекциям.
#[tauri::command]
pub async fn profile_comments(
    app: State<'_, Arc<App>>,
    profile_id: i64,
    target: anix_api::CommentTarget,
    page: i64,
) -> Bridge<Page<Comment>> {
    Ok(app
        .api()
        .await
        .profile_comments(target, profile_id, page)
        .await?)
}

/// Ответы на комментарий коллекции — свой путь, не релизный.
#[tauri::command]
pub async fn collection_comment_replies(
    app: State<'_, Arc<App>>,
    comment_id: i64,
    page: i64,
    sort: Option<CommentSort>,
) -> Bridge<Page<Comment>> {
    Ok(app
        .api()
        .await
        .collection_comment_replies(comment_id, page, sort.unwrap_or_default())
        .await?)
}

/// Пишет комментарий или ответ. Возвращает записанный — фронт ставит его
/// в ленту с номером и временем от сервера, а не своей копией.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn add_comment(
    app: State<'_, Arc<App>>,
    target: anix_api::CommentTarget,
    target_id: i64,
    message: String,
    spoiler: bool,
    parent_id: Option<i64>,
    reply_to_profile: Option<i64>,
) -> Bridge<Option<Comment>> {
    let comment = anix_api::NewComment {
        message: message.trim().to_owned(),
        spoiler,
        parent_id,
        reply_to_profile,
    };
    Ok(app
        .api()
        .await
        .add_comment(target, target_id, &comment)
        .await?)
}

/// Правит свой комментарий.
#[tauri::command]
pub async fn edit_comment(
    app: State<'_, Arc<App>>,
    target: anix_api::CommentTarget,
    comment_id: i64,
    message: String,
    spoiler: bool,
) -> Bridge<()> {
    Ok(app
        .api()
        .await
        .edit_comment(target, comment_id, message.trim(), spoiler)
        .await?)
}

/// Удаляет свой комментарий.
#[tauri::command]
pub async fn delete_comment(
    app: State<'_, Arc<App>>,
    target: anix_api::CommentTarget,
    comment_id: i64,
) -> Bridge<()> {
    Ok(app.api().await.delete_comment(target, comment_id).await?)
}

/// Голос за комментарий: `up`, `down` или `none` — снять.
#[tauri::command]
pub async fn vote_comment(
    app: State<'_, Arc<App>>,
    target: anix_api::CommentTarget,
    comment_id: i64,
    vote: anix_api::CommentVote,
) -> Bridge<()> {
    Ok(app
        .api()
        .await
        .vote_comment(target, comment_id, vote)
        .await?)
}

/// Комментарии коллекции.
#[tauri::command]
pub async fn collection_comments(
    app: State<'_, Arc<App>>,
    collection_id: i64,
    page: i64,
    sort: Option<CommentSort>,
) -> Bridge<Page<Comment>> {
    Ok(app
        .api()
        .await
        .collection_comments(collection_id, page, sort.unwrap_or_default())
        .await?)
}

/// Чей профиль показывать под «своим». `None` — своего нет.
///
/// Запись аккаунта в общем конфиге входом не считается: токен лежит отдельно
/// (ADR-014) и может быть недоступен — файл удалён, секреты выключены
/// (`ANIX_SECRETS=off`). Без него тот же номер прочитался бы публично, и
/// вкладка «Профиль» показывала бы чужие теперь данные как свои — при том,
/// что все остальные личные разделы в этот момент честно просят вход.
pub async fn own_profile_id(app: &App) -> Option<i64> {
    if !app.signed_in().await {
        return None;
    }
    app.store().await.settings().active_account
}

/// Профиль по идентификатору. `id` = `null` — свой, если есть вход.
///
/// «Свой ли это профиль» решает сервер по токену, а не фронт по совпадению
/// идентификаторов: у нас может быть несколько аккаунтов.
#[tauri::command]
pub async fn profile(app: State<'_, Arc<App>>, id: Option<i64>) -> Bridge<ProfileView> {
    let id = match id {
        Some(id) => id,
        None => match own_profile_id(&app).await {
            Some(id) => id,
            // Без входа своего профиля нет — это состояние экрана, а не ошибка.
            None => {
                return Ok(ProfileView {
                    profile: None,
                    is_mine: true,
                    relation: anix_api::Relation::Me,
                });
            }
        },
    };
    let mut view = app.api().await.profile(id).await?;
    // Кто мы друг другу — по своему номеру: код дружбы сам по себе
    // направления заявки не говорит (`anix_api::relation`).
    if !view.is_mine
        && let (Some(me), Some(profile)) = (own_profile_id(&app).await, view.profile.as_ref())
    {
        view.relation = anix_api::relation(me, profile.id, profile.friend_status);
    }
    Ok(view)
}

/// Свои настройки и приватность.
#[tauri::command]
pub async fn preferences(app: State<'_, Arc<App>>) -> Bridge<anix_api::Preferences> {
    Ok(app.api().await.preferences().await?)
}

/// «Кто видит» раздела профиля.
#[tauri::command]
pub async fn set_privacy(
    app: State<'_, Arc<App>>,
    field: anix_api::PrivacyField,
    permission: anix_api::Permission,
) -> Bridge<()> {
    Ok(app.api().await.set_privacy(field, permission).await?)
}

/// Переключить инкогнито.
#[tauri::command]
pub async fn toggle_incognito(app: State<'_, Arc<App>>) -> Bridge<()> {
    Ok(app.api().await.toggle_incognito().await?)
}

/// Статус под ником.
#[tauri::command]
pub async fn set_status(app: State<'_, Arc<App>>, status: String) -> Bridge<()> {
    Ok(app.api().await.set_status(status.trim()).await?)
}

/// Свои ссылки на соцсети.
#[tauri::command]
pub async fn social_pages(app: State<'_, Arc<App>>) -> Bridge<anix_api::SocialPages> {
    Ok(app.api().await.social_pages().await?)
}

#[tauri::command]
pub async fn set_social_pages(
    app: State<'_, Arc<App>>,
    pages: anix_api::SocialPages,
) -> Bridge<()> {
    Ok(app.api().await.set_social_pages(&pages).await?)
}

/// Можно ли сменить ник и когда.
#[tauri::command]
pub async fn login_info(app: State<'_, Arc<App>>) -> Bridge<anix_api::LoginInfo> {
    Ok(app.api().await.login_info().await?)
}

/// Смена ника; запись аккаунта обновляется — шапка и меню показывают новый.
#[tauri::command]
pub async fn change_login(app: State<'_, Arc<App>>, login: String) -> Bridge<()> {
    let login = login.trim().to_owned();
    app.api().await.change_login(&login).await?;
    refresh_account(&app).await;
    Ok(())
}

/// Перечитывает свой профиль в запись аккаунта: ник и аватар в шапке и
/// меню берутся оттуда, а запись иначе обновлялась бы только при входе.
/// Неудача не ошибка правки — она уже прошла.
async fn refresh_account(app: &App) {
    let Some(id) = own_profile_id(app).await else {
        return;
    };
    let Ok(view) = app.api().await.profile(id).await else {
        return;
    };
    let Some(profile) = view.profile else {
        return;
    };
    let mut store = app.store().await;
    let Ok(Some(token)) = store.token(id) else {
        return;
    };
    let account = Account {
        id,
        login: profile.login,
        avatar: profile.avatar,
    };
    if let Err(error) = store.remember_account(account, &token) {
        log::warn!("запись аккаунта не обновилась: {error}");
    }
}

/// Смена пароля. Старый токен после неё не годится: новый ядро само
/// подставляет в клиент и кладёт в секреты — вход не слетает.
#[tauri::command]
pub async fn change_password(app: State<'_, Arc<App>>, current: String, new: String) -> Bridge<()> {
    let token = app.api().await.change_password(&current, &new).await?;
    if let Some(token) = token {
        app.replace_token(token).await?;
    }
    Ok(())
}

/// Новый аватар. Картинка приходит base64 (`FileReader.readAsDataURL`
/// без префикса) — так её проще передать через `invoke`.
#[tauri::command]
pub async fn set_avatar(
    app: State<'_, Arc<App>>,
    file_name: String,
    mime: String,
    data: String,
) -> Bridge<()> {
    use base64::Engine as _;
    if !mime.starts_with("image/") {
        return Err(BridgeError::BadInput("это не картинка".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|_| BridgeError::BadInput("картинка не прочиталась".into()))?;
    // Как у оригинала: большие картинки сервер всё равно режет, а слать
    // десятки мегабайт по мобильной сети незачем.
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(BridgeError::BadInput("картинка больше 8 МБ".into()));
    }
    app.api().await.set_avatar(&file_name, &mime, bytes).await?;
    refresh_account(&app).await;
    Ok(())
}

/// Убрать аватар.
#[tauri::command]
pub async fn delete_avatar(app: State<'_, Arc<App>>) -> Bridge<()> {
    app.api().await.delete_avatar().await?;
    refresh_account(&app).await;
    Ok(())
}

/// Заявка в друзья или принятие встречной.
#[tauri::command]
pub async fn friend_request_send(
    app: State<'_, Arc<App>>,
    profile_id: i64,
) -> Bridge<anix_api::FriendOutcome> {
    Ok(app.api().await.friend_request_send(profile_id).await?)
}

/// Отозвать свою заявку или удалить из друзей.
#[tauri::command]
pub async fn friend_request_remove(
    app: State<'_, Arc<App>>,
    profile_id: i64,
) -> Bridge<anix_api::FriendOutcome> {
    Ok(app.api().await.friend_request_remove(profile_id).await?)
}

/// Отклонить входящую заявку.
#[tauri::command]
pub async fn friend_request_hide(app: State<'_, Arc<App>>, profile_id: i64) -> Bridge<()> {
    Ok(app.api().await.friend_request_hide(profile_id).await?)
}

/// Входящие или исходящие заявки.
#[tauri::command]
pub async fn friend_requests(
    app: State<'_, Arc<App>>,
    which: anix_api::FriendRequests,
    page: i64,
) -> Bridge<Page<Profile>> {
    Ok(app.api().await.friend_requests(which, page).await?)
}

/// Чёрный список.
#[tauri::command]
pub async fn blocklist(app: State<'_, Arc<App>>, page: i64) -> Bridge<Page<Profile>> {
    Ok(app.api().await.blocklist(page).await?)
}

/// Заблокировать или разблокировать профиль.
#[tauri::command]
pub async fn set_blocked(app: State<'_, Arc<App>>, profile_id: i64, blocked: bool) -> Bridge<()> {
    Ok(app.api().await.set_blocked(profile_id, blocked).await?)
}

/// Друзья профиля. Работает и без входа, если профиль открыт.
#[tauri::command]
pub async fn profile_friends(
    app: State<'_, Arc<App>>,
    profile_id: i64,
    page: i64,
) -> Bridge<Page<Friend>> {
    Ok(app.api().await.profile_friends(profile_id, page).await?)
}

/// Оценённые релизы профиля. Оценка приезжает в `my_vote`, дата — в `voted_at`.
///
/// Порядок по умолчанию — «сначала последние», как в оригинале. Отбор по
/// числу звёзд живёт в том же параметре: у API это не фильтр, а сортировка.
#[tauri::command]
pub async fn profile_release_votes(
    app: State<'_, Arc<App>>,
    profile_id: i64,
    page: i64,
    sort: Option<VoteSort>,
) -> Bridge<Page<Release>> {
    Ok(app
        .api()
        .await
        .profile_release_votes(profile_id, page, sort.unwrap_or_default())
        .await?)
}

/// Список чужого профиля. Работает и без входа, если профиль открыт.
#[tauri::command]
pub async fn profile_bookmarks(
    app: State<'_, Arc<App>>,
    profile_id: i64,
    list: BookmarkList,
    page: i64,
    sort: Option<BookmarkSort>,
) -> Bridge<Page<Release>> {
    Ok(app
        .api()
        .await
        .profile_bookmarks(profile_id, list, page, sort.unwrap_or_default())
        .await?)
}

/// Случайный релиз из списка. `profile_id` = `null` — свой список.
///
/// Без входа и без явного профиля спрашивать нечего: это состояние экрана,
/// а не ошибка, — как и у своих коллекций.
#[tauri::command]
pub async fn random_from_list(
    app: State<'_, Arc<App>>,
    list: BookmarkList,
    profile_id: Option<i64>,
) -> Bridge<Option<Release>> {
    let id = match profile_id {
        Some(id) => id,
        None => match own_profile_id(&app).await {
            Some(id) => id,
            None => return Ok(None),
        },
    };
    Ok(app.api().await.random_from_list(id, list).await?)
}

/// Случайный релиз из своего избранного. Требует входа.
#[tauri::command]
pub async fn random_favorite(app: State<'_, Arc<App>>) -> Bridge<Option<Release>> {
    Ok(app.api().await.random_favorite().await?)
}

/// Случайный релиз из коллекции.
#[tauri::command]
pub async fn random_from_collection(
    app: State<'_, Arc<App>>,
    collection_id: i64,
) -> Bridge<Option<Release>> {
    Ok(app
        .api()
        .await
        .random_from_collection(collection_id)
        .await?)
}

/// Добавляет релиз в список. Требует входа.
#[tauri::command]
pub async fn add_to_list(
    app: State<'_, Arc<App>>,
    list: BookmarkList,
    release_id: i64,
) -> Bridge<()> {
    Ok(app.api().await.add_to_list(list, release_id).await?)
}

/// Убирает релиз из списка. Требует входа.
#[tauri::command]
pub async fn remove_from_list(
    app: State<'_, Arc<App>>,
    list: BookmarkList,
    release_id: i64,
) -> Bridge<()> {
    Ok(app.api().await.remove_from_list(list, release_id).await?)
}

/// Вход по логину и паролю. Токен уходит в системное хранилище, наружу не отдаётся.
#[tauri::command]
pub async fn sign_in(
    app: State<'_, Arc<App>>,
    qr: State<'_, crate::qr_sign_in::QrSignIn>,
    login: String,
    password: String,
) -> Bridge<Option<Profile>> {
    let session = app.api().await.sign_in(&login, &password).await?;
    // Вход состоялся иначе: живой код с секретом больше не нужен — не
    // держим его в памяти до конца срока.
    qr.reset();
    remember_session(&app, session, &login).await
}

/// Запоминает вход: аккаунт в настройки, токен в секреты и в клиент.
/// Им же пользуется вход по QR (`qr_sign_in.rs`).
pub(crate) async fn remember_session(
    app: &App,
    session: anix_api::Session,
    login: &str,
) -> Bridge<Option<Profile>> {
    let account = match &session.profile {
        Some(profile) => Account {
            id: profile.id,
            login: profile.login.clone(),
            avatar: profile.avatar.clone(),
        },
        // Сервер не всегда возвращает профиль вместе с токеном; запоминать
        // сессию всё равно надо, иначе вход не переживёт перезапуск.
        None => Account {
            id: 0,
            login: login.to_owned(),
            avatar: None,
        },
    };
    app.sign_in(account, session.token).await?;
    Ok(session.profile)
}

/// Куда ушёл код и до какого времени он действует.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CodeSent {
    /// Почта или никнейм — что показать в «Мы отправили код на …».
    pub to: String,
    /// Миллисекунды эпохи; ноль — сервер не сказал.
    pub expires_at: i64,
}

fn pending(flow: crate::state::AuthFlow, app: &App) -> Bridge<crate::state::PendingAuth> {
    app.pending_auth()
        .filter(|pending| pending.flow == flow)
        .ok_or_else(|| BridgeError::BadInput("начните заново: код уже не ждём".into()))
}

/// Регистрация, шаг первый: код уходит на почту.
#[tauri::command]
pub async fn sign_up(
    app: State<'_, Arc<App>>,
    login: String,
    email: String,
    password: String,
) -> Bridge<CodeSent> {
    let (login, email) = (login.trim().to_owned(), email.trim().to_owned());
    let sent = app.api().await.sign_up(&login, &email, &password).await?;
    app.set_pending_auth(Some(crate::state::PendingAuth {
        flow: crate::state::AuthFlow::SignUp,
        login,
        email: email.clone(),
        password,
        hash: sent.hash,
    }));
    Ok(CodeSent {
        to: email,
        expires_at: sent.expires_at,
    })
}

/// Регистрация, шаг второй: код из письма — и вход.
#[tauri::command]
pub async fn sign_up_verify(app: State<'_, Arc<App>>, code: String) -> Bridge<Option<Profile>> {
    let started = pending(crate::state::AuthFlow::SignUp, &app)?;
    let session = app
        .api()
        .await
        .sign_up_verify(
            &started.login,
            &started.email,
            &started.password,
            &started.hash,
            code.trim(),
        )
        .await?;
    app.set_pending_auth(None);
    remember_session(&app, session, &started.login).await
}

/// Отправить код регистрации ещё раз.
#[tauri::command]
pub async fn sign_up_resend(app: State<'_, Arc<App>>) -> Bridge<CodeSent> {
    let started = pending(crate::state::AuthFlow::SignUp, &app)?;
    let sent = app
        .api()
        .await
        .sign_up_resend(
            &started.login,
            &started.email,
            &started.password,
            &started.hash,
        )
        .await?;
    app.set_pending_auth(Some(crate::state::PendingAuth {
        hash: sent.hash,
        ..started.clone()
    }));
    Ok(CodeSent {
        to: started.email,
        expires_at: sent.expires_at,
    })
}

/// Восстановление, шаг первый: никнейм или почта — код уходит на почту
/// профиля.
#[tauri::command]
pub async fn restore_password(app: State<'_, Arc<App>>, data: String) -> Bridge<CodeSent> {
    let data = data.trim().to_owned();
    let sent = app.api().await.restore_password(&data).await?;
    app.set_pending_auth(Some(crate::state::PendingAuth {
        flow: crate::state::AuthFlow::Restore,
        login: data.clone(),
        email: String::new(),
        password: String::new(),
        hash: sent.hash,
    }));
    Ok(CodeSent {
        to: data,
        expires_at: sent.expires_at,
    })
}

/// Восстановление, шаг второй: код и новый пароль — и вход.
#[tauri::command]
pub async fn restore_verify(
    app: State<'_, Arc<App>>,
    code: String,
    password: String,
) -> Bridge<Option<Profile>> {
    let started = pending(crate::state::AuthFlow::Restore, &app)?;
    let session = app
        .api()
        .await
        .restore_verify(&started.login, &password, &started.hash, code.trim())
        .await?;
    app.set_pending_auth(None);
    remember_session(&app, session, &started.login).await
}

/// Отправить код восстановления ещё раз.
#[tauri::command]
pub async fn restore_resend(app: State<'_, Arc<App>>) -> Bridge<CodeSent> {
    let started = pending(crate::state::AuthFlow::Restore, &app)?;
    let sent = app
        .api()
        .await
        .restore_resend(&started.login, &started.password, &started.hash)
        .await?;
    app.set_pending_auth(Some(crate::state::PendingAuth {
        hash: sent.hash,
        ..started.clone()
    }));
    Ok(CodeSent {
        to: started.login,
        expires_at: sent.expires_at,
    })
}

/// Кто сейчас вошёл. `null` — никто.
#[tauri::command]
pub async fn current_account(app: State<'_, Arc<App>>) -> Bridge<Option<Account>> {
    // Аккаунт в настройках ещё не значит «вошли»: токен лежит отдельно и
    // может быть недоступен (связка ключей отключена, запись удалена).
    // Показывать в шапке логин, под которым ничего не работает, — обман.
    if !app.api().await.signed_in() {
        return Ok(None);
    }
    Ok(app.store().await.settings().active().cloned())
}

/// Выход из активного аккаунта.
#[tauri::command]
pub async fn sign_out(app: State<'_, Arc<App>>) -> Bridge<()> {
    let active = app.store().await.settings().active_account;
    let Some(id) = active else {
        return Ok(());
    };
    app.sign_out(id).await?;
    Ok(())
}

/// Текущие настройки.
#[tauri::command]
pub async fn settings(app: State<'_, Arc<App>>) -> Bridge<Settings> {
    Ok(app.store().await.settings().clone())
}

/// Вкладки каталога вместе с условиями отбора.
///
/// Список отдаёт ядро, а не фронт: иначе «страна — русская строка» и
/// «у OVA `category_id` равен трём» разъедутся по компонентам интерфейса
/// (ADR-002). Первой идёт «Моя вкладка», если она сохранена.
#[tauri::command]
pub async fn catalog_tabs(app: State<'_, Arc<App>>) -> Bridge<Vec<CatalogTab>> {
    let saved = app.store().await.settings().catalog.my_tab.clone();
    let mut tabs = Vec::new();
    if let Some(my_tab) = saved {
        // Условия хранятся сырым JSON: настройки не знают про клиент API.
        // Разбор ломается только если файл правили руками — тогда вкладка
        // просто не показывается, а остальное работает.
        match serde_json::from_value(my_tab.filter) {
            Ok(filter) => tabs.push(CatalogTab {
                id: "my".into(),
                label: my_tab.name,
                subtitle: "Персонально настроенный раздел".into(),
                filter,
                custom: true,
            }),
            Err(error) => log::warn!("«Моя вкладка» не разобралась, показываем без неё: {error}"),
        }
    }
    tabs.extend(anix_api::catalog::built_in_tabs());
    Ok(tabs)
}

/// Вкладки экрана «Популярное» вместе с условиями отбора.
///
/// Отдельно от `catalog_tabs`: у оригинала это отдельный экран со своими
/// четырьмя вкладками (`fragment_top_tabs`), а не сортировка каталога.
/// Сети не требует — условия постоянные, как и справочники.
#[tauri::command]
pub async fn popular_tabs() -> Bridge<Vec<CatalogTab>> {
    Ok(anix_api::catalog::popular_tabs())
}

/// Справочники панели фильтров: жанры, студии, страны, сезоны, рейтинги.
///
/// Эндпоинтов под них не существует — это константы из `arrays.xml` APK,
/// см. `anix_api::dictionaries`. Сети не требует, поэтому не `async` по сути.
#[tauri::command]
pub async fn dictionaries() -> Bridge<Dictionaries> {
    // Верхнюю границу годов считаем от текущей даты, а не зашиваем: иначе
    // через год анонсы перестанут попадать в диапазон.
    Ok(anix_api::catalog::dictionaries(
        anix_api::catalog::current_year(),
    ))
}

/// Запоминает выбранную вкладку каталога.
#[tauri::command]
pub async fn set_catalog_tab(app: State<'_, Arc<App>>, tab: String) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.catalog.tab = tab)?;
    Ok(())
}

/// Запоминает порядок выдачи каталога.
#[tauri::command]
pub async fn set_catalog_sort(app: State<'_, Arc<App>>, sort: i32) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.catalog.sort = sort)?;
    Ok(())
}

/// Запоминает, открыта ли панель фильтров.
#[tauri::command]
pub async fn set_filters_open(app: State<'_, Arc<App>>, open: bool) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.catalog.filters_open = open)?;
    Ok(())
}

/// Сохраняет условия отбора как «Мою вкладку». `null` — убрать вкладку.
#[tauri::command]
pub async fn set_my_tab(
    app: State<'_, Arc<App>>,
    name: Option<String>,
    filter: Option<ReleaseFilter>,
) -> Bridge<()> {
    let my_tab = match (name, filter) {
        (Some(name), Some(filter)) => Some(MyTab {
            name,
            filter: serde_json::to_value(filter).unwrap_or(serde_json::Value::Null),
        }),
        _ => None,
    };
    app.store()
        .await
        .update(|settings| settings.catalog.my_tab = my_tab)?;
    Ok(())
}

/// Запоминает состояние раздела «Списки».
#[tauri::command]
pub async fn set_lists_state(
    app: State<'_, Arc<App>>,
    tab: String,
    sort: String,
    announce: String,
    view: String,
) -> Bridge<()> {
    app.store().await.update(|settings| {
        settings.lists = ListsSettings {
            tab,
            sort,
            announce,
            view,
        }
    })?;
    Ok(())
}

/// Состояние раздела «Списки» из настроек.
#[tauri::command]
pub async fn lists_settings(app: State<'_, Arc<App>>) -> Bridge<ListsSettings> {
    let store = app.store().await;
    let mut lists = store.settings().lists.clone();
    // Вкладка при запуске (фаза G) решает ядро: раздел читает своё
    // состояние один раз за запуск и получает уже нужную вкладку.
    if let Some(tab) = store.settings().start_tabs.lists.clone() {
        lists.tab = tab;
    }
    Ok(lists)
}

/// Недавние поисковые запросы. Истории поиска в API нет — она локальная.
#[tauri::command]
pub async fn search_history_local(app: State<'_, Arc<App>>) -> Bridge<Vec<String>> {
    Ok(app.store().await.settings().search_history.clone())
}

#[tauri::command]
pub async fn remember_search(app: State<'_, Arc<App>>, query: String) -> Bridge<()> {
    app.store().await.remember_search(&query)?;
    Ok(())
}

#[tauri::command]
pub async fn clear_search_history(app: State<'_, Arc<App>>) -> Bridge<()> {
    app.store().await.clear_search_history()?;
    Ok(())
}

#[tauri::command]
pub async fn restore_search_history(app: State<'_, Arc<App>>, queries: Vec<String>) -> Bridge<()> {
    app.store().await.restore_search_history(&queries)?;
    Ok(())
}

/// Закрывает подсказку или возвращает её обратно.
///
/// Одна команда на оба направления: без возврата закрытую подсказку не
/// показать снова, и самопроверка проверила бы её ровно один раз за жизнь
/// установки.
#[tauri::command]
pub async fn set_hint_dismissed(
    app: State<'_, Arc<App>>,
    key: String,
    dismissed: bool,
) -> Bridge<()> {
    app.store().await.set_hint_dismissed(&key, dismissed)?;
    Ok(())
}

/// Состояние каталога из настроек.
#[tauri::command]
pub async fn catalog_settings(app: State<'_, Arc<App>>) -> Bridge<CatalogSettings> {
    let store = app.store().await;
    let mut catalog = store.settings().catalog.clone();
    // Вкладка при запуске (фаза G) — см. `lists_settings`.
    if let Some(tab) = store.settings().start_tabs.catalog.clone() {
        catalog.tab = tab;
    }
    Ok(catalog)
}

/// Поведение (фаза G): вкладки при запуске и память озвучки.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Behaviour {
    pub start_tabs: anix_config::StartTabs,
    pub remember_selection: bool,
}

#[tauri::command]
pub async fn behaviour(app: State<'_, Arc<App>>) -> Bridge<Behaviour> {
    let store = app.store().await;
    Ok(Behaviour {
        start_tabs: store.settings().start_tabs.clone(),
        remember_selection: store.settings().remember_selection,
    })
}

/// Сохраняет поведение. Выключенная память озвучки забывает и уже
/// запомненное: выключил — значит, помнить не надо.
#[tauri::command]
pub async fn set_behaviour(app: State<'_, Arc<App>>, behaviour: Behaviour) -> Bridge<()> {
    let empty = |tab: Option<String>| tab.filter(|tab| !tab.is_empty());
    app.store().await.update(|settings| {
        settings.start_tabs = anix_config::StartTabs {
            catalog: empty(behaviour.start_tabs.catalog),
            lists: empty(behaviour.start_tabs.lists),
        };
        settings.remember_selection = behaviour.remember_selection;
        if !behaviour.remember_selection {
            settings.selections.clear();
        }
    })?;
    Ok(())
}

/// Сколько места занимает кэш картинок (фаза G).
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct CacheUsage {
    pub bytes: u64,
    pub files: u64,
}

#[tauri::command]
pub async fn image_cache_usage(app: State<'_, Arc<App>>) -> Bridge<CacheUsage> {
    let (bytes, files) = app.proxy().image_cache_usage();
    Ok(CacheUsage { bytes, files })
}

/// Очищает кэш картинок. Возвращает, сколько стало — обычно ноль.
#[tauri::command]
pub async fn clear_image_cache(app: State<'_, Arc<App>>) -> Bridge<CacheUsage> {
    let freed = app.proxy().clear_image_cache();
    log::info!("кэш картинок очищен: {freed} байт");
    let (bytes, files) = app.proxy().image_cache_usage();
    Ok(CacheUsage { bytes, files })
}

/// Версия приложения — для экрана настроек.
#[tauri::command]
pub async fn app_version(handle: tauri::AppHandle) -> Bridge<String> {
    Ok(handle.package_info().version.to_string())
}

/// Тема оформления.
#[tauri::command]
pub async fn set_theme(app: State<'_, Arc<App>>, theme: String) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.theme = theme)?;
    Ok(())
}

/// Сворачивать окно в трей вместо закрытия.
#[tauri::command]
pub async fn set_minimize_to_tray(app: State<'_, Arc<App>>, enabled: bool) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.minimize_to_tray = enabled)?;
    Ok(())
}

/// Желаемое качество воспроизведения.
#[tauri::command]
pub async fn set_preferred_quality(app: State<'_, Arc<App>>, quality: u32) -> Bridge<()> {
    app.store()
        .await
        .update(|settings| settings.preferred_quality = quality)?;
    Ok(())
}

/// С какой секунды продолжить серию. `null` — начинать сначала.
///
/// Решение «продолжать или нет» принимается здесь, а не во фронте: правило
/// одно (`Progress::is_resumable`), и дублировать его в UI нельзя — разъедутся.
#[tauri::command]
pub async fn resume_position(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    position: i32,
) -> Bridge<Option<f64>> {
    Ok(app
        .store()
        .await
        .progress(release_id, source_id, position)
        .filter(Progress::is_resumable)
        .map(|progress| progress.seconds))
}

/// Запоминает, докуда досмотрели.
///
/// Фронт зовёт это редко (раз в несколько секунд и при уходе со страницы):
/// каждый вызов переписывает файл настроек целиком.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn set_watch_progress(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    position: i32,
    voiceover_id: i64,
    seconds: f64,
    duration: Option<f64>,
    title: String,
    image: Option<String>,
) -> Bridge<EpisodeMark> {
    let ending_start = app.ending_for(release_id, source_id, position);
    let mut store = app.store().await;
    let was_finished = store
        .progress(release_id, source_id, position)
        .is_some_and(|progress| progress.is_finished());
    store.set_progress(
        release_id,
        source_id,
        position,
        ProgressUpdate {
            seconds,
            duration,
            voiceover_id,
            title,
            image,
            ending_start,
        },
    )?;
    // Отметку для списка серий считает ядро — тем же правилом, что и
    // «досмотрено» в плеере; фронт её только показывает.
    let mark = store
        .progress(release_id, source_id, position)
        .map(|progress| EpisodeMark::new(position, &progress))
        .unwrap_or(EpisodeMark {
            position,
            percent: 0,
            finished: false,
            minutes_left: 0,
        });
    drop(store);
    // Только что досмотрели — отметка уходит и на сервер, как у оригинала:
    // её увидят официальное приложение и другие устройства. В фоне и без
    // ошибки наружу: просмотр не должен спотыкаться о сеть.
    if mark.finished && !was_finished && app.signed_in().await {
        let app = Arc::clone(&app);
        tauri::async_runtime::spawn(async move {
            if let Err(error) = app
                .api()
                .await
                .watch_episodes(release_id, source_id, Some(position))
                .await
            {
                log::warn!("отметка серии не ушла на сервер: {error}");
            }
        });
    }
    Ok(mark)
}

/// Все серии источника — просмотрены или нет — на сервере. Своя часть
/// (прогресс в настройках) пишется фронтом по сериям; без входа отметки
/// только свои, и команда молча ничего не делает.
#[tauri::command]
pub async fn sync_episodes_watched(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    watched: bool,
) -> Bridge<()> {
    if !app.signed_in().await {
        return Ok(());
    }
    let api = app.api().await;
    if watched {
        api.watch_episodes(release_id, source_id, None).await?;
    } else {
        api.unwatch_episodes(release_id, source_id, None).await?;
    }
    Ok(())
}

/// Всё, что нужно экрану релиза, одним ответом.
///
/// Раньше фронт делал три запроса подряд — озвучки, источники, серии, — и
/// открытие релиза стоило 3.1 секунды. Здесь они идут параллельно, а выбор
/// озвучки и источника делает ядро по тем же правилам, что делал фронт:
/// продолжаем в той озвучке, где смотрели, источник предпочитаем Kodik.
#[derive(serde::Serialize)]
pub struct ReleaseScreen {
    pub release: Option<Release>,
    pub voiceovers: Vec<Voiceover>,
    pub sources: Vec<Source>,
    pub episodes: Vec<Episode>,
    /// Выбранная озвучка и источник — те, для которых отданы серии.
    pub voiceover_id: Option<i64>,
    pub source_id: Option<i64>,
    pub marks: Vec<EpisodeMark>,
}

/// Источник, у которого нерабочность записана прямо в названии, не выбираем
/// автоматически: «Sovet (не работает)» — реальный пример из выдачи.
pub(crate) fn source_looks_broken(source: &Source) -> bool {
    source.name.to_lowercase().contains("не работает")
}

#[tauri::command]
pub async fn release_screen(
    app: State<'_, Arc<App>>,
    id: i64,
    voiceover_id: Option<i64>,
    source_id: Option<i64>,
) -> Bridge<ReleaseScreen> {
    let api = app.api().await;

    // Релиз и озвучки не зависят друг от друга — берём параллельно.
    let (release, voiceovers) = tokio::join!(api.release(id), api.voiceovers(id));
    let release = release?;
    let voiceovers = voiceovers?;

    // Явный выбор человека запоминается (фаза G); без него — то, что
    // выбирали или смотрели в прошлый раз, если память включена.
    let explicit = voiceover_id.is_some();
    let remembered = if explicit {
        None
    } else {
        app.store().await.selection(id)
    };
    let voiceover_id = voiceover_id.or(remembered.map(|chosen| chosen.voiceover_id));
    let source_id = source_id.or(remembered.and_then(|chosen| chosen.source_id));
    let chosen_voiceover = voiceover_id
        .filter(|wanted| voiceovers.iter().any(|voiceover| voiceover.id == *wanted))
        .or_else(|| voiceovers.first().map(|voiceover| voiceover.id));

    let Some(voiceover) = chosen_voiceover else {
        return Ok(ReleaseScreen {
            release,
            voiceovers,
            sources: Vec::new(),
            episodes: Vec::new(),
            voiceover_id: None,
            source_id: None,
            marks: Vec::new(),
        });
    };

    let sources = api.sources(id, voiceover).await?;
    let chosen_source = source_id
        .filter(|wanted| sources.iter().any(|source| source.id == *wanted))
        .or_else(|| {
            // Kodik предпочтителен: у него больше всего серий и он размотан
            // лучше остальных.
            sources
                .iter()
                .find(|source| {
                    source.name.eq_ignore_ascii_case("kodik") && !source_looks_broken(source)
                })
                .or_else(|| sources.iter().find(|source| !source_looks_broken(source)))
                .or_else(|| sources.first())
                .map(|source| source.id)
        });

    let Some(source) = chosen_source else {
        return Ok(ReleaseScreen {
            release,
            voiceovers,
            sources,
            episodes: Vec::new(),
            voiceover_id: Some(voiceover),
            source_id: None,
            marks: Vec::new(),
        });
    };

    if explicit {
        let selection = anix_config::Selection {
            voiceover_id: voiceover,
            source_id: Some(source),
        };
        if let Err(error) = app.store().await.remember_selection(id, selection) {
            log::warn!("выбор озвучки не запомнен: {error}");
        }
    }

    let episodes = api.episodes(id, voiceover, source).await?;
    let mut marks: Vec<EpisodeMark> = app
        .store()
        .await
        .progress_for_source(id, source)
        .iter()
        .map(|(position, progress)| EpisodeMark::new(*position, progress))
        .collect();
    merge_server_marks(&mut marks, &episodes);

    Ok(ReleaseScreen {
        release,
        voiceovers,
        sources,
        episodes,
        voiceover_id: Some(voiceover),
        source_id: Some(source),
        marks,
    })
}

/// Серверные отметки «просмотрено» поверх своих: что человек досмотрел в
/// официальном приложении или на другом устройстве, у нас тоже с ✓.
/// Своя доля просмотра остаётся, если она есть; отметка только добавляется.
fn merge_server_marks(marks: &mut Vec<EpisodeMark>, episodes: &[anix_api::Episode]) {
    for episode in episodes.iter().filter(|episode| episode.is_watched) {
        match marks
            .iter_mut()
            .find(|mark| mark.position == episode.position)
        {
            Some(mark) => {
                mark.finished = true;
                mark.percent = 100;
                mark.minutes_left = 0;
            }
            None => marks.push(EpisodeMark {
                position: episode.position,
                percent: 100,
                finished: true,
                minutes_left: 0,
            }),
        }
    }
}

/// Отметки просмотра по сериям одного источника.
#[tauri::command]
pub async fn episode_marks(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
) -> Bridge<Vec<EpisodeMark>> {
    Ok(app
        .store()
        .await
        .progress_for_source(release_id, source_id)
        .iter()
        .map(|(position, progress)| EpisodeMark::new(*position, progress))
        .collect())
}

/// Незаконченные серии, свежие сначала — экран «Продолжить».
#[tauri::command]
pub async fn continue_watching(app: State<'_, Arc<App>>, limit: usize) -> Bridge<Vec<Unfinished>> {
    Ok(app.store().await.unfinished(limit))
}

/// Ставит серию в очередь на загрузку.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn enqueue_download(
    app: State<'_, Arc<App>>,
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    position: i32,
    title: String,
    embed_url: String,
    voiceover: Option<String>,
    source: Option<String>,
) -> Bridge<u64> {
    if embed_url.trim().is_empty() {
        return Err(BridgeError::BadInput("у серии нет ссылки".into()));
    }
    Ok(app.queue().enqueue(Request {
        release_id,
        voiceover_id,
        source_id,
        position,
        title,
        embed_url,
        voiceover,
        source,
        // Одна серия из её строки — в качестве из настроек плеера; выбор
        // качества есть у диалога «Скачать серии» (`downloads::enqueue_downloads`).
        quality: None,
    })?)
}

/// Очередь загрузок целиком.
#[tauri::command]
pub async fn downloads(app: State<'_, Arc<App>>) -> Bridge<Vec<Entry>> {
    Ok(app.queue().entries().to_vec())
}

/// Возвращает упавшую загрузку в очередь.
#[tauri::command]
pub async fn retry_download(app: State<'_, Arc<App>>, id: u64) -> Bridge<()> {
    app.forget_cancellation(id);
    Ok(app.queue().retry(id)?)
}

/// Убирает запись из очереди.
///
/// Готовый файл остаётся на диске, а недописанное убирается: промежуточные
/// файлы занимают место, равное самой серии, и оставлять их незачем.
#[tauri::command]
pub async fn remove_download(app: State<'_, Arc<App>>, id: u64) -> Bridge<()> {
    app.cancel(id);

    // Идущую загрузку не трогаем: задача ещё пишет, и удалённые сейчас
    // файлы она создала бы заново (а на Windows открытые не удаляются
    // вовсе). Хвост уберёт сама задача, когда остановится
    // (`downloads::run_one`). Файлы, которые делит другая запись той же
    // серии, тоже не трогаем.
    let mut queue = app.queue();
    if let Some(entry) = queue.entries().iter().find(|entry| entry.id == id)
        && !matches!(
            entry.status,
            anix_download::queue::Status::Done | anix_download::queue::Status::Running
        )
        && !queue
            .entries()
            .iter()
            .any(|other| other.id != id && other.path == entry.path)
    {
        anix_download::fetch::discard(&entry.path);
        prune_download_dirs(&queue, &entry.path, Some(id));
    }
    Ok(queue.remove(id)?)
}

/// Прерывает текущую загрузку.
#[tauri::command]
pub async fn cancel_download(app: State<'_, Arc<App>>, id: u64) -> Bridge<()> {
    app.cancel(id);
    Ok(())
}

/// Скачанное на диске.
///
/// Список строится обходом каталога, а не по очереди: библиотеку могли
/// пополнить или почистить в обход приложения, и показывать надо то,
/// что есть на самом деле.
#[tauri::command]
pub async fn library(app: State<'_, Arc<App>>) -> Bridge<Vec<Downloaded>> {
    let root = app.queue().root().to_path_buf();
    // Серия из очереди знает, что она такое, — такую можно включить в
    // плеере (этап 4a). Файлы, подложенные в обход приложения, только
    // показываются и удаляются.
    let known: Vec<(std::path::PathBuf, LocalEpisode)> = app
        .queue()
        .entries()
        .iter()
        .filter(|entry| entry.status == anix_download::queue::Status::Done)
        .map(|entry| {
            (
                entry.path.clone(),
                LocalEpisode {
                    release_id: entry.release_id,
                    source_id: entry.source_id,
                    voiceover_id: entry.voiceover_id,
                    position: entry.position,
                    title: entry.title.clone(),
                    embed_url: entry.embed_url.clone(),
                    voiceover: entry.voiceover.clone(),
                },
            )
        })
        .collect();
    // Название — первый каталог под корнем: за ним у новых серий идёт
    // каталог озвучки, у скачанных раньше — сразу файл.
    let describe = |path: std::path::PathBuf, episode: Option<LocalEpisode>| Downloaded {
        title: anix_download::queue::release_dir_name(&root, &path)
            .or_else(|| {
                path.parent()
                    .and_then(|dir| dir.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default(),
        name: path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        bytes: std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0),
        modified: std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|since| since.as_secs() as i64),
        path: path.to_string_lossy().into_owned(),
        episode,
    };
    let mut found: Vec<Downloaded> = anix_download::queue::library(&root)
        .into_iter()
        .map(|path| {
            let episode = known
                .iter()
                .find(|(known, _)| *known == path)
                .map(|(_, episode)| episode.clone());
            describe(path, episode)
        })
        .collect();
    // Самопроверка: скачанная фикстура лежит во временном каталоге, мимо
    // библиотеки пользователя, но включаться должна тем же путём.
    if let Some((episode, path)) = crate::fixture::downloaded_file() {
        let mut item = describe(
            path,
            Some(LocalEpisode {
                release_id: episode.release_id,
                source_id: episode.source_id,
                voiceover_id: episode.voiceover_id,
                position: episode.position,
                title: episode.title.clone(),
                embed_url: episode.embed_url,
                voiceover: None,
            }),
        );
        item.title = episode.title;
        found.push(item);
    }
    Ok(found)
}

/// Скачанная серия на диске.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Downloaded {
    /// Название релиза — имя каталога.
    pub title: String,
    /// Имя файла без расширения, обычно «07 серия».
    pub name: String,
    pub bytes: u64,
    /// Когда файл записан, секунды Unix: порядок «Недавние» на экране
    /// загрузок. `None` — система времени не отдала.
    pub modified: Option<i64>,
    pub path: String,
    /// Что это за серия, если её скачало приложение: с этим её можно
    /// включить в плеере без сети. `None` — файл подложен вручную.
    pub episode: Option<LocalEpisode>,
}

/// Серия, которую знает очередь загрузок.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LocalEpisode {
    pub release_id: i64,
    pub source_id: i64,
    pub voiceover_id: i64,
    pub position: i32,
    pub title: String,
    pub embed_url: String,
    /// Имя озвучки, если запись очереди его знает.
    pub voiceover: Option<String>,
}

/// Удаляет скачанный файл с диска.
#[tauri::command]
pub async fn delete_downloaded(app: State<'_, Arc<App>>, path: String) -> Bridge<()> {
    // Удалять можно только внутри каталога загрузок: путь приходит из фронта,
    // и полагаться на него нельзя.
    // Сверка по настоящим путям: `Path::starts_with` лексический, и
    // `<каталог>/../../что-угодно` его проходил. Удаляем только видео.
    let root = app.queue().root().to_path_buf();
    let target = std::path::PathBuf::from(&path);
    // Путь внутри каталога загрузок — он же нужен, чтобы убрать опустевшие
    // каталоги в координатах очереди: настоящий путь корня может
    // отличаться от записанного (`/var` и `/private/var` на маке).
    let relative = match (root.canonicalize(), target.canonicalize()) {
        (Ok(root), Ok(target)) => target
            .strip_prefix(&root)
            .ok()
            .map(std::path::Path::to_path_buf),
        _ => None,
    };
    let video = target
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
    let Some(relative) = relative.filter(|_| video) else {
        return Err(BridgeError::BadInput("файл вне каталога загрузок".into()));
    };
    std::fs::remove_file(&target)
        .map_err(|err| BridgeError::BadInput(format!("не удалось удалить: {err}")))?;
    // Опустевшие каталоги озвучки и релиза — следом.
    prune_download_dirs(&app.queue(), &root.join(relative), None);
    Ok(())
}

/// Убирает опустевшие каталоги над файлом загрузки, кроме тех, куда ещё
/// пишет или будет писать запись очереди (`except` — запись, которую как
/// раз снимают).
pub(crate) fn prune_download_dirs(
    queue: &anix_download::queue::Queue,
    file: &std::path::Path,
    except: Option<u64>,
) {
    use anix_download::queue::Status;
    anix_download::queue::prune_empty_dirs(file, queue.root(), |dir| {
        queue.entries().iter().any(|entry| {
            Some(entry.id) != except
                && matches!(
                    entry.status,
                    Status::Queued | Status::Running | Status::Paused
                )
                && entry.path.starts_with(dir)
        })
    });
}

/// Открывает каталог загрузок в файловом менеджере системы.
///
/// Только на десктопе: на телефоне каталог приложения приватный, и
/// показывать его некому — фронт кнопку там не рисует. Под самопроверкой
/// окно Finder не открываем: прогон тихий (`quiet.rs`).
#[tauri::command]
pub async fn reveal_downloads(app: State<'_, Arc<App>>) -> Bridge<()> {
    let root = app.queue().root().to_path_buf();
    std::fs::create_dir_all(&root)
        .map_err(|err| BridgeError::BadInput(format!("каталог загрузок недоступен: {err}")))?;
    if crate::smoke_mode() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let program = Some("open");
    #[cfg(target_os = "windows")]
    let program = Some("explorer");
    #[cfg(target_os = "linux")]
    let program = Some("xdg-open");
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let program: Option<&str> = None;
    let Some(program) = program else {
        return Err(BridgeError::BadInput(
            "на этой системе папку не открыть".into(),
        ));
    };
    std::process::Command::new(program)
        .arg(&root)
        .spawn()
        .map_err(|err| BridgeError::BadInput(format!("не удалось открыть папку: {err}")))?;
    Ok(())
}

/// Префикс локального прокси.
///
/// Фронт собирает из него адреса картинок сам: атрибут `src` надо подставить
/// синхронно, а команда моста асинхронна.
#[tauri::command]
pub async fn proxy_base(app: State<'_, Arc<App>>) -> Bridge<String> {
    Ok(app.proxy().base_url())
}

/// Сколько байт картинок отдал прокси: байты, штуки, попаданий в кэш.
///
/// Нужно самопроверке: Resource Timing в WKWebView отдаёт нули для чужого
/// источника даже с `Timing-Allow-Origin`, поэтому вес меряется там, где
/// байты реально проходят.
#[tauri::command]
pub async fn image_stats(app: State<'_, Arc<App>>) -> Bridge<(u64, u64, u64)> {
    Ok(app.proxy().image_stats())
}

/// То же по ширине ресайза: `(ширина, байты, штуки)`. Вес страницы
/// каталога — это постеры карточек, а не среднее по всем картинкам.
#[tauri::command]
pub async fn image_stats_by_width(app: State<'_, Arc<App>>) -> Bridge<Vec<(u32, u64, u64)>> {
    Ok(app.proxy().image_stats_by_width())
}

/// На какой платформе работает приложение: `android`, `macos`, `windows`,
/// `linux` (`ios` — на будущее, ADR-004).
///
/// Признак отдаёт ядро, а не фронт угадывает по `navigator` (ADR-002):
/// фронт заменяем, и правило «что показывать на этой платформе» не должно
/// жить в нём своим способом. Нужно настройкам — «Сворачивать в трей» и
/// каталог загрузок на телефоне не значат ничего.
#[tauri::command]
pub fn platform() -> String {
    let name = if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    name.to_string()
}

/// Сообщение из вебвью в лог процесса.
///
/// Смотреть глазами на окно ненадёжно: оно перекрывается другими приложениями,
/// а на спящем дисплее скриншот вовсе чёрный. Поэтому фронт умеет писать в тот же
/// лог, что и ядро.
#[tauri::command]
pub fn ui_log(level: String, message: String) {
    match level.as_str() {
        "error" => log::error!("[ui] {message}"),
        "warn" => log::warn!("[ui] {message}"),
        _ => log::info!("[ui] {message}"),
    }
}

/// Список команд моста.
///
/// Единственное место, где перечисляются каналы: добавил команду — добавь сюда,
/// иначе фронт получит «command not found» вместо вызова.
pub fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        release,
        take_deep_link,
        cassette_stats,
        simulate_offline,
        random_release,
        voiceovers,
        sources,
        episodes,
        vote_release,
        delete_release_vote,
        related,
        franchise::search_franchise,
        franchise::franchise_years,
        franchise::franchise_window,
        search_releases,
        search_releases_any,
        search_collections,
        search_profiles,
        filter_releases,
        bookmarks,
        profile,
        profile_bookmarks,
        profile_friends,
        profile_release_votes,
        overview_hub,
        interesting,
        discussing,
        watching_now,
        comments_week,
        recommendations,
        collections_week,
        schedule,
        collections,
        favorite_collections,
        profile_collections,
        collection,
        collection_releases,
        release_collections,
        add_release_to_collection,
        own_collections_for_release,
        set_release_in_collection,
        create_collection_with_release,
        release_comments,
        comment_replies,
        collection_comments,
        collection_comment_replies,
        profile_comments,
        friend_request_send,
        friend_request_remove,
        friend_request_hide,
        friend_requests,
        blocklist,
        set_blocked,
        preferences,
        set_privacy,
        toggle_incognito,
        set_status,
        social_pages,
        set_social_pages,
        login_info,
        change_login,
        change_password,
        set_avatar,
        delete_avatar,
        add_comment,
        edit_comment,
        delete_comment,
        vote_comment,
        add_favorite_collection,
        remove_favorite_collection,
        add_to_list,
        remove_from_list,
        random_from_list,
        random_favorite,
        random_from_collection,
        sign_in,
        sign_up,
        sign_up_verify,
        sign_up_resend,
        restore_password,
        restore_verify,
        restore_resend,
        current_account,
        sign_out,
        settings,
        favorites,
        history,
        add_favorite,
        remove_favorite,
        search_in_list,
        search_favorites,
        search_history,
        catalog_tabs,
        popular_tabs,
        catalog_settings,
        lists_settings,
        set_lists_state,
        search_history_local,
        remember_search,
        clear_search_history,
        restore_search_history,
        set_hint_dismissed,
        dictionaries,
        set_catalog_tab,
        set_catalog_sort,
        set_filters_open,
        set_my_tab,
        set_preferred_quality,
        set_theme,
        set_minimize_to_tray,
        resume_position,
        set_watch_progress,
        continue_watching,
        episode_marks,
        sync_episodes_watched,
        release_screen,
        voiceover_types,
        enqueue_download,
        downloads,
        retry_download,
        remove_download,
        cancel_download,
        library,
        delete_downloaded,
        reveal_downloads,
        downloads::pause_download,
        downloads::resume_download,
        downloads::pause_downloads,
        downloads::resume_downloads,
        downloads::downloads_summary,
        downloads::download_plan,
        downloads::download_sizes,
        downloads::enqueue_downloads,
        proxy_base,
        image_stats,
        image_stats_by_width,
        platform,
        ui_log,
        behaviour,
        set_behaviour,
        image_cache_usage,
        clear_image_cache,
        app_version,
        crate::qr_sign_in::qr_sign_in_available,
        crate::qr_sign_in::qr_sign_in_start,
        crate::qr_sign_in::qr_sign_in_stop,
        crate::qr_sign_in::qr_sign_in_refresh,
        crate::qr_sign_in::qr_sign_in_state,
        playback::prepare_playback,
        playback::prefetch_playback,
        playback::playback_layout,
        playback::player_setup,
        playback::set_player_settings,
        playback::record_watch_start,
        playback::player_fixture,
        playback::player_presentation,
        playback::episode_neighbours,
        playback::player_autoplayed,
        playback::player_interaction,
        playback::player_fixture_stats,
        playback::smoke_snapshot,
    ]
}

#[cfg(test)]
mod watched_tests {
    use super::*;

    fn episode(position: i32, watched: bool) -> anix_api::Episode {
        serde_json::from_value(serde_json::json!({
            "releaseId": 1, "sourceId": 2, "position": position, "is_watched": watched
        }))
        .unwrap()
    }

    #[test]
    fn server_marks_add_but_keep_own() {
        let mut marks = vec![EpisodeMark {
            position: 1,
            percent: 40,
            finished: false,
            minutes_left: 12,
        }];
        merge_server_marks(
            &mut marks,
            &[episode(1, true), episode(2, true), episode(3, false)],
        );
        let first = marks.iter().find(|mark| mark.position == 1).unwrap();
        assert!(first.finished, "сервер сказал «просмотрено» — значит, ✓");
        assert!(marks.iter().any(|mark| mark.position == 2 && mark.finished));
        assert!(
            !marks.iter().any(|mark| mark.position == 3),
            "без отметки — ничего не выдумываем"
        );
    }
}
