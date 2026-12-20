//! Локальный HTTP-прокси с подменой заголовков по хосту.
//!
//! Замена `anixapp/electron/setup/session-headers.js`: в Tauri нет аналога
//! Electron `webRequest`, поэтому плеер и загрузчик получают
//! `http://127.0.0.1:<port>/...`, а `Referer`/`Origin`/`User-Agent` подставляются здесь.
//!
//! Отвечает за: таблицу правил per-host, стриминг тела ответа без буферизации,
//! проброс Range-запросов, привязку к localhost со случайным портом и токеном.

mod documents;
pub mod fixture;
mod images;
mod local;
mod rules;
mod server;

pub use local::LocalFiles;
pub use rules::{BROWSER_UA, HostRule, mirror_for, rule_for};
pub use server::{Proxy, ProxyError, RuleLookup};
