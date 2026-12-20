//! Подставной «CDN» для самопроверки плеера (`docs/PLAYER.md` §7.2, правка
//! ADR-016).
//!
//! Раздаёт с `127.0.0.1` заранее известный набор файлов — 60-секундный HLS
//! из `harness/fixtures/hls/` — и умеет ломаться по заказу: отказать на
//! N-м сегменте, на манифесте, на всём сразу, задержать сегменты. Плеер
//! получает его адреса **через обычный прокси**, так что проверяется
//! настоящий путь: токен, Range, CORS, повторы.
//!
//! Адреса подписаны, как у kodik: каждая выдача ([`Fixture::issue`]) даёт
//! свою «подпись» в пути (`/s7/720/index.m3u8`), и выданные ссылки можно
//! разом «протухнуть» ([`Fixture::expire_issued`]) — тогда они отвечают
//! 410, а свежая выдача работает. Так проверяется путь «ссылка истекла
//! посреди серии → размотать заново» (замер K2).
//!
//! Подменяется источник, а не мост. Поднимает его только отладочная сборка
//! под `ANIX_SMOKE`; этот модуль про это не знает — решает вызывающий.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use tokio::net::TcpListener;
use url::Url;

use crate::ProxyError;

/// Файл фикстуры: путь от корня и содержимое.
pub type FixtureFile = (&'static str, &'static [u8]);

/// Отказ на сегменте с номером `index` (по имени `segNN.ts`), `times` раз.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailSegment {
    pub index: u32,
    pub status: u16,
    pub times: u32,
}

/// Поломки по заказу. Всё выключено по умолчанию.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Faults {
    /// Отказ на конкретном сегменте.
    pub fail_segment: Option<FailSegment>,
    /// Код ответа на любой манифест.
    pub manifest_status: Option<u16>,
    /// Код ответа на всё — «ссылка протухла» или «CDN лёг».
    pub all_status: Option<u16>,
    /// Задержка каждого сегмента, мс.
    pub segment_delay_ms: u32,
}

struct Inner {
    files: &'static [FixtureFile],
    faults: Mutex<Faults>,
    /// Сколько сегментов отдано — чтобы самопроверка видела, что поток идёт.
    segments: AtomicU32,
    /// Сколько отказов выдано по заказу.
    failures: AtomicU32,
    /// Номер последней выданной подписи.
    issued: AtomicU32,
    /// Подписи с номером меньше этого протухли.
    expired_below: AtomicU32,
}

/// Работающий подставной CDN. Живёт, пока жив хендл.
pub struct Fixture {
    port: u16,
    inner: Arc<Inner>,
    task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for Fixture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fixture").field("port", &self.port).finish()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fixture {
    /// Поднимает раздачу на 127.0.0.1 со случайным портом.
    pub async fn start(files: &'static [FixtureFile]) -> Result<Self, ProxyError> {
        let inner = Arc::new(Inner {
            files,
            faults: Mutex::new(Faults::default()),
            segments: AtomicU32::new(0),
            failures: AtomicU32::new(0),
            issued: AtomicU32::new(0),
            expired_below: AtomicU32::new(0),
        });
        let app = Router::new().fallback(serve).with_state(Arc::clone(&inner));
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .await
            .map_err(ProxyError::Bind)?;
        let port = listener.local_addr().map_err(ProxyError::LocalAddr)?.port();
        let task = tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, app).await {
                tracing::error!(%err, "фикстура остановилась");
            }
        });
        tracing::info!(port, "фикстура видео запущена");
        Ok(Self { port, inner, task })
    }

    /// Новая подпись — как новая размотка у kodik.
    pub fn issue(&self) -> u32 {
        self.inner.issued.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Протухают все ссылки, выданные до этой минуты.
    pub fn expire_issued(&self) {
        let last = self.inner.issued.load(Ordering::Relaxed);
        self.inner.expired_below.store(last + 1, Ordering::Relaxed);
    }

    /// Адрес файла фикстуры под подписью — тот, что надо отдать прокси.
    pub fn url(&self, signature: u32, path: &str) -> Url {
        Url::parse(&format!(
            "http://127.0.0.1:{}/s{signature}/{}",
            self.port,
            path.trim_start_matches('/')
        ))
        .expect("адрес на 127.0.0.1 всегда разбирается")
    }

    /// Заменяет набор поломок целиком. Счётчики при этом обнуляются.
    pub fn set_faults(&self, faults: Faults) {
        if let Ok(mut slot) = self.inner.faults.lock() {
            *slot = faults;
        }
        self.inner.segments.store(0, Ordering::Relaxed);
        self.inner.failures.store(0, Ordering::Relaxed);
        self.inner.expired_below.store(0, Ordering::Relaxed);
    }

    /// Сколько сегментов отдано и сколько отказов выдано с последней смены
    /// поломок.
    pub fn stats(&self) -> (u32, u32) {
        (
            self.inner.segments.load(Ordering::Relaxed),
            self.inner.failures.load(Ordering::Relaxed),
        )
    }
}

/// Номер сегмента по имени `segNN.ts`.
fn segment_index(path: &str) -> Option<u32> {
    let name = path.rsplit('/').next()?;
    name.strip_prefix("seg")?.strip_suffix(".ts")?.parse().ok()
}

/// Решает, ломаться ли на этом запросе, и списывает одну попытку.
fn fault_for(inner: &Inner, path: &str) -> Option<u16> {
    let mut faults = inner.faults.lock().ok()?;
    if let Some(status) = faults.all_status {
        return Some(status);
    }
    if path.ends_with(".m3u8") {
        return faults.manifest_status;
    }
    let index = segment_index(path)?;
    let fail = faults.fail_segment.as_mut()?;
    if fail.index != index || fail.times == 0 {
        return None;
    }
    fail.times -= 1;
    Some(fail.status)
}

/// Отделяет подпись `s<N>/` от пути файла.
fn split_signature(path: &str) -> Option<(u32, &str)> {
    let (head, rest) = path.split_once('/')?;
    Some((head.strip_prefix('s')?.parse().ok()?, rest))
}

async fn serve(
    axum::extract::State(inner): axum::extract::State<Arc<Inner>>,
    uri: Uri,
) -> Response {
    let Some((signature, path)) = split_signature(uri.path().trim_start_matches('/')) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let expired = signature < inner.expired_below.load(Ordering::Relaxed);
    let fault = if expired {
        Some(410)
    } else {
        fault_for(&inner, path)
    };
    if let Some(status) = fault {
        inner.failures.fetch_add(1, Ordering::Relaxed);
        tracing::info!(path, status, "фикстура: отказ по заказу");
        let mut response = StatusCode::from_u16(status)
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
            .into_response();
        // 404 и 410 кэшируются эвристически: без запрета вебвью запомнил бы
        // отказ, и поломка пережила бы свою отмену.
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return response;
    }
    let Some((_, body)) = inner.files.iter().find(|(name, _)| *name == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let manifest = path.ends_with(".m3u8");
    if !manifest {
        let delay = inner
            .faults
            .lock()
            .map(|faults| faults.segment_delay_ms)
            .unwrap_or(0);
        if delay > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(u64::from(delay))).await;
        }
        inner.segments.fetch_add(1, Ordering::Relaxed);
    }
    let kind = if manifest {
        "application/vnd.apple.mpegurl"
    } else {
        "video/mp2t"
    };
    let mut response = Response::new(Body::from(*body));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(body.len()));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    static FILES: &[FixtureFile] = &[
        ("720/index.m3u8", b"#EXTM3U\nseg00.ts\nseg01.ts\n"),
        ("720/seg00.ts", b"zero"),
        ("720/seg01.ts", b"one"),
    ];

    async fn get(fixture: &Fixture, path: &str) -> (u16, Vec<u8>) {
        get_signed(fixture, 1, path).await
    }

    async fn get_signed(fixture: &Fixture, signature: u32, path: &str) -> (u16, Vec<u8>) {
        let response = reqwest::get(fixture.url(signature, path)).await.unwrap();
        let status = response.status().as_u16();
        (status, response.bytes().await.unwrap().to_vec())
    }

    #[test]
    fn segment_index_is_read_from_name() {
        assert_eq!(segment_index("720/seg07.ts"), Some(7));
        assert_eq!(segment_index("720/index.m3u8"), None);
        assert_eq!(segment_index("720/other.ts"), None);
    }

    #[tokio::test]
    async fn serves_files_and_fails_on_demand() {
        let fixture = Fixture::start(FILES).await.unwrap();
        assert_eq!(get(&fixture, "720/seg00.ts").await, (200, b"zero".to_vec()));
        assert_eq!(get(&fixture, "720/nothing.ts").await.0, 404);

        fixture.set_faults(Faults {
            fail_segment: Some(FailSegment {
                index: 1,
                status: 404,
                times: 2,
            }),
            ..Faults::default()
        });
        assert_eq!(get(&fixture, "720/seg01.ts").await.0, 404);
        assert_eq!(get(&fixture, "720/seg01.ts").await.0, 404);
        assert_eq!(
            get(&fixture, "720/seg01.ts").await.0,
            200,
            "попытки кончились"
        );
        assert_eq!(get(&fixture, "720/seg00.ts").await.0, 200, "чужой сегмент");
        assert_eq!(fixture.stats(), (2, 2));

        fixture.set_faults(Faults {
            manifest_status: Some(403),
            ..Faults::default()
        });
        assert_eq!(get(&fixture, "720/index.m3u8").await.0, 403);
        assert_eq!(get(&fixture, "720/seg00.ts").await.0, 200);

        fixture.set_faults(Faults {
            all_status: Some(410),
            ..Faults::default()
        });
        assert_eq!(get(&fixture, "720/seg00.ts").await.0, 410);
    }

    #[tokio::test]
    async fn issued_links_expire_and_fresh_ones_work() {
        let fixture = Fixture::start(FILES).await.unwrap();
        let old = fixture.issue();
        assert_eq!(get_signed(&fixture, old, "720/seg00.ts").await.0, 200);
        fixture.expire_issued();
        assert_eq!(get_signed(&fixture, old, "720/seg00.ts").await.0, 410);
        let fresh = fixture.issue();
        assert_eq!(get_signed(&fixture, fresh, "720/seg00.ts").await.0, 200);
        assert!(
            split_signature("720/seg00.ts").is_none(),
            "без подписи — не наш адрес"
        );
    }
}
