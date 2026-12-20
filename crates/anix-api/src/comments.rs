//! Комментарии к релизам и коллекциям — только чтение.
//!
//! Форма ответа у обоих одна: `PageableResponse<Comment>`. Различаются они
//! лишь тем, к чему привязан комментарий — к релизу или к коллекции, — и
//! путём: `release/comment/all/...` против `collection/comment/all/...`.
//!
//! Написать, проголосовать и удалить API тоже умеет (`add`, `vote`, `delete`,
//! `edit`, `process`), но этого здесь нет намеренно: чтение популярных не
//! требует ничего, кроме одного запроса, а запись — правил, модерации и
//! экранов, которых у нас пока нет (`docs/UX-AUDIT.md`, 2.11).

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::jackson::Ref;
use crate::models::{Page, Release};

/// Порядок комментариев.
///
/// Коды сняты с меню оригинала (`comments_sort`: «Сначала новые», «Сначала
/// старые», «Сначала популярные») и подтверждены живым замером 2026-09-12:
/// при `sort=3` первым идёт комментарий с 2354 голосами, при `sort=2` —
/// запись 2020 года.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentSort {
    #[default]
    Newest,
    Oldest,
    Popular,
}

impl CommentSort {
    fn code(self) -> i32 {
        match self {
            Self::Newest => 1,
            Self::Oldest => 2,
            Self::Popular => 3,
        }
    }
}

/// Автор комментария.
///
/// Это не [`crate::Profile`], а его проекция: в комментариях приезжают
/// тринадцать полей вместо девяноста одного. Заводить ради этого второй
/// «профиль» неприятно, но притворяться, что здесь полный, — хуже: экран
/// стал бы показывать нули там, где сервер просто ничего не прислал.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentAuthor {
    pub id: i64,
    #[serde(default)]
    pub login: String,
    /// Готовая ссылка на аватар. Наружу — только через прокси (ADR-005).
    #[serde(default)]
    pub avatar: Option<String>,
    /// Значок: подпись и картинка. `badge_type` — вид, но какие бывают виды,
    /// установить не на чем: во всех просмотренных выдачах значок пуст.
    #[serde(default)]
    pub badge_name: Option<String>,
    #[serde(default)]
    pub badge_url: Option<String>,
    #[serde(default)]
    pub privilege_level: i32,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,
    #[serde(default)]
    pub is_banned: bool,
}

/// Комментарий к релизу или коллекции.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: i64,
    #[serde(default)]
    pub profile: Option<CommentAuthor>,
    #[serde(default)]
    pub message: String,
    /// Секунды эпохи.
    #[serde(default)]
    pub timestamp: i64,
    /// Сумма голосов: бывает отрицательной.
    #[serde(default)]
    pub vote_count: i64,
    /// Свой голос: 0 — нет, 1 — минус, 2 — плюс (как шлёт его
    /// `comment/vote/{id}/{vote}`, `anixapp/utils/comment.ts`). Без токена
    /// всегда ноль.
    #[serde(default)]
    pub vote: i32,
    /// Текст спрятан под плашку «Нажмите, чтобы прочитать».
    #[serde(default)]
    pub is_spoiler: bool,
    #[serde(default)]
    pub is_edited: bool,
    #[serde(default)]
    pub is_deleted: bool,
    /// Это ответ на другой комментарий, а не корневая запись.
    #[serde(default)]
    pub is_reply: bool,
    #[serde(default)]
    pub parent_comment_id: Option<i64>,
    /// Сколько ответов — из этого строится «Показать N ответов».
    #[serde(default)]
    pub reply_count: i64,
    /// На какой серии оставлен. Только у комментариев к релизу.
    #[serde(default)]
    pub posted_at_episode: Option<i32>,
    /// Релиз, к которому относится комментарий.
    ///
    /// Нужен «комментариям недели»: там каждая запись со своего релиза.
    /// В выдаче одного релиза он один на всех и схлопывается в обратную
    /// ссылку со второй записи — раскрывает [`Client::release_comments`].
    #[serde(default)]
    pub release: Option<Ref<Release>>,
}

impl Client {
    /// Комментарии релиза.
    pub async fn release_comments(
        &self,
        release_id: i64,
        page: i64,
        sort: CommentSort,
    ) -> Result<Page<Comment>, ApiError> {
        let mut result: Page<Comment> = self
            .call_page(
                Request::get(format!("release/comment/all/{release_id}/{page}"))
                    .query("sort", sort.code()),
                page,
            )
            .await?;
        expand_releases(&mut result.content);
        Ok(result)
    }

    /// Ответы на комментарий.
    ///
    /// POST без тела — так его шлёт оригинал (`ReleaseCommentApi.replies`).
    /// GET сервер тоже принимает (проверено 2026-09-12), но повторяем то,
    /// что делает приложение: у GET нет причин остаться работающим.
    pub async fn comment_replies(
        &self,
        comment_id: i64,
        page: i64,
        sort: CommentSort,
    ) -> Result<Page<Comment>, ApiError> {
        let mut result: Page<Comment> = self
            .call_page(
                Request::post(
                    format!("release/comment/replies/{comment_id}/{page}"),
                    Body::Json(serde_json::json!({})),
                )
                .query("sort", sort.code()),
                page,
            )
            .await?;
        expand_releases(&mut result.content);
        Ok(result)
    }

    /// Комментарии коллекции. Релиза у них нет — есть коллекция, но её
    /// вызывающий и так знает, поэтому наружу она не едет.
    pub async fn collection_comments(
        &self,
        collection_id: i64,
        page: i64,
        sort: CommentSort,
    ) -> Result<Page<Comment>, ApiError> {
        self.call_page(
            Request::get(format!("collection/comment/all/{collection_id}/{page}"))
                .query("sort", sort.code()),
            page,
        )
        .await
    }
}

/// К чему комментарий: у релиза и коллекции одни и те же пути с разным
/// префиксом (`ReleaseCommentApi`, `CollectionCommentApi`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentTarget {
    Release,
    Collection,
}

impl CommentTarget {
    fn prefix(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Collection => "collection",
        }
    }
}

/// Голос за комментарий.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentVote {
    /// Снять свой голос.
    None,
    Down,
    Up,
}

impl CommentVote {
    fn code(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Down => 1,
            Self::Up => 2,
        }
    }
}

/// Почему комментарий не записался.
#[derive(Debug, thiserror::Error)]
pub enum CommentError {
    #[error("комментарий слишком короткий")]
    TooShort,
    #[error("комментарий слишком длинный")]
    TooLong,
    #[error("достигнут лимит комментариев")]
    LimitReached,
    #[error("автор добавил вас в чёрный список")]
    Blocked,
    #[error("комментарий не найден")]
    NotFound,
    #[error("комментарий уже удалён")]
    Deleted,
    #[error("это не ваш комментарий")]
    NotOwned,
    #[error("релиз или коллекция не найдены")]
    TargetNotFound,
    #[error("сервер отклонил комментарий с кодом {code}")]
    Rejected { code: i32 },
    #[error(transparent)]
    Api(#[from] ApiError),
}

/// Коды ответов — из классов оригинала (`CommentAddResponse`,
/// `CommentEditResponse`, `CommentDeleteResponse`): у каждого свои.
mod codes {
    use super::CommentError::{self, *};

    pub fn add(code: i32) -> CommentError {
        match code {
            2 => TargetNotFound,
            3 => NotFound,
            4 => TargetNotFound,
            5 => TooShort,
            6 => TooLong,
            7 => LimitReached,
            8 => Blocked,
            code => Rejected { code },
        }
    }

    pub fn edit(code: i32) -> CommentError {
        match code {
            2 => NotFound,
            3 => TooShort,
            4 => TooLong,
            5 => NotOwned,
            6 => Deleted,
            7 => TargetNotFound,
            code => Rejected { code },
        }
    }

    pub fn delete(code: i32) -> CommentError {
        match code {
            2 => NotFound,
            3 => NotOwned,
            code => Rejected { code },
        }
    }
}

#[derive(Deserialize)]
struct AddResponse {
    #[serde(default)]
    comment: Option<Comment>,
}

/// Что написать.
#[derive(Debug, Clone, Default)]
pub struct NewComment {
    pub message: String,
    pub spoiler: bool,
    /// Ответ: корневой комментарий ветки и автор, которому отвечают.
    pub parent_id: Option<i64>,
    pub reply_to_profile: Option<i64>,
}

impl Client {
    /// Комментарии профиля к релизам или к коллекциям, свежие сначала
    /// (`{release|collection}/comment/all/profile/{id}/{page}`). У
    /// комментария к релизу приезжает релиз — по нему видно, к чему он.
    pub async fn profile_comments(
        &self,
        target: CommentTarget,
        profile_id: i64,
        page: i64,
    ) -> Result<Page<Comment>, ApiError> {
        let mut result: Page<Comment> = self
            .call_page(
                Request::get(format!(
                    "{}/comment/all/profile/{profile_id}/{page}",
                    target.prefix()
                ))
                .query("sort", CommentSort::Newest.code()),
                page,
            )
            .await?;
        expand_releases(&mut result.content);
        Ok(result)
    }

    /// Ответы на комментарий коллекции — тот же POST, что у релиза.
    pub async fn collection_comment_replies(
        &self,
        comment_id: i64,
        page: i64,
        sort: CommentSort,
    ) -> Result<Page<Comment>, ApiError> {
        self.call_page(
            Request::post(
                format!("collection/comment/replies/{comment_id}/{page}"),
                Body::Json(serde_json::json!({})),
            )
            .query("sort", sort.code()),
            page,
        )
        .await
    }

    /// Пишет комментарий или ответ (`comment/add/{id}`). Возвращает
    /// записанный — с номером и временем от сервера.
    pub async fn add_comment(
        &self,
        target: CommentTarget,
        target_id: i64,
        comment: &NewComment,
    ) -> Result<Option<Comment>, CommentError> {
        let body = serde_json::json!({
            "message": comment.message,
            "spoiler": comment.spoiler,
            "parentCommentId": comment.parent_id,
            "replyToProfileId": comment.reply_to_profile,
        });
        let (code, response): (i32, AddResponse) = self
            .call_raw(Request::post(
                format!("{}/comment/add/{target_id}", target.prefix()),
                Body::Json(body),
            ))
            .await?;
        if code != crate::client::CODE_OK {
            return Err(codes::add(code));
        }
        let mut comment = response.comment;
        if let Some(comment) = comment.as_mut() {
            expand_releases(std::slice::from_mut(comment));
        }
        Ok(comment)
    }

    /// Правит свой комментарий (`comment/edit/{commentId}`).
    pub async fn edit_comment(
        &self,
        target: CommentTarget,
        comment_id: i64,
        message: &str,
        spoiler: bool,
    ) -> Result<(), CommentError> {
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(Request::post(
                format!("{}/comment/edit/{comment_id}", target.prefix()),
                Body::Json(serde_json::json!({ "message": message, "spoiler": spoiler })),
            ))
            .await?;
        if code != crate::client::CODE_OK {
            return Err(codes::edit(code));
        }
        Ok(())
    }

    /// Удаляет свой комментарий (`comment/delete/{commentId}`).
    pub async fn delete_comment(
        &self,
        target: CommentTarget,
        comment_id: i64,
    ) -> Result<(), CommentError> {
        let (code, _): (i32, serde_json::Value) = self
            .call_raw(Request::get(format!(
                "{}/comment/delete/{comment_id}",
                target.prefix()
            )))
            .await?;
        if code != crate::client::CODE_OK {
            return Err(codes::delete(code));
        }
        Ok(())
    }

    /// Голос за комментарий (`comment/vote/{commentId}/{vote}`).
    pub async fn vote_comment(
        &self,
        target: CommentTarget,
        comment_id: i64,
        vote: CommentVote,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "{}/comment/vote/{comment_id}/{}",
                target.prefix(),
                vote.code()
            )))
            .await?;
        Ok(())
    }
}

/// Раскрывает обратные ссылки на релиз внутри страницы комментариев.
pub(crate) fn expand_releases(comments: &mut [Comment]) {
    crate::jackson::expand_backrefs(comments, |comment| &mut comment.release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_codes_differ_per_action() {
        assert!(matches!(codes::add(6), CommentError::TooLong));
        assert!(matches!(codes::edit(4), CommentError::TooLong));
        assert!(matches!(codes::delete(3), CommentError::NotOwned));
        assert!(matches!(codes::add(8), CommentError::Blocked));
        assert_eq!(CommentVote::Up.code(), 2);
        assert_eq!(CommentVote::None.code(), 0);
    }

    #[test]
    fn sort_codes_match_the_menu() {
        assert_eq!(CommentSort::Newest.code(), 1);
        assert_eq!(CommentSort::Oldest.code(), 2);
        assert_eq!(CommentSort::Popular.code(), 3);
    }

    /// Урезанный ответ `/release/comment/all/609/0?sort=1`, замер 2026-09-12.
    const LIVE: &str = r#"{"content":[
        {"id":15157163,
         "profile":{"id":887339,"login":"Liebe",
                    "avatar":"https://s.anixmirai.com/avatars/x.jpg",
                    "ban_expires":0,"ban_reason":null,"privilege_level":0,
                    "badge_id":null,"badge_name":null,"badge_type":null,"badge_url":null,
                    "is_banned":false,"is_sponsor":false,"is_verified":false},
         "message":"Первое и любимое аниме до сих пор","timestamp":1789038812,
         "type":0,"vote":0,"release":{"@id":1,"id":609,"title_ru":"Наруто"},
         "parent_comment_id":null,"vote_count":1,"likes_count":1,
         "is_spoiler":false,"is_edited":false,"is_deleted":false,"is_reply":false,
         "reply_count":0,"can_like":true,"posted_at_episode":220},
        {"id":15156542,"profile":{"id":1,"login":"второй"},
         "message":"второй","timestamp":1789022356,"type":0,"vote":-1,
         "release":1,"parent_comment_id":null,"vote_count":-5,"likes_count":-5,
         "is_spoiler":true,"is_edited":true,"is_deleted":false,"is_reply":false,
         "reply_count":3,"can_like":true,"posted_at_episode":220}],
        "total_count":6473,"total_page_count":258,"current_page":0}"#;

    fn live_page() -> Page<Comment> {
        let mut page: Page<Comment> = serde_json::from_str(LIVE).unwrap();
        expand_releases(&mut page.content);
        page
    }

    #[test]
    fn comment_parses_from_the_live_shape() {
        let page = live_page();
        let first = &page.content[0];
        assert_eq!(first.id, 15_157_163);
        assert_eq!(
            first.profile.as_ref().map(|author| author.login.as_str()),
            Some("Liebe")
        );
        assert_eq!(first.vote_count, 1);
        assert_eq!(first.posted_at_episode, Some(220));
        assert!(!first.is_spoiler);

        let second = &page.content[1];
        assert_eq!(second.vote_count, -5, "оценка бывает отрицательной");
        assert_eq!(second.vote, -1);
        assert!(second.is_spoiler && second.is_edited);
        assert_eq!(second.reply_count, 3);
    }

    #[test]
    fn release_backref_is_expanded_not_lost() {
        // Со второго комментария релиз приезжает голым числом. Без раскрытия
        // «комментарии недели» показали бы карточку без релиза.
        let page = live_page();
        for comment in &page.content {
            let release = comment.release.as_ref().expect("релиз есть у обоих");
            assert_eq!(
                release.get().map(|release| release.id),
                Some(609),
                "обратная ссылка не раскрыта: {:?}",
                release.backref()
            );
        }
    }

    #[test]
    fn totals_of_comments_are_honest() {
        // В отличие от каталога, комментарии заполняют итоги: 258 страниц.
        let page = live_page();
        assert_eq!(page.total_page_count, 258);
        assert!(page.has_more);
    }
}
