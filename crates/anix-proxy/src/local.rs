//! Скачанные серии через прокси (`docs/PLAYER.md` §4.13, этап 4a).
//!
//! Адрес — `/<токен>/local/<id>`. Путь к файлу в адресе не бывает: вебвью
//! называет только номер, а какой файл за ним стоит, решает ядро, заранее
//! разрешив его в [`LocalFiles`]. Так страница с токеном не может попросить
//! у прокси произвольный файл с диска — только то, что ядро само решило
//! показать. Неизвестный номер — 404, без токена — 403, как и у сети.
//!
//! Range обязателен: без него `<video>` не ищет по файлу, а серия весит
//! сотни мегабайт — отдаём ровно запрошенный кусок и потоком.

use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::RwLock;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// Какие файлы прокси вправе отдать: номер → путь.
///
/// Заполняет ядро в момент, когда решило играть скачанное. Номера — его
/// собственные (номер записи в очереди загрузок), фронт их не выбирает.
#[derive(Debug, Default)]
pub struct LocalFiles {
    files: RwLock<HashMap<u64, PathBuf>>,
}

impl LocalFiles {
    /// Разрешает отдавать `path` под номером `id`.
    pub fn allow(&self, id: u64, path: PathBuf) {
        self.files
            .write()
            .unwrap_or_else(|poison| poison.into_inner())
            .insert(id, path);
    }

    /// Забирает разрешение: файл удалён или запись снята.
    pub fn revoke(&self, id: u64) {
        self.files
            .write()
            .unwrap_or_else(|poison| poison.into_inner())
            .remove(&id);
    }

    fn path(&self, id: u64) -> Option<PathBuf> {
        self.files
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(&id)
            .cloned()
    }
}

/// Запрошенный кусок файла: `[start, end]` включительно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub start: u64,
    pub end: u64,
}

/// Разбирает заголовок `Range` относительно длины файла.
///
/// `Ok(None)` — заголовка нет, отдаём целиком; `Err(())` — диапазон
/// невыполним (416). Поддерживается один диапазон: несколько через запятую
/// `<video>` не просит, а `multipart/byteranges` ему ни к чему.
pub(crate) fn parse_range(value: Option<&HeaderValue>, len: u64) -> Result<Option<Span>, ()> {
    let Some(value) = value else {
        return Ok(None);
    };
    let raw = value.to_str().map_err(|_| ())?.trim();
    let spec = raw.strip_prefix("bytes=").ok_or(())?;
    if spec.contains(',') || len == 0 {
        return Err(());
    }
    let (from, to) = spec.split_once('-').ok_or(())?;
    let (from, to) = (from.trim(), to.trim());
    let span = if from.is_empty() {
        // `bytes=-N` — последние N байт.
        let suffix: u64 = to.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        Span {
            start: len.saturating_sub(suffix),
            end: len - 1,
        }
    } else {
        let start: u64 = from.parse().map_err(|_| ())?;
        let end = if to.is_empty() {
            len - 1
        } else {
            to.parse::<u64>().map_err(|_| ())?.min(len - 1)
        };
        Span { start, end }
    };
    if span.start > span.end || span.start >= len {
        return Err(());
    }
    Ok(Some(span))
}

/// Отдаёт разрешённый файл (или его кусок).
pub(crate) async fn serve(
    files: &LocalFiles,
    method: &Method,
    id: u64,
    headers: &HeaderMap,
) -> Response {
    let Some(path) = files.path(id) else {
        tracing::warn!(id, "просьба о скачанном файле, которого ядро не разрешало");
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(error) => {
            tracing::warn!(id, %error, "скачанный файл не открылся");
            return StatusCode::NOT_FOUND.into_response();
        }
    };
    let len = match file.metadata().await {
        Ok(meta) => meta.len(),
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };

    let span = match parse_range(headers.get(header::RANGE), len) {
        Ok(span) => span,
        Err(()) => {
            let mut response = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
            if let Ok(value) = HeaderValue::from_str(&format!("bytes */{len}")) {
                response.headers_mut().insert(header::CONTENT_RANGE, value);
            }
            super::server::cors(response.headers_mut());
            return response;
        }
    };
    let (status, start, count) = match span {
        Some(span) => (
            StatusCode::PARTIAL_CONTENT,
            span.start,
            span.end - span.start + 1,
        ),
        None => (StatusCode::OK, 0, len),
    };

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type(&path))
        .header(header::CONTENT_LENGTH, count)
        .header(header::ACCEPT_RANGES, "bytes")
        // Адрес живёт одну сессию прокси; кэш вебвью тут только мешает.
        .header(header::CACHE_CONTROL, "no-store");
    if let Some(span) = span {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{len}", span.start, span.end),
        );
    }
    let body = if *method == Method::HEAD {
        Body::empty()
    } else {
        if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        Body::from_stream(tokio_util::io::ReaderStream::new(file.take(count)))
    };
    match builder.body(body) {
        Ok(mut response) => {
            super::server::cors(response.headers_mut());
            response
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn content_type(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("mp4" | "m4v") => "video/mp4",
        Some("ts") => "video/mp2t",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(raw: &str, len: u64) -> Result<Option<Span>, ()> {
        parse_range(Some(&HeaderValue::from_str(raw).unwrap()), len)
    }

    #[test]
    fn ranges_are_parsed_against_length() {
        assert_eq!(parse_range(None, 100), Ok(None));
        assert_eq!(range("bytes=0-", 100), Ok(Some(Span { start: 0, end: 99 })));
        assert_eq!(
            range("bytes=10-19", 100),
            Ok(Some(Span { start: 10, end: 19 }))
        );
        // Конец за файлом урезается до последнего байта.
        assert_eq!(
            range("bytes=90-500", 100),
            Ok(Some(Span { start: 90, end: 99 }))
        );
        assert_eq!(
            range("bytes=-10", 100),
            Ok(Some(Span { start: 90, end: 99 }))
        );
        assert_eq!(
            range("bytes=-500", 100),
            Ok(Some(Span { start: 0, end: 99 }))
        );
    }

    #[test]
    fn impossible_ranges_are_refused() {
        for raw in [
            "bytes=100-",
            "bytes=20-10",
            "bytes=0-1,5-6",
            "items=0-1",
            "bytes=-0",
            "bytes=a-b",
        ] {
            assert_eq!(range(raw, 100), Err(()), "{raw}");
        }
        assert_eq!(
            range("bytes=0-", 0),
            Err(()),
            "у пустого файла нечего отдавать"
        );
    }
}
