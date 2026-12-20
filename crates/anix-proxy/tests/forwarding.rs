//! Интеграционные тесты форвардинга: прокси поднимается целиком, апстримом
//! выступает локальный эхо-сервер. Сети не требуют — гоняются обычным `cargo test`.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anix_proxy::{BROWSER_UA, HostRule, Proxy};
use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get;
use tokio::net::TcpListener;
use url::Url;

/// Правило для тестового апстрима: реальная таблица ключуется по доменам,
/// а он живёт на 127.0.0.1.
fn test_rules(host: &str) -> Option<HostRule> {
    if host == "127.0.0.1" {
        return Some(HostRule {
            referer: Some("https://kodikplayer.com/"),
            origin: Some("https://kodikplayer.com"),
            user_agent: Some(BROWSER_UA),
        });
    }
    None
}

/// Эхо-апстрим: `/echo` отдаёт полученные заголовки, `/payload` — тело с Range.
async fn spawn_upstream() -> Url {
    async fn echo(headers: HeaderMap) -> String {
        let mut lines: Vec<String> = headers
            .iter()
            .map(|(k, v)| format!("{k}: {}", v.to_str().unwrap_or("<binary>")))
            .collect();
        lines.sort();
        lines.join("\n")
    }

    async fn payload(req: Request) -> (StatusCode, HeaderMap, String) {
        let mut out = HeaderMap::new();
        out.insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
        out.insert(header::CONTENT_TYPE, "video/mp2t".parse().unwrap());
        match req.headers().get(header::RANGE) {
            Some(range) => {
                out.insert(
                    header::CONTENT_RANGE,
                    format!("bytes 0-3/16 for {}", range.to_str().unwrap_or("?"))
                        .parse()
                        .unwrap(),
                );
                (StatusCode::PARTIAL_CONTENT, out, "part".into())
            }
            None => (StatusCode::OK, out, "whole".into()),
        }
    }

    /// Отдаёт 503 на первые два обращения и 200 на третье — так ведут себя
    /// грани CDN kodik.
    async fn flaky(
        axum::extract::State(hits): axum::extract::State<Arc<AtomicU32>>,
    ) -> (StatusCode, String) {
        let n = hits.fetch_add(1, Ordering::SeqCst) + 1;
        if n < 3 {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                format!("грань упала ({n})"),
            )
        } else {
            (StatusCode::OK, format!("получилось с попытки {n}"))
        }
    }

    let app = Router::new()
        .route("/echo", get(echo))
        .route("/payload", get(payload))
        .route("/flaky", get(flaky).with_state(Arc::new(AtomicU32::new(0))));
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap()
}

#[tokio::test]
async fn substitutes_referer_origin_and_user_agent() {
    let upstream = spawn_upstream().await;
    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();

    let target = upstream.join("echo").unwrap();
    let body = reqwest::Client::new()
        // UA вебвью — прокси должен его перебить, а не дополнить.
        .get(proxy.url_for(&target))
        .header(header::USER_AGENT, "AnixApp-webview/0.1")
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();

    assert!(
        body.contains("referer: https://kodikplayer.com/"),
        "Referer не подставлен:\n{body}"
    );
    assert!(
        body.contains("origin: https://kodikplayer.com"),
        "Origin не подставлен:\n{body}"
    );
    assert!(
        body.contains(&format!("user-agent: {BROWSER_UA}")),
        "UA не подменён:\n{body}"
    );
    assert!(
        !body.contains("AnixApp-webview"),
        "UA вебвью просочился в апстрим:\n{body}"
    );
}

#[tokio::test]
async fn passes_range_through_and_returns_206() {
    let upstream = spawn_upstream().await;
    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();

    let target = upstream.join("payload").unwrap();
    let res = reqwest::Client::new()
        .get(proxy.url_for(&target))
        .header(header::RANGE, "bytes=0-3")
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        res.headers().get(header::ACCEPT_RANGES).unwrap(),
        "bytes",
        "Accept-Ranges должен доходить до плеера"
    );
    let content_range = res
        .headers()
        .get(header::CONTENT_RANGE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        content_range.contains("for bytes=0-3"),
        "Range не доехал до апстрима: {content_range}"
    );
    assert_eq!(res.text().await.unwrap(), "part");
}

#[tokio::test]
async fn exposes_cors_for_webview_origin() {
    let upstream = spawn_upstream().await;
    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();

    let res = reqwest::Client::new()
        .get(proxy.url_for(&upstream.join("payload").unwrap()))
        .send()
        .await
        .unwrap();

    // Без этого hls.js из tauri://localhost не сможет читать ответ.
    assert_eq!(
        res.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .unwrap(),
        "*"
    );
    let exposed = res
        .headers()
        .get(header::ACCESS_CONTROL_EXPOSE_HEADERS)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(exposed.contains("content-range"), "получено: {exposed}");
}

#[tokio::test]
async fn rejects_wrong_session_token() {
    let upstream = spawn_upstream().await;
    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();

    let legit = proxy.url_for(&upstream.join("echo").unwrap());
    let forged = legit.replace(
        legit.split('/').nth(3).unwrap(),
        "00000000000000000000000000000000",
    );

    let res = reqwest::get(forged).await.unwrap();
    assert_eq!(
        res.status(),
        StatusCode::FORBIDDEN,
        "чужая страница не должна получать прокси с подменой Referer (ADR-005)"
    );
}

#[tokio::test]
async fn retries_past_a_flaky_cdn_edge() {
    let upstream = spawn_upstream().await;
    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();

    let res = reqwest::get(proxy.url_for(&upstream.join("flaky").unwrap()))
        .await
        .unwrap();

    assert_eq!(
        res.status(),
        StatusCode::OK,
        "прокси должен пережить две сбойные грани подряд"
    );
    assert_eq!(res.text().await.unwrap(), "получилось с попытки 3");
}

#[tokio::test]
async fn gives_up_after_the_retry_budget() {
    async fn always_down() -> StatusCode {
        StatusCode::BAD_GATEWAY
    }
    let app = Router::new().route("/down", get(always_down));
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let proxy = Proxy::start_with_rules(test_rules).await.unwrap();
    let target = Url::parse(&format!("http://127.0.0.1:{port}/down")).unwrap();
    let res = reqwest::get(proxy.url_for(&target)).await.unwrap();

    // Наружу отдаём свой 502: апстрим недоступен, а не «плеер сделал что-то не так».
    assert_eq!(res.status(), StatusCode::BAD_GATEWAY);
}
