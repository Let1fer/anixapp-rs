//! Загрузка прямой ссылки частями по Range.
//!
//! Сети не требует: файл раздаёт локальный сервер, поэтому тест гоняется обычным `cargo test`.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use anix_download::fetch::{self, Silent};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get;
use tokio::net::TcpListener;

/// Раздаёт заданное содержимое, честно отвечая на Range.
async fn serve(content: Arc<Vec<u8>>, accept_ranges: bool) -> url::Url {
    async fn handler(
        State((content, accept_ranges)): State<(Arc<Vec<u8>>, bool)>,
        headers: HeaderMap,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut out = HeaderMap::new();
        if accept_ranges {
            out.insert(header::ACCEPT_RANGES, "bytes".parse().unwrap());
        }
        out.insert(header::CONTENT_TYPE, "video/mp4".parse().unwrap());

        let range = headers
            .get(header::RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("bytes="))
            .and_then(|value| value.split_once('-'))
            .and_then(|(from, to)| Some((from.parse::<usize>().ok()?, to.parse::<usize>().ok()?)));

        match range.filter(|_| accept_ranges) {
            Some((from, to)) => {
                let end = to.min(content.len().saturating_sub(1));
                let slice = content[from..=end].to_vec();
                out.insert(
                    header::CONTENT_RANGE,
                    format!("bytes {from}-{end}/{}", content.len())
                        .parse()
                        .unwrap(),
                );
                (StatusCode::PARTIAL_CONTENT, out, slice)
            }
            None => {
                out.insert(
                    header::CONTENT_LENGTH,
                    content.len().to_string().parse().unwrap(),
                );
                (StatusCode::OK, out, content.as_ref().clone())
            }
        }
    }

    let app = Router::new()
        .route("/video.mp4", get(handler))
        .with_state((content, accept_ranges));
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url::Url::parse(&format!("http://127.0.0.1:{port}/video.mp4")).unwrap()
}

/// Содержимое, по которому видно перестановку частей.
fn content(size: usize) -> Arc<Vec<u8>> {
    Arc::new((0..size).map(|i| (i % 251) as u8).collect())
}

#[tokio::test]
async fn direct_file_is_downloaded_in_parts_and_assembled_in_order() {
    // Десять мегабайт при куске четыре — значит три части, и порядок важен.
    let expected = content(10 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), true).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    fetch::episode(&reqwest::Client::new(), &url, &output, &mut Silent)
        .await
        .expect("прямая ссылка качается");

    let got = std::fs::read(&output).unwrap();
    assert_eq!(got.len(), expected.len());
    assert_eq!(got, *expected, "части собраны не по порядку");
    assert!(
        !fetch::partial_path(&output).exists(),
        "остался незаконченный файл"
    );
}

#[tokio::test]
async fn server_without_range_support_is_downloaded_whole() {
    // Без Accept-Ranges делить нельзя: части приехали бы с начала файла.
    let expected = content(5 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), false).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    fetch::episode(&reqwest::Client::new(), &url, &output, &mut Silent)
        .await
        .expect("качается одним куском");

    assert_eq!(std::fs::read(&output).unwrap(), *expected);
}

#[tokio::test]
async fn small_file_needs_no_splitting() {
    let expected = content(1024);
    let url = serve(Arc::clone(&expected), true).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    fetch::episode(&reqwest::Client::new(), &url, &output, &mut Silent)
        .await
        .expect("качается целиком");

    assert_eq!(std::fs::read(&output).unwrap(), *expected);
}

/// Останавливает загрузку после заданного числа кусков — как пауза.
struct StopAfter {
    limit: usize,
    seen: usize,
}

impl fetch::Watcher for StopAfter {
    fn progress(&mut self, progress: fetch::Progress) {
        self.seen = progress.segments_done;
    }

    fn should_continue(&self) -> bool {
        self.seen < self.limit
    }
}

#[tokio::test]
async fn paused_direct_download_continues_from_where_it_stopped() {
    // Пять кусков; останавливаемся после двух и продолжаем.
    let expected = content(18 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), true).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    let mut stop = StopAfter { limit: 2, seen: 0 };
    let stopped = fetch::episode(&reqwest::Client::new(), &url, &output, &mut stop).await;
    assert!(
        matches!(stopped, Err(fetch::DownloadError::Cancelled)),
        "{stopped:?}"
    );
    let partial = fetch::partial_path(&output);
    assert_eq!(
        std::fs::metadata(&partial).unwrap().len(),
        8 * 1024 * 1024,
        "недописанное остаётся на диске целыми кусками"
    );

    // Вторая попытка начинает счёт не с нуля.
    struct First(Option<usize>);
    impl fetch::Watcher for First {
        fn progress(&mut self, progress: fetch::Progress) {
            self.0.get_or_insert(progress.segments_done);
        }
    }
    let mut first = First(None);
    fetch::episode(&reqwest::Client::new(), &url, &output, &mut first)
        .await
        .expect("докачивается");
    assert_eq!(first.0, Some(3), "первый докачанный кусок — третий");
    assert_eq!(std::fs::read(&output).unwrap(), *expected);
    assert!(!partial.exists());
}

#[tokio::test]
async fn paused_download_without_ranges_starts_over() {
    // Сервер не умеет Range: недописанное не продолжить — честно сначала.
    let expected = content(5 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), false).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    std::fs::write(fetch::partial_path(&output), vec![7u8; 4 * 1024 * 1024]).unwrap();

    fetch::episode(&reqwest::Client::new(), &url, &output, &mut Silent)
        .await
        .expect("качается сначала");
    assert_eq!(std::fs::read(&output).unwrap(), *expected);
}

fn variant(quality: u32) -> fetch::Variant {
    fetch::Variant {
        quality,
        source: "7/https://example/seria/1".into(),
    }
}

#[tokio::test]
async fn tail_of_another_quality_is_not_continued() {
    // Пауза в 1080, продолжение в 480: файлы разные, хвост первого под
    // второй не годится — иначе выйдет склейка двух файлов.
    let high = content(18 * 1024 * 1024);
    let low: Arc<Vec<u8>> = Arc::new((0..14 * 1024 * 1024).map(|i| (i % 241) as u8).collect());
    let high_url = serve(Arc::clone(&high), true).await;
    let low_url = serve(Arc::clone(&low), true).await;

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    let http = reqwest::Client::new();
    let mut stop = StopAfter { limit: 2, seen: 0 };
    let stopped = fetch::episode_as(&http, &high_url, &output, &variant(1080), &mut stop).await;
    assert!(matches!(stopped, Err(fetch::DownloadError::Cancelled)));
    let partial = fetch::partial_path(&output);
    assert_eq!(std::fs::metadata(&partial).unwrap().len(), 8 * 1024 * 1024);

    struct First(Option<usize>);
    impl fetch::Watcher for First {
        fn progress(&mut self, progress: fetch::Progress) {
            self.0.get_or_insert(progress.segments_done);
        }
    }
    let mut first = First(None);
    fetch::episode_as(&http, &low_url, &output, &variant(480), &mut first)
        .await
        .expect("качается с начала");
    assert_eq!(first.0, Some(1), "счёт с первого куска, а не с третьего");
    assert!(
        std::fs::read(&output).unwrap() == *low,
        "файл — целиком 480"
    );
    assert!(!partial.exists());
    let mut mark = partial.into_os_string();
    mark.push(".variant");
    assert!(
        !std::path::Path::new(&mark).exists(),
        "отпечаток убран вместе с хвостом"
    );
}

#[tokio::test]
async fn tail_of_the_same_size_but_another_source_is_not_continued() {
    // Размер совпал, вариант — нет (та же серия из другой озвучки).
    let expected = content(18 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), true).await;
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    let http = reqwest::Client::new();

    let mut stop = StopAfter { limit: 2, seen: 0 };
    let other = fetch::Variant {
        quality: 720,
        source: "8/https://example/seria/1".into(),
    };
    let _ = fetch::episode_as(&http, &url, &output, &other, &mut stop).await;
    // Подменяем хвост: продолжение склеило бы его с настоящим файлом.
    let partial = fetch::partial_path(&output);
    std::fs::write(&partial, vec![7u8; 8 * 1024 * 1024]).unwrap();

    fetch::episode_as(&http, &url, &output, &variant(720), &mut Silent)
        .await
        .expect("качается с начала");
    assert!(std::fs::read(&output).unwrap() == *expected);
}

#[tokio::test]
async fn tail_without_a_mark_is_not_continued() {
    // Недописанное от версии без отпечатка: чьё оно — неизвестно.
    let expected = content(18 * 1024 * 1024);
    let url = serve(Arc::clone(&expected), true).await;
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");
    std::fs::write(fetch::partial_path(&output), vec![7u8; 8 * 1024 * 1024]).unwrap();

    fetch::episode_as(
        &reqwest::Client::new(),
        &url,
        &output,
        &variant(720),
        &mut Silent,
    )
    .await
    .expect("качается с начала");
    assert!(std::fs::read(&output).unwrap() == *expected);
}
