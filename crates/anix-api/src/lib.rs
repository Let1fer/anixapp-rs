//! REST-клиент Anixart API.
//!
//! Написан с нуля по `docs/API.md` и dex из `anixart_v10-0.apk`; код GPL-библиотеки
//! `anixapi/` не переносится (см. `docs/DECISIONS.md`, ADR-001).
//!
//! Отвечает за: базовый URL и зеркала, User-Agent, токен, типы запросов/ответов,
//! разбор кодов `code` в доменные ошибки.
//!
//! НЕ отвечает за: подмену заголовков для CDN (`anix-proxy`), извлечение прямых
//! ссылок на видео (`anix-resolve`), хранение токена (`anix-config`).
//!
//! ```no_run
//! # async fn example() -> Result<(), anix_api::ApiError> {
//! let client = anix_api::Client::new()?;
//! if let Some(release) = client.release(17052).await? {
//!     println!("{}", release.display_title());
//! }
//! # Ok(())
//! # }
//! ```

mod auth;
mod bookmarks;
mod cassette;
pub mod catalog;
mod client;
pub mod collections;
pub mod comments;
mod deep_link;
pub mod dictionaries;
pub mod discover;
mod endpoints;
mod error;
mod filter;
mod friends;
pub mod jackson;
pub mod mirrors;
mod models;
mod preferences;
pub mod profile;
mod qr;
mod register;
mod user_agent;

pub use auth::{Session, SignInError};
pub use bookmarks::{AnnounceFilter, BookmarkList, BookmarkSort};
pub use cassette::{Cassette, CassetteMode, CassetteStats};
pub use catalog::{Bucket, CatalogTab, Choice, DEFAULT_TAB, Dictionaries};
pub use client::{Body, CODE_OK, Client, ClientBuilder, DEFAULT_BASE_URL, Request};
pub use collections::{Collection, CollectionSort, CollectionView, ReleaseCollectionSort};
pub use comments::{
    Comment, CommentAuthor, CommentError, CommentSort, CommentTarget, CommentVote, NewComment,
};
pub use deep_link::{DeepLink, SCHEME as DEEP_LINK_SCHEME};
pub use discover::{HUB_FIRST_PAGE, Hub, Interesting, Schedule};
pub use endpoints::{SearchBy, WatchedSource};
pub use error::{ApiError, CODE_UNAUTHORIZED};
pub use filter::{FilterSort, GenresMode, Range, ReleaseCategory, ReleaseFilter, ReleaseStatus};
pub use friends::{FriendError, FriendOutcome, FriendRequests};
pub use jackson::Ref;
pub use mirrors::{Mirror, Mirrors};
pub use models::{
    Badge, Episode, EpisodeUpdate, Franchise, Friend, Named, Page, Profile, Relation, Release,
    Role, Source, Taste, Voiceover, WatchDay, relation,
};
pub use preferences::{
    LoginInfo, Permission, PreferenceError, Preferences, PrivacyField, SocialPages,
};
pub use profile::{ProfileView, VoteSort};
pub use qr::{QR_SITE_URL, QrCode, QrError, QrStatus};
pub use register::{AuthError, CodeSent};
pub use user_agent::UserAgent;
