//! Рабочий процесс загрузок.
//!
//! Очередь и её состояние живут в `anix-download`; здесь только запуск задач,
//! размотка ссылок перед загрузкой и события для интерфейса.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anix_download::fetch::{self, Progress, Watcher};
use anix_download::queue::{Entry, Status};
use tauri::{AppHandle, Emitter};

use crate::state::App;

/// Событие, по которому интерфейс перерисовывает список загрузок.
pub const EVENT: &str = "anix://downloads";

/// Пауза между опросами очереди, когда качать нечего.
const IDLE: std::time::Duration = std::time::Duration::from_secs(2);

/// Наблюдатель, который переносит продвижение в очередь и в интерфейс.
struct Reporter {
    app: AppHandle,
    state: Arc<App>,
    id: u64,
    cancelled: Arc<AtomicBool>,
    /// Последняя отправленная доля в процентах: событие на каждый сегмент —
    /// это несколько десятков перерисовок в секунду без пользы.
    last_percent: u32,
}

impl Watcher for Reporter {
    fn progress(&mut self, progress: Progress) {
        // Синхронно: этот колбэк зовётся из середины асинхронной загрузки,
        // и `block_on` здесь означает панику «Cannot start a runtime from
        // within a runtime». Замок очереди держится микросекунды.
        self.state.queue().set_progress(
            self.id,
            progress.segments_done,
            progress.segments_total,
            progress.bytes,
        );

        let percent = (progress.fraction() * 100.0) as u32;
        if percent > self.last_percent {
            self.last_percent = percent;
            let _ = self.app.emit(EVENT, ());
        }
    }

    fn should_continue(&self) -> bool {
        !self.cancelled.load(Ordering::SeqCst)
    }
}

/// Запускает бесконечный рабочий процесс.
///
/// Одна загрузка за раз — так решает очередь: параллельные делят полосу
/// и мешают просмотру, а сегменты внутри одной уже качаются окном.
pub fn spawn(app: AppHandle, state: Arc<App>) {
    tauri::async_runtime::spawn(async move {
        // Записи, оставшиеся «качается» после закрытия приложения, надо
        // вернуть в очередь: их никто не качает.
        match state.queue().recover_interrupted() {
            Ok(0) => {}
            Ok(count) => log::info!("возвращено в очередь после перезапуска: {count}"),
            Err(err) => log::warn!("не удалось починить очередь: {err}"),
        }

        loop {
            // Выбор и отметка «качается» — одним захватом замка: между
            // ними «Приостановить все» затиралась отметкой.
            let next = state.queue().take_next();
            match next {
                Ok(Some(entry)) => run_one(&app, &state, entry).await,
                Ok(None) => tokio::time::sleep(IDLE).await,
                Err(err) => {
                    log::warn!("не удалось отметить начало загрузки: {err}");
                    tokio::time::sleep(IDLE).await;
                }
            }
        }
    });
}

async fn run_one(app: &AppHandle, state: &Arc<App>, entry: Entry) {
    // Запись уже отмечена «качается» — это сделал `Queue::take_next`.
    log::info!("качаю «{}» серия {}", entry.title, entry.position);
    let _ = app.emit(EVENT, ());

    // Загрузка идёт в отдельной задаче: паника внутри не должна убивать
    // рабочий процесс — иначе одна сбойная серия остановила бы все остальные,
    // а её запись навсегда осталась бы в состоянии «качается».
    let outcome = {
        let app = app.clone();
        let state = Arc::clone(state);
        let entry = entry.clone();
        match tauri::async_runtime::spawn(async move { download(&app, &state, &entry).await }).await
        {
            Ok(result) => result,
            Err(err) => Err(format!("загрузка сорвалась: {err}")),
        }
    };

    let finished = outcome.is_ok();
    {
        let mut queue = state.queue();
        match queue.status(entry.id).cloned() {
            None => {
                // Запись убрали, пока шла загрузка: хвост — наш, если его
                // не делит другая запись той же серии.
                let shared = queue.entries().iter().any(|other| other.path == entry.path);
                if !finished && !shared {
                    anix_download::fetch::discard(&entry.path);
                    crate::bridge::prune_download_dirs(&queue, &entry.path, None);
                }
            }
            Some(now) => match settle(&now, outcome) {
                Some(status) => {
                    match &status {
                        Status::Done => log::info!("готово: {}", entry.path.display()),
                        Status::Failed(reason) => log::warn!("не скачалось: {reason}"),
                        _ => {}
                    }
                    if let Err(err) = queue.set_status(entry.id, status) {
                        log::warn!("не удалось записать итог загрузки: {err}");
                    }
                }
                None => log::info!(
                    "серия {} остановлена на паузе, недокачанное сохранено",
                    entry.position
                ),
            },
        }
    }
    state.forget_cancellation(entry.id);
    let _ = app.emit(EVENT, ());
}

/// Чем кончилась загрузка для записи очереди. `None` — состояние не
/// трогаем: пока задача шла, запись поставили на паузу (или уже вернули с
/// неё в очередь), и остановка — не отказ. Недокачанное лежит на диске, с
/// него загрузка и продолжится.
fn settle(now: &Status, outcome: Result<(), String>) -> Option<Status> {
    match (now, outcome) {
        // Докачалась раньше, чем заметила паузу, — готова, а не на паузе.
        (_, Ok(())) => Some(Status::Done),
        (Status::Running, Err(reason)) => Some(Status::Failed(reason)),
        (_, Err(_)) => None,
    }
}

/// Можно ли задаче начинать качать: запись всё ещё «качается».
///
/// Пока шла размотка, запись могли поставить на паузу, вернуть с неё
/// (тогда она «ждёт», а флаг остановки уже снят) или убрать. Качать в
/// любом из этих состояний нельзя: пауза такую задачу уже не остановит —
/// серия докачалась бы под надписью «на паузе». Задача выходит, а ждущую
/// запись рабочий процесс возьмёт заново и честно.
fn may_start(status: Option<&Status>) -> bool {
    status == Some(&Status::Running)
}

/// Постоянное имя источника серии для отпечатка недокачанного
/// (`fetch::Variant`): номер источника и адрес эмбеда. Оба лежат в записи
/// и не меняются между размотками, в отличие от прямой ссылки.
fn variant_source(entry: &Entry) -> String {
    format!("{}/{}", entry.source_id, entry.embed_url)
}

async fn download(app: &AppHandle, state: &Arc<App>, entry: &Entry) -> Result<(), String> {
    // Флаг берём до размотки, а не после: размотка идёт секунды, и пауза
    // за это время должна попасть в тот же флаг, что увидит загрузка.
    let cancelled = state.cancellation(entry.id);

    // Размотка делается сейчас, а не при постановке в очередь: прямые ссылки
    // живут считанные часы, и сохранённая до перезапуска была бы мертва.
    let playable = anix_resolve::resolve(state.http(), &entry.embed_url)
        .await
        .map_err(|err| err.to_string())?;

    // Качество, выбранное в диалоге «Скачать серии», главнее настройки
    // плеера; у серии из её строки выбора нет.
    let quality = match entry.quality {
        Some(quality) => quality,
        None => state.store().await.settings().preferred_quality,
    };
    let variant = playable
        .at_most(quality)
        .ok_or_else(|| "резолвер не дал ни одного качества".to_owned())?;

    if cancelled.load(Ordering::SeqCst) || !may_start(state.queue().status(entry.id)) {
        return Err(fetch::DownloadError::Cancelled.to_string());
    }

    // Метки пропуска без сети взять негде — запоминаем их сейчас, вместе
    // с качеством (этап 4a, `docs/PLAYER.md` §4.13).
    let span = |range: anix_resolve::Range| (range.start, range.end);
    let meta = anix_download::queue::Meta {
        quality: variant.quality,
        opening: playable.skip.as_ref().and_then(|s| s.opening).map(span),
        ending: playable.skip.as_ref().and_then(|s| s.ending).map(span),
    };
    if let Err(err) = state.queue().set_meta(entry.id, meta) {
        log::warn!("метки скачанной серии не записаны: {err}");
    }

    let manifest =
        url::Url::parse(&state.proxy().url_for(&variant.url)).map_err(|err| err.to_string())?;

    if let Some(parent) = entry.path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("каталог: {err}"))?;
    }

    let mut reporter = Reporter {
        app: app.clone(),
        state: Arc::clone(state),
        id: entry.id,
        cancelled,
        last_percent: 0,
    };

    // Недокачанное по этому пути продолжится, только если оно начато в том
    // же качестве и из того же источника; иначе загрузчик начнёт заново.
    // Путь у серии один на все качества (у записей до озвучек в пути — и
    // на все озвучки), а качество между попытками меняется: настройкой
    // плеера, выбором в диалоге, новой записью той же серии.
    let variant = fetch::Variant {
        quality: variant.quality,
        source: variant_source(entry),
    };
    fetch::episode_as(
        state.http(),
        &manifest,
        &entry.path,
        &variant,
        &mut reporter,
    )
    .await
    .map_err(|err| err.to_string())
}

/// Каталог загрузок по умолчанию.
///
/// Системный «Загрузки» плюс имя приложения: там их и ищут.
pub fn default_dir(app: &AppHandle) -> PathBuf {
    use tauri::Manager;
    // Самопроверка качает фикстуру — не в «Загрузки» человека.
    if let Some(dir) = crate::smoke_config_dir() {
        return dir.join("downloads");
    }
    app.path()
        .download_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("AnixApp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_is_not_a_failure() {
        let stopped = || Err("загрузка отменена".to_string());
        // Пауза во время загрузки: запись остаётся на паузе.
        assert_eq!(settle(&Status::Paused, stopped()), None);
        // Паузу успели снять, пока задача останавливалась: запись уже в
        // очереди и пойдёт заново с места остановки.
        assert_eq!(settle(&Status::Queued, stopped()), None);
        // Отмена и настоящий сбой — отказ: состояние «качается» никто не менял.
        assert_eq!(
            settle(&Status::Running, stopped()),
            Some(Status::Failed("загрузка отменена".into()))
        );
    }

    #[test]
    fn task_starts_only_for_a_running_entry() {
        assert!(may_start(Some(&Status::Running)));
        // Пауза за время размотки.
        assert!(!may_start(Some(&Status::Paused)));
        // Пауза и «Продолжить» за время размотки: запись ждёт, флаг снят —
        // качать под таким состоянием нельзя, её возьмут заново.
        assert!(!may_start(Some(&Status::Queued)));
        // Запись убрали.
        assert!(!may_start(None));
    }

    #[test]
    fn variant_source_tells_sources_of_one_episode_apart() {
        let entry = |source_id: i64, embed: &str| Entry {
            id: 1,
            release_id: 609,
            voiceover_id: 2,
            source_id,
            position: 1,
            title: "Т".into(),
            embed_url: embed.into(),
            status: Status::Queued,
            path: PathBuf::from("/т/01 серия.mp4"),
            segments_done: 0,
            segments_total: 0,
            bytes: 0,
            meta: None,
            voiceover: None,
            quality: None,
        };
        let base = variant_source(&entry(7, "https://k/1"));
        assert_eq!(base, variant_source(&entry(7, "https://k/1")));
        assert_ne!(base, variant_source(&entry(8, "https://k/1")));
        assert_ne!(base, variant_source(&entry(7, "https://k/2")));
    }

    #[test]
    fn finished_download_is_done_even_if_paused_at_the_last_moment() {
        assert_eq!(settle(&Status::Paused, Ok(())), Some(Status::Done));
        assert_eq!(settle(&Status::Running, Ok(())), Some(Status::Done));
    }
}
