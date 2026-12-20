//! Постеры Anixart через прокси. Помечено `#[ignore]`: требует сети.
//!
//! Основной CDN (`s.anixmirai.com`) отвечает через раз — уходит в таймаут
//! на соединении, — а зеркало `mirror-s.anixmirai.com` отдаёт то же самое.
//! Прокси обязан это переживать, иначе на месте половины постеров остаются
//! тёмные прямоугольники.
//!
//! Запуск: `cargo test -p anix-proxy --test cdn_mirror -- --ignored --nocapture`

use anix_proxy::Proxy;
use url::Url;

/// Постер существующего релиза («Добро пожаловать в ад, Ирума! 4»).
const POSTER: &str = "https://s.anixmirai.com/posters/kBJRa56d5FFZbG1ES70mvY1NGzjgTz.jpg";

#[tokio::test]
#[ignore = "требует сети"]
async fn poster_arrives_even_when_the_main_cdn_is_down() {
    let proxy = Proxy::start().await.unwrap();
    let target = Url::parse(POSTER).unwrap();

    let response = reqwest::get(proxy.url_for(&target))
        .await
        .expect("запрос к прокси");
    assert!(
        response.status().is_success(),
        "прокси не достал постер: HTTP {}",
        response.status()
    );
    assert_eq!(
        response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("image/jpeg"),
    );

    let bytes = response.bytes().await.unwrap_or_else(|err| {
        // Тело может оборваться посреди передачи: прокси перебирает зеркала
        // только до начала стриминга, дальше откатываться некуда.
        panic!("тело оборвалось — CDN снова качает: {err}")
    });
    // JPEG начинается с FF D8 FF — проверяем, что это картинка, а не страница ошибки.
    assert!(
        bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "это не JPEG: первые байты {:02X?}",
        &bytes[..bytes.len().min(8)]
    );
    eprintln!("постер получен, {} байт", bytes.len());
}

#[tokio::test]
#[ignore = "требует сети"]
async fn base_url_lets_the_front_build_addresses_itself() {
    // Фронт подставляет адрес в `<img src>` синхронно, поэтому собирает его сам
    // из префикса. Проверяем, что собранное вручную совпадает с `url_for`.
    let proxy = Proxy::start().await.unwrap();
    let target = Url::parse(POSTER).unwrap();

    let base = proxy.base_url();
    let (scheme, rest) = POSTER.split_once("://").unwrap();
    let assembled = format!("{base}/{scheme}/{rest}");

    assert_eq!(assembled, proxy.url_for(&target));

    let response = reqwest::get(assembled).await.expect("запрос к прокси");
    assert!(response.status().is_success());
}
