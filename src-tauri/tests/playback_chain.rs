//! Сквозная проверка цепочки, которую видит пользователь: поиск релиза →
//! озвучки → источник → серии → проксированная ссылка, которую можно скачать.
//!
//! Помечено `#[ignore]`: требует сети. Вебвью здесь не участвует — что `hls.js`
//! играет проксированный манифест, проверено спайком фазы 0.2.
//!
//! Запуск: `cargo test -p anixapp --test playback_chain -- --ignored --nocapture`

use anix_api::SearchBy;
use anixapp_lib::bridge::playback;
use anixapp_lib::state::App;

/// Собирает состояние на временном конфиге и хранилище в памяти:
/// трогать настоящие настройки и связку ключей тест не должен.
async fn app(dir: &tempfile::TempDir) -> App {
    App::start(
        dir.path().join("settings.json"),
        Box::new(anix_config::MemoryStore::new()),
        dir.path().join("Загрузки"),
        // Кэш картинок тесту не нужен: за постерами он не ходит.
        None,
    )
    .await
    .expect("состояние поднимается")
}

#[tokio::test]
#[ignore = "требует сети"]
async fn search_to_playable_url() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(&dir).await;

    // Поиск.
    let found = app
        .api()
        .await
        .search_releases("наруто", SearchBy::Title, 0)
        .await
        .expect("поиск");
    let release = found.content.first().expect("выдача не пуста").clone();
    eprintln!("релиз: {} (#{})", release.display_title(), release.id);

    // Озвучки и источник Kodik — приоритет по цели задачи.
    let voiceovers = app
        .api()
        .await
        .voiceovers(release.id)
        .await
        .expect("озвучки");
    let mut chosen = None;
    for voiceover in &voiceovers {
        let sources = app
            .api()
            .await
            .sources(release.id, voiceover.id)
            .await
            .expect("источники");
        if let Some(kodik) = sources
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case("kodik"))
        {
            chosen = Some((voiceover.id, kodik.id));
            break;
        }
    }
    let (voiceover_id, source_id) = chosen.expect("хоть у одной озвучки есть Kodik");

    let episodes = app
        .api()
        .await
        .episodes(release.id, voiceover_id, source_id)
        .await
        .expect("серии");
    let embed = episodes
        .first()
        .and_then(|e| e.url.as_deref())
        .expect("у первой серии есть ссылка");

    // Размотка и проксирование.
    let playback = playback::prepare(&app, embed, None)
        .await
        .expect("подготовка воспроизведения");

    assert!(!playback.variants.is_empty(), "нет ни одного качества");
    assert!(
        playback.url.starts_with("http://127.0.0.1:"),
        "наружу должна уходить только проксированная ссылка, получено {}",
        playback.url
    );
    for variant in &playback.variants {
        assert!(
            variant.url.starts_with("http://127.0.0.1:"),
            "вариант {}p не проксирован: {}",
            variant.quality,
            variant.url
        );
    }
    eprintln!(
        "выбрано {}p из {:?}",
        playback.quality,
        playback
            .variants
            .iter()
            .map(|v| v.quality)
            .collect::<Vec<_>>()
    );

    // Ссылка действительно играбельна.
    let body = reqwest::get(&playback.url)
        .await
        .expect("запрос к прокси")
        .error_for_status()
        .expect("прокси отдал ошибку")
        .text()
        .await
        .expect("тело");
    assert!(
        body.starts_with("#EXTM3U"),
        "это не манифест HLS: {}",
        &body[..body.len().min(120)]
    );
    eprintln!("манифест получен, {} байт", body.len());
}

#[tokio::test]
#[ignore = "требует сети"]
async fn empty_embed_is_rejected_before_any_request() {
    let dir = tempfile::tempdir().unwrap();
    let app = app(&dir).await;
    let err = playback::prepare(&app, "   ", None).await.unwrap_err();
    assert_eq!(
        serde_json::to_value(&err).unwrap()["kind"],
        "bad_input",
        "пустая ссылка — ошибка ввода, а не сети"
    );
}
