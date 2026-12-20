//! Настройки, аккаунты и токены.
//!
//! Отвечает за: настройки приложения, список аккаунтов, активный профиль,
//! токены в системном хранилище (Keychain на macOS, Credential Manager на Windows,
//! Keystore на Android).
//!
//! Инвариант: токен никогда не попадает в обычный JSON-конфиг и в логи.
//! В `anixapp` это не так — `electron/lib/accounts-store.js:86` пишет аккаунты
//! вместе с полем `token` в открытый `auth.json`. Разделение проходит по модулям:
//! [`settings`] — обычные настройки, [`secrets`] — всё, что идёт в системное хранилище.
//!
//! Пути к файлам крейт не вычисляет: их передаёт вызывающий, потому что каталоги
//! приложения знает Tauri, а крейт остаётся платформенно-нейтральным.

mod error;
pub mod player;
pub mod secrets;
pub mod settings;
mod store;

pub use error::ConfigError;
pub use player::{EndPolicy, PlayerPolicy, PlayerSettings, SkipLayout, Span};
pub use secrets::{FileStore, MemoryStore, SecretStore};
pub use settings::{
    Account, CatalogSettings, EpisodeMark, ListsSettings, MyTab, Progress, Selection, Settings,
    StartTabs, Unfinished, parse_progress_key, progress_key,
};
pub use store::{ProgressUpdate, Store, Tokens};
