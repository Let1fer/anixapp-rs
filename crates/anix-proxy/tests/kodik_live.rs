//! Сетевой тест против живого CDN Kodik. Помечен `#[ignore]`: зависит от сети
//! и от временной ссылки, в обычном `cargo test` не гоняется.
//!
//! Запуск: `cargo test -p anix-proxy --test kodik_live -- --ignored --nocapture`

use anix_proxy::Proxy;
use url::Url;

/// Манифест, размотанный из
/// `https://kodikplayer.com/seria/764194/3b95094dd9f40b03a4a5e2fb5bc14b12/720p`.
/// Ограничен по времени (`:2026090510`) — при 403/404 надо перевыпустить.
const MANIFEST: &str = "https://cloud.solodcdn.com/useruploads/\
d08f009c-d45b-40f3-8319-1d0a1285c1a3/7cf914a91ee67782102ce14ae78b5e34:2026090510/\
720.mp4:hls:manifest.m3u8";

#[tokio::test]
#[ignore = "требует сети и живой ссылки kodik"]
async fn fetches_real_kodik_manifest_through_proxy() {
    let proxy = Proxy::start().await.unwrap();
    let target = Url::parse(MANIFEST).unwrap();

    // Ровно одна попытка снаружи: перебор нестабильных граней — обязанность прокси,
    // и тест проверяет именно её.
    let res = reqwest::get(proxy.url_for(&target)).await.unwrap();
    assert!(
        res.status().is_success(),
        "прокси не справился с гранями CDN: HTTP {}",
        res.status()
    );

    let body = res.text().await.unwrap();
    assert!(
        body.starts_with("#EXTM3U"),
        "это не манифест HLS:\n{}",
        &body[..body.len().min(200)]
    );
    // Относительные сегменты — то, на что рассчитан путь прокси.
    assert!(
        body.contains(":hls:seg-1-"),
        "в манифесте нет сегментов:\n{body}"
    );
    eprintln!("манифест получен, {} байт", body.len());
}
