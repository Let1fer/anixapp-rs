//! Фикстура видео для самопроверки плеера (`docs/PLAYER.md` §7.2).
//!
//! Включает её только самопроверка командой `player_fixture` — и только в
//! отладочной сборке под `ANIX_SMOKE=1`. Пока она включена, размотка любой
//! серии отдаёт 60-секундный HLS из `harness/fixtures/hls/`, раздаваемый
//! подставным «CDN» на `127.0.0.1`; дальше поток идёт обычным путём прокси.
//! Подменяется источник, а не мост (правка ADR-016).

use std::sync::atomic::{AtomicBool, Ordering};

use anix_proxy::fixture::{FailSegment, Faults, Fixture};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

/// Файлы фикстуры. В релизе их нет: 1,8 МБ видео пользователю ни к чему.
#[cfg(debug_assertions)]
macro_rules! fixture_files {
    ($($quality:literal),*) => {
        &[
            $(
                (concat!($quality, "/index.m3u8"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/index.m3u8"))),
                (concat!($quality, "/seg00.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg00.ts"))),
                (concat!($quality, "/seg01.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg01.ts"))),
                (concat!($quality, "/seg02.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg02.ts"))),
                (concat!($quality, "/seg03.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg03.ts"))),
                (concat!($quality, "/seg04.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg04.ts"))),
                (concat!($quality, "/seg05.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg05.ts"))),
                (concat!($quality, "/seg06.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg06.ts"))),
                (concat!($quality, "/seg07.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg07.ts"))),
                (concat!($quality, "/seg08.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg08.ts"))),
                (concat!($quality, "/seg09.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg09.ts"))),
                (concat!($quality, "/seg10.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg10.ts"))),
                (concat!($quality, "/seg11.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg11.ts"))),
                (concat!($quality, "/seg12.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg12.ts"))),
                (concat!($quality, "/seg13.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg13.ts"))),
                (concat!($quality, "/seg14.ts"), include_bytes!(concat!("../../harness/fixtures/hls/", $quality, "/seg14.ts"))),
            )*
        ]
    };
}

#[cfg(debug_assertions)]
static FILES: &[anix_proxy::fixture::FixtureFile] = fixture_files!("720", "360");
#[cfg(not(debug_assertions))]
static FILES: &[anix_proxy::fixture::FixtureFile] = &[];

/// Метки фикстуры: опенинг 5–20 с, эндинг 45–58 с — эндинг в конце серии.
const OPENING: (f64, f64) = (5.0, 20.0);
const ENDING: (f64, f64) = (45.0, 58.0);

static ENABLED: AtomicBool = AtomicBool::new(false);
static SERVER: OnceCell<Fixture> = OnceCell::const_new();

/// Можно ли вообще включать фикстуру: отладочная сборка и самопроверка.
pub fn allowed() -> bool {
    cfg!(debug_assertions) && crate::smoke_mode()
}

/// Включена ли подмена размотки.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Что заказывает самопроверка. Все поля необязательны.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FixtureOrder {
    /// Включить подмену размотки.
    pub on: bool,
    /// Отказ на сегменте: номер, код, сколько раз.
    pub fail_segment: Option<(u32, u16, u32)>,
    pub manifest_status: Option<u16>,
    pub all_status: Option<u16>,
    pub segment_delay_ms: u32,
    /// Задержка размотки, мс — для гонки «следующий клик раньше ответа».
    pub prepare_delay_ms: u32,
    /// Протухнуть все выданные ссылки: они ответят 410, а свежая размотка
    /// даст рабочую — как истёкшая подпись kodik (замер K2).
    pub expire: bool,
    /// «Скачать» фикстуру как эту серию — настоящим загрузчиком и сборкой
    /// в MP4, во временный каталог, мимо очереди пользователя (этап 4a).
    pub download: Option<FixtureDownload>,
    /// Забыть скачанную фикстуру и удалить её файл.
    pub forget_download: bool,
    /// Серия без меток опенинга и эндинга — для перемотки «вперёд на N»
    /// и отсутствия плашки (`docs/archive/PLAYER-UX.md`, 1.3).
    pub no_marks: bool,
}

/// За какую серию выдать скачанную фикстуру.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FixtureDownload {
    pub embed_url: String,
    pub release_id: i64,
    pub source_id: i64,
    pub voiceover_id: i64,
    pub position: i32,
    pub title: String,
}

/// Что фикстура успела отдать.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureStats {
    pub on: bool,
    pub segments: u32,
    pub failures: u32,
}

static PREPARE_DELAY_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static NO_MARKS: AtomicBool = AtomicBool::new(false);

/// Применяет заказ самопроверки.
pub async fn order(order: FixtureOrder) -> Result<FixtureStats, String> {
    if !allowed() {
        return Err("фикстура видео есть только у самопроверки в отладочной сборке".into());
    }
    let server = server().await?;
    // До поломок: загрузке нужна живая фикстура, а проверка «без сети»
    // ломает её следующим же шагом.
    if order.forget_download {
        forget();
    }
    if let Some(episode) = order.download.clone() {
        download(server, episode).await?;
    }
    server.set_faults(Faults {
        fail_segment: order
            .fail_segment
            .map(|(index, status, times)| FailSegment {
                index,
                status,
                times,
            }),
        manifest_status: order.manifest_status,
        all_status: order.all_status,
        segment_delay_ms: order.segment_delay_ms,
    });
    if order.expire {
        server.expire_issued();
    }
    PREPARE_DELAY_MS.store(order.prepare_delay_ms, Ordering::Relaxed);
    NO_MARKS.store(order.no_marks, Ordering::Relaxed);
    ENABLED.store(order.on, Ordering::Relaxed);
    log::info!("фикстура видео: {order:?}");
    Ok(stats().await)
}

/// Счётчики фикстуры.
pub async fn stats() -> FixtureStats {
    let (segments, failures) = SERVER.get().map(Fixture::stats).unwrap_or((0, 0));
    FixtureStats {
        on: enabled(),
        segments,
        failures,
    }
}

/// Скачанная фикстура: за какую серию она выдана и где лежит.
static DOWNLOADED: std::sync::Mutex<Option<(FixtureDownload, std::path::PathBuf)>> =
    std::sync::Mutex::new(None);

/// Номер скачанной фикстуры для прокси. Номера очереди начинаются с 1 и
/// растут по одному — до этого им не дорасти.
const DOWNLOADED_ID: u64 = u64::MAX - 1;

fn forget() {
    let previous = DOWNLOADED.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some((_, path)) = previous {
        let _ = std::fs::remove_file(path);
    }
}

/// Качает фикстуру тем же загрузчиком, что и настоящие серии
/// (`anix-download`: разбор плейлиста, сегменты, сборка TS → MP4).
async fn download(server: &Fixture, episode: FixtureDownload) -> Result<(), String> {
    forget();
    let dir = std::env::temp_dir().join("anix-smoke");
    std::fs::create_dir_all(&dir).map_err(|e| format!("каталог фикстуры: {e}"))?;
    let path = dir.join("fixture.mp4");
    let manifest = server.url(server.issue(), "720/index.m3u8");
    anix_download::fetch::episode(
        &reqwest::Client::new(),
        &manifest,
        &path,
        &mut anix_download::fetch::Silent,
    )
    .await
    .map_err(|e| format!("фикстура не скачалась: {e}"))?;
    log::info!(
        "фикстура скачана: {} байт",
        std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
    );
    *DOWNLOADED.lock().unwrap_or_else(|p| p.into_inner()) = Some((episode, path));
    Ok(())
}

/// Скачанная фикстура для этого эмбеда — только под самопроверкой.
pub fn downloaded(
    embed: &str,
) -> Option<(u64, std::path::PathBuf, Option<anix_download::queue::Meta>)> {
    let (episode, path) = downloaded_file()?;
    (episode.embed_url == embed && path.is_file()).then(|| {
        let meta = anix_download::queue::Meta {
            quality: 720,
            opening: Some(OPENING),
            ending: Some(ENDING),
        };
        (DOWNLOADED_ID, path, Some(meta))
    })
}

/// Скачанная фикстура для библиотеки: за какую серию она и где лежит.
pub fn downloaded_file() -> Option<(FixtureDownload, std::path::PathBuf)> {
    if !allowed() {
        return None;
    }
    DOWNLOADED.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

async fn server() -> Result<&'static Fixture, String> {
    SERVER
        .get_or_try_init(|| async { Fixture::start(FILES).await.map_err(|e| e.to_string()) })
        .await
}

/// Размотка фикстурной серии: те же поля, что у настоящей.
pub async fn playable() -> Result<anix_resolve::Playable, String> {
    let delay = PREPARE_DELAY_MS.load(Ordering::Relaxed);
    if delay > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(u64::from(delay))).await;
    }
    let server = server().await?;
    // Каждая размотка — новая подпись, как у kodik.
    let signature = server.issue();
    let range = |(start, end): (f64, f64)| anix_resolve::skip::Range { start, end };
    Ok(anix_resolve::Playable {
        variants: [720, 360]
            .into_iter()
            .map(|quality| anix_resolve::Variant {
                quality,
                url: server.url(signature, &format!("{quality}/index.m3u8")),
            })
            .collect(),
        skip: (!NO_MARKS.load(Ordering::Relaxed)).then(|| anix_resolve::SkipMarks {
            opening: Some(range(OPENING)),
            ending: Some(range(ENDING)),
        }),
    })
}
