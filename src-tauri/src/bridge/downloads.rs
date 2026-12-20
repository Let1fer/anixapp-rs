//! Команды загрузок с логикой: пауза, пакетная постановка из диалога
//! «Скачать серии», оценка размера и свободное место.
//!
//! Простые команды очереди (поставить одну, убрать, повторить) остались в
//! `bridge/mod.rs`. Здесь — то, что решает ядро: что считать уже скачанным,
//! сколько займёт загрузка, хватит ли места (ADR-002). Оценка и пороги —
//! в `anix_download::estimate`, свободное место — в `crate::disk`.

use std::sync::Arc;

use anix_download::estimate;
use anix_download::queue::{Entry, Request, Status};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use super::error::BridgeError;
use crate::downloads::EVENT;
use crate::state::App;

type Bridge<T> = Result<T, BridgeError>;

/// Ставит загрузку на паузу: идущая останавливается на ближайшем сегменте
/// и оставляет недокачанное на диске, ждущая просто перестаёт ждать.
#[tauri::command]
pub async fn pause_download(handle: AppHandle, app: State<'_, Arc<App>>, id: u64) -> Bridge<()> {
    pause(&app, id)?;
    let _ = handle.emit(EVENT, ());
    Ok(())
}

/// Возвращает загрузку с паузы в очередь: она продолжится с места
/// остановки, когда до неё дойдёт очередь.
#[tauri::command]
pub async fn resume_download(handle: AppHandle, app: State<'_, Arc<App>>, id: u64) -> Bridge<()> {
    resume(&app, id)?;
    let _ = handle.emit(EVENT, ());
    Ok(())
}

/// «Приостановить все».
#[tauri::command]
pub async fn pause_downloads(handle: AppHandle, app: State<'_, Arc<App>>) -> Bridge<()> {
    pause_all(&app)?;
    let _ = handle.emit(EVENT, ());
    Ok(())
}

/// «Продолжить все».
#[tauri::command]
pub async fn resume_downloads(handle: AppHandle, app: State<'_, Arc<App>>) -> Bridge<()> {
    resume_all(&app)?;
    let _ = handle.emit(EVENT, ());
    Ok(())
}

/// Пауза одной записи. Задачу идущей загрузки останавливает флаг — тот же,
/// что у отмены; что это пауза, а не отмена, рабочий процесс узнаёт по
/// состоянию записи (`downloads::run_one`).
///
/// Флаг ставится любой записи, ушедшей на паузу, а не только той, что
/// числилась «качается»: задача может идти и у ждущей — её вернули с паузы
/// раньше, чем задача заметила паузу. Раньше такую вторая пауза не
/// останавливала, и серия докачивалась под надписью «на паузе».
///
/// Состояние и флаг меняются под одним замком очереди — и здесь, и в
/// `resume`: порознь «Продолжить» между ними стирало флаг, который пауза
/// ещё не поставила.
pub fn pause(app: &App, id: u64) -> Bridge<()> {
    let mut queue = app.queue();
    let outcome = queue.pause(id);
    // Запись на паузе в памяти и тогда, когда очередь не записалась.
    if queue.status(id) == Some(&Status::Paused) {
        app.cancel(id);
    }
    outcome?;
    Ok(())
}

/// Снятие паузы с одной записи. Флаг остановки снимается только у той,
/// что и правда стояла на паузе: у идущей загрузки он чужой — это отмена.
pub fn resume(app: &App, id: u64) -> Bridge<()> {
    let mut queue = app.queue();
    if queue.status(id) == Some(&Status::Paused) {
        // До возврата в очередь: иначе рабочий процесс взял бы запись и
        // тут же увидел прежнюю просьбу остановиться.
        app.forget_cancellation(id);
    }
    queue.resume(id)?;
    Ok(())
}

/// «Приостановить все» — то же, что `pause`, для всех ждущих и идущих.
pub fn pause_all(app: &App) -> Bridge<()> {
    let mut queue = app.queue();
    let outcome = queue.pause_all();
    let paused: Vec<u64> = queue
        .entries()
        .iter()
        .filter(|entry| entry.status == Status::Paused)
        .map(|entry| entry.id)
        .collect();
    for id in paused {
        app.cancel(id);
    }
    outcome?;
    Ok(())
}

/// «Продолжить все» — то же, что `resume`, для всех стоящих на паузе.
pub fn resume_all(app: &App) -> Bridge<()> {
    let mut queue = app.queue();
    let paused: Vec<u64> = queue
        .entries()
        .iter()
        .filter(|entry| entry.status == Status::Paused)
        .map(|entry| entry.id)
        .collect();
    for id in paused {
        app.forget_cancellation(id);
    }
    queue.resume_all()?;
    Ok(())
}

/// Итог для шапки «Загрузок»: место на диске и сколько ещё нужно очереди.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DownloadsSummary {
    /// Свободно на диске каталога загрузок. `None` — система не ответила.
    pub free_bytes: Option<u64>,
    /// Оценка того, что осталось скачать ждущим и идущим загрузкам.
    pub queue_bytes_left: u64,
    /// Очереди не хватает места — шапка говорит об этом цветом ошибки.
    pub low_space: bool,
    /// Сколько не хватает (с запасом). Ноль, когда хватает.
    pub missing_bytes: u64,
}

#[tauri::command]
pub async fn downloads_summary(app: State<'_, Arc<App>>) -> Bridge<DownloadsSummary> {
    let preferred = app.store().await.settings().preferred_quality;
    let (root, entries) = {
        let queue = app.queue();
        (queue.root().to_path_buf(), queue.entries().to_vec())
    };
    Ok(summary(&entries, preferred, crate::disk::free_bytes(&root)))
}

/// Правило шапки — отдельно от диска и состояния, чтобы проверить тестом.
pub fn summary(entries: &[Entry], preferred: u32, free_bytes: Option<u64>) -> DownloadsSummary {
    let queue_bytes_left = estimate::queue_bytes_left(entries, preferred);
    let missing_bytes = estimate::shortfall(queue_bytes_left, free_bytes);
    DownloadsSummary {
        free_bytes,
        queue_bytes_left,
        low_space: missing_bytes > 0,
        missing_bytes,
    }
}

/// Серия, как её знает страница релиза: номер и ссылка на плеер.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlanEpisode {
    pub position: i32,
    #[serde(default)]
    pub embed_url: String,
}

/// Что скачает диалог «Скачать серии» при каждом выборе.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DownloadPlan {
    /// Сколько серий озвучки вообще можно скачать (со ссылкой).
    pub total: usize,
    /// Сколько из них уже скачано или стоит в очереди — в счёт не идут.
    pub present: usize,
    /// Номера серий для выбора «Все».
    pub all: Vec<i32>,
    /// Номера серий для выбора «Непросмотренные».
    pub unwatched: Vec<i32>,
    /// Качество из настроек плеера — с него диалог начинает выбор.
    pub preferred_quality: u32,
    pub free_bytes: Option<u64>,
}

/// Считает, какие серии скачает диалог. Сети не трогает — диалог
/// открывается сразу, качества и размеры приходят вторым вызовом
/// (`download_sizes`).
#[tauri::command]
pub async fn download_plan(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    episodes: Vec<PlanEpisode>,
    watched: Vec<i32>,
) -> Bridge<DownloadPlan> {
    let preferred_quality = app.store().await.settings().preferred_quality;
    let (root, entries) = {
        let queue = app.queue();
        (queue.root().to_path_buf(), queue.entries().to_vec())
    };
    Ok(plan(
        &entries,
        release_id,
        source_id,
        &episodes,
        &watched,
        preferred_quality,
        crate::disk::free_bytes(&root),
    ))
}

/// Правило отбора серий. «Уже есть» — то же, что считает повтором
/// `Queue::enqueue`: запись этой серии этого источника, кроме упавших.
pub fn plan(
    entries: &[Entry],
    release_id: i64,
    source_id: i64,
    episodes: &[PlanEpisode],
    watched: &[i32],
    preferred_quality: u32,
    free_bytes: Option<u64>,
) -> DownloadPlan {
    let present = |position: i32| {
        entries.iter().any(|entry| {
            entry.release_id == release_id
                && entry.source_id == source_id
                && entry.position == position
                && !matches!(entry.status, Status::Failed(_))
        })
    };
    let mut linked: Vec<i32> = episodes
        .iter()
        .filter(|episode| !episode.embed_url.trim().is_empty())
        .map(|episode| episode.position)
        .collect();
    linked.sort_unstable();
    linked.dedup();
    let all: Vec<i32> = linked
        .iter()
        .copied()
        .filter(|position| !present(*position))
        .collect();
    let unwatched = all
        .iter()
        .copied()
        .filter(|position| !watched.contains(position))
        .collect();
    DownloadPlan {
        total: linked.len(),
        present: linked.len() - all.len(),
        all,
        unwatched,
        preferred_quality,
        free_bytes,
    }
}

/// Качество источника с оценкой размера для обоих выборов диалога.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SizeOption {
    pub quality: u32,
    /// Оценка для выбора «Непросмотренные» и влезет ли она.
    pub unwatched_bytes: u64,
    pub unwatched_fits: bool,
    /// То же для выбора «Все».
    pub all_bytes: u64,
    pub all_fits: bool,
}

/// Качества источника и размеры — вторая половина диалога.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DownloadSizes {
    /// От лучшего к худшему.
    pub options: Vec<SizeOption>,
    /// Что выбрать по умолчанию: настройка плеера, но не выше лучшего у
    /// источника.
    pub default_quality: u32,
    pub preferred_quality: u32,
    pub free_bytes: Option<u64>,
}

/// Сколько ждём плейлист ради длительности серии: оценка не стоит долгого
/// ожидания, без неё берётся длительность из описания релиза.
const DURATION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6);

/// Разматывает одну серию и оценивает размер загрузки в каждом качестве.
///
/// `minutes` — длительность серии из описания релиза: запасная, когда
/// плейлист не дал своей.
#[tauri::command]
pub async fn download_sizes(
    app: State<'_, Arc<App>>,
    release_id: i64,
    embed_url: String,
    unwatched: usize,
    all: usize,
    minutes: Option<u32>,
) -> Bridge<DownloadSizes> {
    if embed_url.trim().is_empty() {
        return Err(BridgeError::BadInput("у серии нет ссылки".into()));
    }
    let playable = resolve(&app, &embed_url).await?;
    let preferred_quality = app.store().await.settings().preferred_quality;
    let default_quality = playable
        .at_most(preferred_quality)
        .ok_or_else(|| BridgeError::BadInput("резолвер не дал ни одного качества".into()))?
        .quality;

    // Длительность у всех качеств одна — спрашиваем самый лёгкий плейлист.
    let seconds = match playable.variants.last() {
        Some(variant) => playlist_seconds(&app, &variant.url).await,
        None => None,
    }
    .or_else(|| {
        minutes
            .filter(|minutes| *minutes > 0)
            .map(|m| f64::from(m) * 60.0)
    })
    .unwrap_or(estimate::DEFAULT_EPISODE_SECONDS);

    let (root, entries) = {
        let queue = app.queue();
        (queue.root().to_path_buf(), queue.entries().to_vec())
    };
    let free_bytes = crate::disk::free_bytes(&root);
    let mut qualities: Vec<u32> = playable.variants.iter().map(|v| v.quality).collect();
    qualities.sort_unstable_by(|a, b| b.cmp(a));
    qualities.dedup();
    Ok(DownloadSizes {
        options: sizes(
            &entries, release_id, &qualities, seconds, unwatched, all, free_bytes,
        ),
        default_quality,
        preferred_quality,
        free_bytes,
    })
}

/// Размеры по качествам: средний вес уже скачанных серий релиза в этом
/// качестве, а без них — длительность × поток из таблицы.
pub fn sizes(
    entries: &[Entry],
    release_id: i64,
    qualities: &[u32],
    seconds: f64,
    unwatched: usize,
    all: usize,
    free_bytes: Option<u64>,
) -> Vec<SizeOption> {
    qualities
        .iter()
        .map(|quality| {
            let episode = estimate::known_episode_bytes(entries, release_id, *quality)
                .unwrap_or_else(|| estimate::episode_bytes(*quality, seconds));
            let unwatched_bytes = episode.saturating_mul(unwatched as u64);
            let all_bytes = episode.saturating_mul(all as u64);
            SizeOption {
                quality: *quality,
                unwatched_bytes,
                unwatched_fits: estimate::fits(unwatched_bytes, free_bytes),
                all_bytes,
                all_fits: estimate::fits(all_bytes, free_bytes),
            }
        })
        .collect()
}

/// Размотка для диалога: фикстура под самопроверкой, иначе кэш размоток
/// плеера или сеть (и тогда — в тот же кэш: серию, скорее всего, включат).
async fn resolve(app: &App, embed_url: &str) -> Bridge<anix_resolve::Playable> {
    if crate::fixture::enabled() {
        return crate::fixture::playable()
            .await
            .map_err(BridgeError::BadInput);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as i64)
        .unwrap_or(0);
    if let Some((playable, _)) = app.playables().get(embed_url, now) {
        return Ok(playable);
    }
    let playable = anix_resolve::resolve(app.http(), embed_url).await?;
    app.playables().put(embed_url, playable.clone(), now);
    Ok(playable)
}

/// Длительность серии по плейлисту варианта. `None` — не плейлист, не
/// ответил или ответил не тем: оценка обойдётся запасной длительностью.
async fn playlist_seconds(app: &App, variant: &url::Url) -> Option<f64> {
    let proxied = url::Url::parse(&app.proxy().url_for(variant)).ok()?;
    let request = async {
        let response = app.http().get(proxied.clone()).send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.text().await.ok()
    };
    let text = tokio::time::timeout(DURATION_TIMEOUT, request)
        .await
        .ok()??;
    let segments = anix_download::hls::parse(&text, &proxied).ok()?;
    let seconds = anix_download::hls::total_duration(&segments);
    (seconds > 0.0).then_some(seconds)
}

/// Ставит в очередь серии, выбранные в диалоге «Скачать серии», одним
/// вызовом и в одном качестве. Возвращает, сколько записей добавилось:
/// уже стоящие в очереди и скачанные повтором не становятся.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn enqueue_downloads(
    handle: AppHandle,
    app: State<'_, Arc<App>>,
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    title: String,
    voiceover: Option<String>,
    source: Option<String>,
    quality: Option<u32>,
    episodes: Vec<PlanEpisode>,
) -> Bridge<usize> {
    let requests = episodes
        .into_iter()
        .filter(|episode| !episode.embed_url.trim().is_empty())
        .map(|episode| Request {
            release_id,
            voiceover_id,
            source_id,
            position: episode.position,
            title: title.clone(),
            embed_url: episode.embed_url,
            voiceover: voiceover.clone(),
            source: source.clone(),
            quality,
        });
    // Одна запись очереди на всю пачку (`Queue::enqueue_many`), а событие —
    // и при ошибке записи: серии в памяти уже стоят и пойдут качаться,
    // список обязан их показать.
    let added = app.queue().enqueue_many(requests);
    let _ = handle.emit(EVENT, ());
    Ok(added?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const GB: u64 = 1024 * 1024 * 1024;

    fn entry(position: i32, status: Status) -> Entry {
        Entry {
            id: position as u64,
            release_id: 609,
            voiceover_id: 2,
            source_id: 7,
            position,
            title: "Т".into(),
            embed_url: format!("https://k/{position}"),
            status,
            path: PathBuf::from(format!("/нет/{position:02} серия.mp4")),
            segments_done: 0,
            segments_total: 0,
            bytes: 0,
            meta: None,
            voiceover: None,
            quality: None,
        }
    }

    fn episodes(count: i32) -> Vec<PlanEpisode> {
        (1..=count)
            .map(|position| PlanEpisode {
                position,
                embed_url: format!("https://k/{position}"),
            })
            .collect()
    }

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

    fn request(position: i32) -> Request {
        Request {
            release_id: 609,
            voiceover_id: 2,
            source_id: 7,
            position,
            title: "Т".into(),
            embed_url: format!("https://k/{position}"),
            voiceover: None,
            source: None,
            quality: None,
        }
    }

    fn stop_asked(app: &App, id: u64) -> bool {
        app.cancellation(id)
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Гонка из ревью: пауза и «Продолжить» за время размотки оставляют
    /// запись ждущей при идущей задаче. Вторая пауза обязана поставить
    /// флаг и такой записи — иначе задачу уже ничто не остановит.
    #[tokio::test]
    async fn pause_asks_a_waiting_entry_to_stop_too() {
        let dir = tempfile::tempdir().unwrap();
        let app = app(&dir).await;
        let id = app.queue().enqueue(request(1)).unwrap();
        app.queue().take_next().unwrap();

        pause(&app, id).unwrap();
        assert!(stop_asked(&app, id));
        resume(&app, id).unwrap();
        assert!(!stop_asked(&app, id), "«Продолжить» снимает просьбу");
        assert_eq!(app.queue().status(id), Some(&Status::Queued));

        // Задача ещё идёт, а запись числится ждущей.
        pause(&app, id).unwrap();
        assert!(stop_asked(&app, id), "вторая пауза останавливает задачу");
    }

    #[tokio::test]
    async fn resume_does_not_clear_a_cancel_of_a_running_download() {
        let dir = tempfile::tempdir().unwrap();
        let app = app(&dir).await;
        let id = app.queue().enqueue(request(1)).unwrap();
        app.queue().take_next().unwrap();
        app.cancel(id);

        resume(&app, id).unwrap();
        assert!(
            stop_asked(&app, id),
            "отмену идущей «Продолжить» не снимает"
        );
    }

    #[tokio::test]
    async fn pause_all_asks_everything_paused_to_stop() {
        let dir = tempfile::tempdir().unwrap();
        let app = app(&dir).await;
        let first = app.queue().enqueue(request(1)).unwrap();
        let second = app.queue().enqueue(request(2)).unwrap();
        app.queue().take_next().unwrap();

        pause_all(&app).unwrap();
        assert!(stop_asked(&app, first) && stop_asked(&app, second));

        resume_all(&app).unwrap();
        assert!(!stop_asked(&app, first) && !stop_asked(&app, second));
        assert_eq!(app.queue().status(second), Some(&Status::Queued));
    }

    #[test]
    fn plan_skips_downloaded_queued_and_watched() {
        let entries = vec![
            entry(1, Status::Done),
            entry(2, Status::Queued),
            entry(3, Status::Paused),
            // Упавшую можно ставить заново — она в счёт идёт.
            entry(4, Status::Failed("обрыв".into())),
        ];
        let plan = plan(&entries, 609, 7, &episodes(10), &[4, 5], 1080, None);
        assert_eq!(plan.total, 10);
        assert_eq!(plan.present, 3);
        assert_eq!(plan.all, vec![4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(plan.unwatched, vec![6, 7, 8, 9, 10]);
    }

    #[test]
    fn plan_ignores_other_sources_and_episodes_without_a_link() {
        let mut other = entry(1, Status::Done);
        other.source_id = 8;
        let mut list = episodes(3);
        list[2].embed_url = "  ".into();
        let plan = plan(&[other], 609, 7, &list, &[], 720, Some(GB));
        assert_eq!(plan.total, 2, "серия без ссылки не скачивается");
        assert_eq!(plan.all, vec![1, 2], "другой источник — другой файл");
        assert_eq!(plan.free_bytes, Some(GB));
    }

    #[test]
    fn plan_with_everything_present_has_nothing_to_download() {
        let entries: Vec<Entry> = (1..=3).map(|n| entry(n, Status::Done)).collect();
        let plan = plan(&entries, 609, 7, &episodes(3), &[], 720, None);
        assert_eq!((plan.total, plan.present), (3, 3));
        assert!(plan.all.is_empty() && plan.unwatched.is_empty());
    }

    #[test]
    fn sizes_scale_with_count_and_know_what_fits() {
        // Свободно 2,7 ГБ: восемь серий 720p с запасом влезают, десять — нет.
        let found = sizes(&[], 609, &[720, 480], 1440.0, 8, 10, Some(27 * GB / 10));
        let episode = estimate::episode_bytes(720, 1440.0);
        assert_eq!(found[0].quality, 720);
        assert_eq!(found[0].unwatched_bytes, episode * 8);
        assert_eq!(found[0].all_bytes, episode * 10);
        assert!(found[0].unwatched_fits, "8 серий 720p — около 2 ГБ");
        assert!(!found[0].all_fits, "10 серий с запасом не лезут");
        assert!(found[1].all_fits, "в 480p — помещаются");
    }

    #[test]
    fn sizes_without_known_free_space_never_scare() {
        let found = sizes(&[], 609, &[1080], 1440.0, 100, 200, None);
        assert!(found[0].unwatched_fits && found[0].all_fits);
    }

    #[test]
    fn summary_is_calm_until_the_queue_outgrows_the_disk() {
        let entries = vec![entry(1, Status::Queued), entry(2, Status::Queued)];
        let calm = summary(&entries, 720, Some(8 * GB));
        assert!(!calm.low_space);
        assert_eq!(calm.missing_bytes, 0);
        assert_eq!(
            calm.queue_bytes_left,
            2 * estimate::episode_bytes(720, estimate::DEFAULT_EPISODE_SECONDS)
        );

        let tight = summary(&entries, 720, Some(GB / 2));
        assert!(tight.low_space);
        assert_eq!(
            tight.missing_bytes,
            tight.queue_bytes_left + estimate::RESERVE_BYTES - GB / 2
        );
    }

    #[test]
    fn summary_without_a_queue_never_warns() {
        // Места почти нет, но и качать нечего: предупреждать не о чем.
        let idle = summary(&[entry(1, Status::Done)], 720, Some(1024));
        assert!(!idle.low_space);
        let paused = summary(&[entry(1, Status::Paused)], 720, Some(1024));
        assert!(!paused.low_space, "пауза ничего не качает");
    }
}
