//! Сквозной тест: от идентификатора релиза до играбельного манифеста.
//! Помечен `#[ignore]`: требует сети.
//!
//! Запуск: `cargo test -p anix-resolve --test live -- --ignored --nocapture`

use anix_api::Client;

const RELEASE_ID: i64 = 17052;

#[tokio::test]
#[ignore = "требует сети"]
async fn release_id_to_playable_manifest() {
    let api = Client::new().unwrap();
    let http = reqwest::Client::new();

    // API: релиз -> озвучки -> источник Kodik -> первая серия.
    let voiceovers = api.voiceovers(RELEASE_ID).await.expect("озвучки");
    let voiceover = voiceovers.first().expect("есть хотя бы одна озвучка");
    let sources = api
        .sources(RELEASE_ID, voiceover.id)
        .await
        .expect("источники");
    let kodik = sources
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("kodik"))
        .expect("есть источник Kodik");
    let episodes = api
        .episodes(RELEASE_ID, voiceover.id, kodik.id)
        .await
        .expect("серии");
    let embed = episodes[0].url.as_deref().expect("у серии есть ссылка");

    // Резолвер: страница плеера -> прямые ссылки.
    let playable = anix_resolve::resolve(&http, embed).await.expect("размотка");
    assert!(!playable.variants.is_empty());

    let best = playable.best().expect("есть хотя бы одно качество");
    eprintln!(
        "{} качеств, лучшее {}p: {}",
        playable.variants.len(),
        best.quality,
        best.url
    );
    assert!(best.quality >= 360, "подозрительное качество: {best:?}");
    assert!(
        best.url.path().contains(":hls:"),
        "ожидался HLS-манифест, получено {}",
        best.url
    );

    // Манифест действительно скачивается. Грани CDN нестабильны — ретраим,
    // это известное поведение solodcdn (см. docs/API.md).
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .unwrap();
    for attempt in 1..=6 {
        match client
            .get(best.url.clone())
            .header(reqwest::header::REFERER, anix_resolve::kodik::PLAYER_ORIGIN)
            .header(reqwest::header::USER_AGENT, anix_resolve::BROWSER_UA)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => {
                let body = res.text().await.unwrap();
                assert!(body.starts_with("#EXTM3U"), "не манифест: {body:.120}");
                eprintln!("попытка {attempt}: манифест получен, {} байт", body.len());
                return;
            }
            Ok(res) => eprintln!("попытка {attempt}: HTTP {}", res.status()),
            Err(err) => eprintln!("попытка {attempt}: {err}"),
        }
    }
    panic!("манифест не удалось скачать за 6 попыток");
}

#[tokio::test]
#[ignore = "требует сети"]
async fn libria_iframe_yields_direct_links() {
    let api = Client::new().unwrap();
    let http = reqwest::Client::new();

    let voiceovers = api.voiceovers(RELEASE_ID).await.expect("озвучки");
    let voiceover = voiceovers.first().expect("есть озвучка");
    let sources = api
        .sources(RELEASE_ID, voiceover.id)
        .await
        .expect("источники");
    let Some(libria) = sources
        .iter()
        .find(|s| s.name.to_lowercase().contains("libria"))
    else {
        eprintln!("у релиза нет источника Libria — пропускаем");
        return;
    };

    let episodes = api
        .episodes(RELEASE_ID, voiceover.id, libria.id)
        .await
        .expect("серии");
    let embed = episodes[0].url.as_deref().expect("у серии есть ссылка");
    assert!(embed.contains("libria"), "неожиданный хост: {embed}");

    let playable = anix_resolve::resolve(&http, embed).await.expect("размотка");
    eprintln!(
        "качества: {:?}",
        playable
            .variants
            .iter()
            .map(|v| v.quality)
            .collect::<Vec<_>>()
    );
    assert!(!playable.variants.is_empty());
    for variant in &playable.variants {
        assert!(
            variant.url.scheme() == "https",
            "ссылка должна быть абсолютной: {}",
            variant.url
        );
    }
}

#[tokio::test]
#[ignore = "требует сети"]
async fn kodik_video_kind_resolves_like_seria() {
    // Kodik отдаёт ссылки двух форм: /seria/ для сериалов и /video/ для
    // фильмов и одиночных серий. Разбор должен принимать обе.
    let http = reqwest::Client::new();
    let embed = "https://kodikplayer.com/video/91223/6bb2541005548a024282d03f7e5834ce/720p";

    let playable = anix_resolve::resolve(&http, embed).await.expect("размотка");
    assert!(!playable.variants.is_empty());
    assert!(
        playable.best().unwrap().url.path().contains(":hls:"),
        "ожидался HLS-манифест, получено {}",
        playable.best().unwrap().url
    );
    eprintln!(
        "качества: {:?}, метки: {:?}",
        playable
            .variants
            .iter()
            .map(|v| v.quality)
            .collect::<Vec<_>>(),
        playable.skip
    );
}
