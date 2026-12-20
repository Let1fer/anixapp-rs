//! Скачанные серии через прокси (этап 4a, `docs/PLAYER.md` §7.4): Range,
//! отказ без токена, отказ по номеру, который ядро не разрешало.

use anix_proxy::Proxy;
use reqwest::StatusCode;
use reqwest::header;

/// Прокси с одним разрешённым файлом: байты 0..=255 по кругу, 10 000 штук.
async fn proxy_with_file() -> (Proxy, tempfile::TempDir, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("07 серия.mp4");
    let bytes: Vec<u8> = (0..10_000u32).map(|i| (i % 256) as u8).collect();
    std::fs::write(&path, &bytes).unwrap();
    let proxy = Proxy::start().await.unwrap();
    proxy.local_files().allow(7, path);
    (proxy, dir, bytes)
}

#[tokio::test]
async fn whole_file_and_ranges_are_served() {
    let (proxy, _dir, bytes) = proxy_with_file().await;
    let client = reqwest::Client::new();
    let url = proxy.local_url(7);

    let whole = client.get(&url).send().await.unwrap();
    assert_eq!(whole.status(), StatusCode::OK);
    assert_eq!(whole.headers()[header::CONTENT_TYPE], "video/mp4");
    assert_eq!(whole.headers()[header::ACCEPT_RANGES], "bytes");
    assert_eq!(whole.bytes().await.unwrap().as_ref(), bytes.as_slice());

    let part = client
        .get(&url)
        .header(header::RANGE, "bytes=1000-1099")
        .send()
        .await
        .unwrap();
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        part.headers()[header::CONTENT_RANGE],
        "bytes 1000-1099/10000"
    );
    assert_eq!(part.bytes().await.unwrap().as_ref(), &bytes[1000..1100]);

    // Хвост открытым диапазоном — так `<video>` ищет по файлу.
    let tail = client
        .get(&url)
        .header(header::RANGE, "bytes=9990-")
        .send()
        .await
        .unwrap();
    assert_eq!(tail.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(tail.bytes().await.unwrap().as_ref(), &bytes[9990..]);

    let beyond = client
        .get(&url)
        .header(header::RANGE, "bytes=20000-")
        .send()
        .await
        .unwrap();
    assert_eq!(beyond.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(beyond.headers()[header::CONTENT_RANGE], "bytes */10000");
}

#[tokio::test]
async fn foreign_token_is_refused() {
    let (proxy, _dir, _) = proxy_with_file().await;
    let forged = format!(
        "http://127.0.0.1:{}/{}/local/7",
        proxy.port(),
        "0".repeat(32)
    );
    let response = reqwest::get(forged).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn ids_the_core_did_not_allow_are_not_found() {
    let (proxy, _dir, _) = proxy_with_file().await;
    let response = reqwest::get(proxy.local_url(8)).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Разрешение снято — файл больше не отдаётся, хотя на диске он есть.
    proxy.local_files().revoke(7);
    let response = reqwest::get(proxy.local_url(7)).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Путь вместо номера не разбирается как скачанный файл.
    let sneaky = proxy
        .local_url(7)
        .replace("/local/7", "/local/..%2F..%2Fetc%2Fpasswd");
    let response = reqwest::get(sneaky).await.unwrap();
    assert!(!response.status().is_success(), "{}", response.status());
}

#[tokio::test]
async fn core_documents_are_served_by_number_only() {
    let proxy = Proxy::start().await.unwrap();
    let url = proxy.document_url("#EXTM3U\n".into(), "application/vnd.apple.mpegurl");
    let response = reqwest::get(&url).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/vnd.apple.mpegurl"
    );
    assert_eq!(response.text().await.unwrap(), "#EXTM3U\n");

    let forged = url.replace(
        &format!("/{}/", url.split('/').nth(3).unwrap()),
        &format!("/{}/", "0".repeat(32)),
    );
    assert_eq!(
        reqwest::get(forged).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let unknown = url.rsplit_once('/').unwrap().0.to_owned() + "/999";
    assert_eq!(
        reqwest::get(unknown).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn image_cache_is_measured_and_cleared() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("images");
    let proxy = Proxy::start_with_cache(cache.clone()).await.unwrap();
    assert_eq!(proxy.image_cache_usage(), (0, 0));
    std::fs::write(cache.join("a-240.jpg"), vec![0u8; 1000]).unwrap();
    std::fs::write(cache.join("b-480.jpg"), vec![0u8; 500]).unwrap();
    assert_eq!(proxy.image_cache_usage(), (1500, 2));
    assert_eq!(proxy.clear_image_cache(), 1500);
    assert_eq!(proxy.image_cache_usage(), (0, 0));
    assert!(
        cache.is_dir(),
        "каталог остаётся — прокси пишет в него дальше"
    );
}
