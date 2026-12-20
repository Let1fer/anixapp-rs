//! Скачанная серия (этап 4a, `docs/PLAYER.md` §4.13): размотка в файл с диска
//! без единого сетевого запроса. Сети не требует.

use anix_download::queue::{Meta, Request, Status};
use anixapp_lib::bridge::playback;
use anixapp_lib::state::App;

async fn app(dir: &tempfile::TempDir) -> App {
    App::start(
        dir.path().join("settings.json"),
        Box::new(anix_config::MemoryStore::new()),
        dir.path().join("Загрузки"),
        None,
    )
    .await
    .expect("состояние поднимается")
}

#[tokio::test]
async fn downloaded_episode_plays_from_disk_through_the_proxy() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(&dir).await;
    // Адрес, который никуда не ведёт: если ядро пойдёт в сеть, тест упадёт.
    let embed = "https://kodik.invalid/seria/1/abc/720p";
    let id = app
        .queue()
        .enqueue(Request {
            release_id: 609,
            voiceover_id: 2,
            source_id: 7,
            position: 3,
            title: "Тест".into(),
            embed_url: embed.into(),
            voiceover: None,
            source: None,
            quality: None,
        })
        .unwrap();
    let path = app.queue().entries()[0].path.clone();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, vec![7u8; 4096]).unwrap();
    app.queue().set_status(id, Status::Done).unwrap();
    app.queue()
        .set_meta(
            id,
            Meta {
                quality: 720,
                opening: Some((5.0, 20.0)),
                ending: None,
            },
        )
        .unwrap();

    let played = playback::prepare(&app, embed, None)
        .await
        .expect("скачанное");
    assert!(played.local);
    assert_eq!(played.engines, vec!["native"], "MP4 играет родной путь");
    assert_eq!(played.quality, 720);
    let opening = played
        .skip
        .and_then(|skip| skip.opening)
        .expect("метки с загрузки");
    assert_eq!((opening.start, opening.end), (5.0, 20.0));
    assert!(
        played.url.starts_with("http://127.0.0.1:")
            && played.url.ends_with(&format!("/local/{id}")),
        "только через прокси и по номеру: {}",
        played.url
    );
    assert!(
        !played.url.contains("Загрузки"),
        "путь на диске во фронт не уходит"
    );

    let body = reqwest::get(&played.url).await.unwrap();
    assert_eq!(body.status(), 200);
    assert_eq!(body.bytes().await.unwrap().len(), 4096);

    // Файл удалили мимо приложения — серия снова сетевая, а прокси молчит.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(reqwest::get(&played.url).await.unwrap().status(), 404);
}
