//! Документы, которые ядро составило само (`docs/PLAYER.md` §4.3, этап 4c):
//! мастер-плейлист из вариантов качества одной серии.
//!
//! У kodik мастер-плейлиста нет — качества приходят отдельными манифестами.
//! Ядро собирает его из уже проксированных адресов и кладёт сюда, а прокси
//! отдаёт по номеру: `/<токен>/doc/<номер>`. Текст в адресе не передаётся,
//! и чужая страница не может подсунуть плееру свой плейлист.

use std::collections::BTreeMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// Сколько документов держать: по одному на размотку, полсотни хватает
/// на сессию с запасом — как кэш размоток в ядре.
const LIMIT: usize = 48;

#[derive(Debug, Default)]
pub struct Documents {
    next: AtomicU64,
    docs: RwLock<BTreeMap<u64, (String, &'static str)>>,
}

impl Documents {
    /// Кладёт документ и возвращает его номер. Старые вытесняются.
    pub fn put(&self, body: String, content_type: &'static str) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let mut docs = self.docs.write().unwrap_or_else(|p| p.into_inner());
        while docs.len() >= LIMIT {
            let Some(oldest) = docs.keys().next().copied() else {
                break;
            };
            docs.remove(&oldest);
        }
        docs.insert(id, (body, content_type));
        id
    }

    fn get(&self, id: u64) -> Option<(String, &'static str)> {
        self.docs
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(&id)
            .cloned()
    }
}

pub(crate) fn serve(documents: &Documents, method: &Method, id: u64) -> Response {
    let Some((body, content_type)) = documents.get(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let len = body.len();
    let body = if *method == Method::HEAD {
        Body::empty()
    } else {
        Body::from(body)
    };
    match Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
    {
        Ok(mut response) => {
            super::server::cors(response.headers_mut());
            response
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oldest_documents_are_evicted() {
        let docs = Documents::default();
        let first = docs.put("a".into(), "text/plain");
        for _ in 0..LIMIT {
            docs.put("b".into(), "text/plain");
        }
        assert!(docs.get(first).is_none());
        assert_eq!(docs.docs.read().unwrap().len(), LIMIT);
    }
}
