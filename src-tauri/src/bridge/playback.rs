//! Подготовка серии к воспроизведению и решения плеера (ADR-017,
//! `docs/PLAYER.md` §4.1).
//!
//! Политику решает ядро и отдаёт готовыми данными: какое качество, в каком
//! порядке пробовать движки, когда ссылка устареет, где пороги конца серии.
//! Фронт выполняет механику.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;

use anix_config::{EndPolicy, PlayerPolicy, PlayerSettings, SkipLayout, Span};
use tauri::State;

use super::error::BridgeError;
use crate::state::App;

/// Сколько ссылка kodik гарантированно живёт после размотки.
///
/// Срока в самой ссылке нет — она подписана хешем в пути. Замер K2
/// (`docs/PLAYER.md` §9): манифест и сегмент отвечают и через три часа
/// после размотки. Берём два — с запасом: после них пуск с паузы начнётся
/// с повторной размотки, а это стоит секунду, а не ошибку посреди серии.
const LINK_FRESH_FOR_MS: i64 = 2 * 60 * 60 * 1000;

/// «Никогда не протухнет» для своего файла. Не `i64::MAX`: число едет во
/// фронт через JSON, а там всё, что больше 2^53, теряет точность.
const NEVER_STALE: i64 = 9_007_199_254_740_991;

/// Сколько размоток держать в памяти. Серия — это одна запись; полсотни
/// хватает на сессию с запасом.
const CACHE_LIMIT: usize = 48;

/// Один вариант качества, уже проксированный.
#[derive(Debug, Clone, Serialize)]
pub struct PlaybackVariant {
    pub quality: u32,
    /// Ссылка на локальный прокси, а не на CDN.
    pub url: String,
}

/// Готовая к воспроизведению серия.
#[derive(Debug, Clone, Serialize)]
pub struct Playback {
    /// Выбранный вариант — тот, что надо отдать плееру.
    pub url: String,
    pub quality: u32,
    /// Все качества, чтобы фронт мог переключиться без повторной размотки.
    pub variants: Vec<PlaybackVariant>,
    /// Что можно пропустить: опенинг и эндинг. `null` — источник меток не дал.
    pub skip: Option<anix_resolve::SkipMarks>,
    /// Момент (мс эпохи), после которого ссылку надо разматывать заново:
    /// пуск после такой паузы начинается с `prepare_playback(fresh = true)`.
    pub stale_after: i64,
    /// Движки в порядке попыток: первый — основной, дальше запасные.
    /// `hls` — hls.js, `native` — родной HLS вебвью (`video.src`).
    pub engines: Vec<&'static str>,
    /// Размотка подменена фикстурой самопроверки.
    pub fixture: bool,
    /// Играет скачанный файл, а не сеть (этап 4a): качество одно, ссылка
    /// не протухает, пропуск — по меткам, запомненным при загрузке.
    pub local: bool,
    /// Мастер-плейлист из всех качеств (этап 4c): hls.js переключает
    /// уровни внутри одного потока, без перезагрузки, и умеет «Авто».
    /// `None` — вариант один, они не выровнены или проверить не удалось;
    /// тогда смена качества — новая загрузка (вариант A).
    pub master: Option<Master>,
}

/// Мастер-плейлист серии.
#[derive(Debug, Clone, Serialize)]
pub struct Master {
    /// Адрес документа ядра на прокси.
    pub url: String,
    /// Качества в плейлисте — высота кадра, по ней фронт узнаёт уровень.
    pub qualities: Vec<u32>,
}

/// Насколько могут расходиться длительности вариантов, чтобы считаться
/// выровненными. Замер K1: у релиза 609 сумма `EXTINF` в 360p длиннее на
/// 0,1 с при том же числе сегментов — берём с запасом.
const ALIGN_TOLERANCE_S: f64 = 0.5;

/// Сколько ждать манифесты вариантов для проверки выровненности. Дольше —
/// значит, CDN капризничает; пусть серия начнётся без «Авто».
const ALIGN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(4);

/// Число сегментов и сумма их длительностей в медиаплейлисте.
pub fn playlist_span(text: &str) -> Option<(usize, f64)> {
    let mut count = 0;
    let mut total = 0.0;
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("#EXTINF:") {
            let seconds = rest.split(',').next()?.trim().parse::<f64>().ok()?;
            count += 1;
            total += seconds;
        }
    }
    (count > 0).then_some((count, total))
}

/// Выровнены ли варианты: одно число сегментов и почти одна длительность.
/// Тогда hls.js может переключать уровень на границе сегмента без рывка.
pub fn aligned(spans: &[(usize, f64)]) -> bool {
    let Some(&(count, _)) = spans.first() else {
        return false;
    };
    let totals = spans.iter().map(|(_, total)| *total);
    let (low, high) = totals.fold((f64::MAX, f64::MIN), |(lo, hi), t| (lo.min(t), hi.max(t)));
    spans.len() > 1 && spans.iter().all(|(n, _)| *n == count) && high - low <= ALIGN_TOLERANCE_S
}

/// Текст мастер-плейлиста. `BANDWIDTH` обязателен по RFC 8216; настоящего
/// битрейта kodik не сообщает, поэтому он оценён по высоте кадра — hls.js
/// всё равно меряет канал сам и берёт оценку только для первого шага.
pub fn master_playlist(variants: &[(u32, String)]) -> String {
    let mut text = String::from("#EXTM3U\n#EXT-X-VERSION:3\n");
    for (quality, url) in variants {
        let height = *quality;
        let width = (height * 16 / 9 + 1) & !1;
        let bandwidth = u64::from(height) * 4_000;
        text.push_str(&format!(
            "#EXT-X-STREAM-INF:BANDWIDTH={bandwidth},RESOLUTION={width}x{height}\n{url}\n"
        ));
    }
    text
}

/// Размотки по адресу эмбеда — чтобы смена качества и повтор не ходили
/// к видеохосту заново.
#[derive(Default)]
pub struct PlayableCache {
    entries: HashMap<String, (anix_resolve::Playable, i64)>,
    /// Выровнены ли варианты серии. Свойство серии, а не ссылки: свежая
    /// подпись его не меняет, и проверять заново незачем.
    aligned: HashMap<String, bool>,
}

impl PlayableCache {
    fn aligned(&self, embed: &str) -> Option<bool> {
        self.aligned.get(embed).copied()
    }

    fn set_aligned(&mut self, embed: &str, value: bool) {
        if self.aligned.len() >= CACHE_LIMIT {
            self.aligned.clear();
        }
        self.aligned.insert(embed.to_owned(), value);
    }

    pub(super) fn get(&self, embed: &str, now: i64) -> Option<(anix_resolve::Playable, i64)> {
        self.entries
            .get(embed)
            .filter(|(_, resolved_at)| now < resolved_at + LINK_FRESH_FOR_MS)
            .cloned()
    }

    pub(super) fn put(&mut self, embed: &str, playable: anix_resolve::Playable, now: i64) {
        if self.entries.len() >= CACHE_LIMIT
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(embed.to_owned(), (playable, now));
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Порядок движков по платформе (`docs/PLAYER.md` §4.3, таблица
/// `engine_paths`) с учётом ручного выбора в настройках.
///
/// - macOS: hls.js + ManagedMediaSource (замер M1), родной HLS — запасной.
/// - Android: hls.js + MediaSource (замер A3). Родной HLS не проверен
///   (замер A4), поэтому запасного пути нет: после повторной размотки —
///   экран ошибки.
/// - Windows: в WebView2 родного HLS нет вовсе.
pub fn engine_paths(choice: &str) -> Vec<&'static str> {
    let native = cfg!(target_os = "macos");
    match choice {
        "native" if native => vec!["native", "hls"],
        "hls" => vec!["hls"],
        _ if native => vec!["hls", "native"],
        _ => vec!["hls"],
    }
}

/// Разматывает ссылку эмбеда и возвращает проксированные ссылки на видео.
///
/// Две операции в одном шаге намеренно: прямая ссылка на CDN не должна попадать
/// во фронт даже на мгновение — она бесполезна без подмены заголовков и живёт
/// считанные часы.
///
/// `fresh` обходит кэш размоток: так восстанавливаются после сетевой ошибки
/// и после паузы дольше `stale_after`. Понижение качества — вызов с
/// `max_quality` ниже текущего: ступень выбирает ядро (`at_most`).
///
/// Вынесено из команды, чтобы цепочку можно было проверить тестом: собрать
/// `tauri::State` вне приложения нельзя.
pub async fn prepare(
    app: &App,
    embed_url: &str,
    max_quality: Option<u32>,
) -> Result<Playback, BridgeError> {
    prepare_with(app, embed_url, max_quality, false).await
}

pub async fn prepare_with(
    app: &App,
    embed_url: &str,
    max_quality: Option<u32>,
    fresh: bool,
) -> Result<Playback, BridgeError> {
    if embed_url.trim().is_empty() {
        return Err(BridgeError::BadInput("пустая ссылка на серию".into()));
    }

    // Скачанное — раньше сети и раньше фикстуры: оно играет и без неё.
    if let Some(local) = local_playback(app, embed_url) {
        return Ok(local);
    }

    let fixture = crate::fixture::enabled();
    let now = now_ms();
    let cached = if fresh || fixture {
        None
    } else {
        app.playables().get(embed_url, now)
    };
    let (playable, resolved_at) = match cached {
        Some(hit) => hit,
        None if fixture => (
            crate::fixture::playable()
                .await
                .map_err(BridgeError::BadInput)?,
            now,
        ),
        None => {
            let playable = anix_resolve::resolve(app.http(), embed_url).await?;
            app.playables().put(embed_url, playable.clone(), now);
            (playable, now)
        }
    };

    let settings = app.store().await.settings().clone();
    let ceiling = max_quality.unwrap_or(settings.preferred_quality);
    let chosen = playable
        .at_most(ceiling)
        .ok_or_else(|| BridgeError::BadInput("резолвер не дал ни одного качества".into()))?
        .clone();

    let proxy = app.proxy();
    let engines = engine_paths(&settings.player.engine);
    let variants: Vec<PlaybackVariant> = playable
        .variants
        .iter()
        .map(|variant| PlaybackVariant {
            quality: variant.quality,
            url: proxy.url_for(&variant.url),
        })
        .collect();
    let master = if engines.contains(&"hls") {
        master_for(app, embed_url, &variants, fixture).await
    } else {
        None
    };
    log::info!(
        "размотка: {}p, движки {engines:?}{}{}{}",
        chosen.quality,
        if master.is_some() {
            ", мастер-плейлист"
        } else {
            ""
        },
        if fresh { ", заново" } else { "" },
        if fixture { ", фикстура" } else { "" }
    );
    Ok(Playback {
        skip: playable.skip,
        url: proxy.url_for(&chosen.url),
        quality: chosen.quality,
        variants,
        stale_after: resolved_at + LINK_FRESH_FOR_MS,
        engines,
        fixture,
        local: false,
        master,
    })
}

/// Мастер-плейлист серии, если варианты выровнены (`docs/PLAYER.md` §4.3,
/// вариант B). Выровненность проверяется по манифестам вариантов один раз
/// на серию: несколько килобайт текста параллельно, не дольше
/// [`ALIGN_TIMEOUT`]. На фикстуре — каждый раз: её поломки меняются
/// между проверками.
async fn master_for(
    app: &App,
    embed_url: &str,
    variants: &[PlaybackVariant],
    fixture: bool,
) -> Option<Master> {
    if variants.len() < 2 {
        return None;
    }
    let known = if fixture {
        None
    } else {
        app.playables().aligned(embed_url)
    };
    let ok = match known {
        Some(ok) => ok,
        None => {
            let fetches = variants.iter().map(|variant| async {
                let text = app.http().get(&variant.url).send().await.ok()?;
                if !text.status().is_success() {
                    return None;
                }
                playlist_span(&text.text().await.ok()?)
            });
            let spans =
                tokio::time::timeout(ALIGN_TIMEOUT, futures_util::future::join_all(fetches))
                    .await
                    .ok()?;
            let spans: Option<Vec<(usize, f64)>> = spans.into_iter().collect();
            // Не ответил — не повод запоминать «не выровнено»: в другой раз
            // ответит.
            let ok = aligned(&spans?);
            if !fixture {
                app.playables().set_aligned(embed_url, ok);
            }
            if !ok {
                log::info!("варианты не выровнены — «Авто» не будет");
            }
            ok
        }
    };
    if !ok {
        return None;
    }
    let mut sorted: Vec<(u32, String)> = variants
        .iter()
        .map(|variant| (variant.quality, variant.url.clone()))
        .collect();
    sorted.sort_by_key(|(quality, _)| *quality);
    let url = app
        .proxy()
        .document_url(master_playlist(&sorted), "application/vnd.apple.mpegurl");
    Some(Master {
        url,
        qualities: sorted.into_iter().map(|(quality, _)| quality).collect(),
    })
}

/// Скачанная серия по адресу эмбеда — MP4 с диска через прокси
/// (`docs/PLAYER.md` §4.13). Ядро разрешает прокси отдать ровно этот файл
/// и под номером записи очереди: пути на диске фронт не видит.
///
/// Движок — родной `video.src`: MP4 играет любой вебвью, hls.js тут не
/// при чём. Свежесть бесконечна: ссылка на свой файл не протухает.
fn local_playback(app: &App, embed_url: &str) -> Option<Playback> {
    let (id, path, meta) = app
        .queue()
        .downloaded(embed_url)
        .map(|entry| (entry.id, entry.path.clone(), entry.meta.clone()))
        .or_else(|| crate::fixture::downloaded(embed_url))?;
    let proxy = app.proxy();
    proxy.local_files().allow(id, path);
    let url = proxy.local_url(id);
    let quality = meta.as_ref().map_or(0, |meta| meta.quality);
    let range = |(start, end): (f64, f64)| anix_resolve::Range { start, end };
    let skip = meta.and_then(|meta| {
        let marks = anix_resolve::SkipMarks {
            opening: meta.opening.map(range),
            ending: meta.ending.map(range),
        };
        (marks.opening.is_some() || marks.ending.is_some()).then_some(marks)
    });
    log::info!("скачанная серия: запись {id}, {quality}p, без сети");
    Some(Playback {
        url: url.clone(),
        quality,
        variants: vec![PlaybackVariant { quality, url }],
        skip,
        stale_after: NEVER_STALE,
        engines: vec!["native"],
        fixture: false,
        local: true,
        master: None,
    })
}

#[tauri::command]
pub async fn prepare_playback(
    app: State<'_, Arc<App>>,
    embed_url: String,
    max_quality: Option<u32>,
    fresh: Option<bool>,
) -> Result<Playback, BridgeError> {
    prepare_with(&app, &embed_url, max_quality, fresh.unwrap_or(false)).await
}

/// Заранее размотать серию (№38, этап 4e): плеер просит об этом за
/// минуту до карточки следующей серии. Размотка ложится в кэш, и старт
/// следующей не ждёт видеохост. Ответ сразу — размотка идёт в фоне;
/// неудача не страшна: при старте ядро попробует ещё раз.
#[tauri::command]
pub async fn prefetch_playback(
    app: State<'_, Arc<App>>,
    embed_url: String,
) -> Result<(), BridgeError> {
    let app = Arc::clone(&app);
    tauri::async_runtime::spawn(async move {
        match prepare_with(&app, &embed_url, None, false).await {
            Ok(playback) => log::info!(
                "предзагрузка: следующая серия готова, {}p{}",
                playback.quality,
                if playback.local {
                    ", скачана"
                } else {
                    ""
                }
            ),
            Err(error) => log::info!("предзагрузка не удалась: {error}"),
        }
    });
    Ok(())
}

/// Метки и пороги серии, разложенные по длительности.
#[derive(Debug, Clone, Serialize)]
pub struct PlaybackLayout {
    pub skip: SkipLayout,
    pub end: EndPolicy,
}

/// Раскладывает метки серии по длительности (`docs/PLAYER.md` §4.1).
///
/// Зовётся на `durationchange`. Начало эндинга ядро запоминает за серией:
/// с ним «досмотрено» в «Продолжить» и в отметках серий считается так же,
/// как в плеере.
#[tauri::command]
pub async fn playback_layout(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    position: i32,
    skip: Option<anix_resolve::SkipMarks>,
    duration: f64,
) -> Result<PlaybackLayout, BridgeError> {
    let span = |range: anix_resolve::Range| Span {
        start: range.start,
        end: range.end,
    };
    let (opening, ending) = skip
        .map(|marks| (marks.opening.map(span), marks.ending.map(span)))
        .unwrap_or((None, None));
    let (skip, end) = anix_config::player::layout(opening, ending, duration);
    app.remember_ending(release_id, source_id, position, end.ending_start);
    Ok(PlaybackLayout { skip, end })
}

/// Настройки плеера и пределы восстановления — одним ответом.
#[derive(Debug, Clone, Serialize)]
pub struct PlayerSetup {
    pub settings: PlayerSettings,
    pub policy: PlayerPolicy,
    /// Родные элементы управления вместо своей панели. Снимаются с
    /// платформы только после списка паритета (ADR-017, `docs/PLAYER.md`
    /// §2). Сейчас своя панель везде: macOS (этап 2d), Android (этап 3),
    /// Windows (этап W, самопроверка в WebView2 зелёная 2026-11-04).
    /// Родные остаются запасным путём для самопроверки.
    pub native_controls: bool,
    /// PiP — силами хозяина вебвью (Android, этап 4b), а не
    /// `requestPictureInPicture`.
    pub host_pip: bool,
    /// Media Session — у хозяина (Android, этап 4d), а не у вебвью.
    pub host_session: bool,
    /// Плеера внутри страницы нет: серия играет только в полном экране
    /// или в PiP (Android).
    pub fullscreen_only: bool,
}

#[tauri::command]
pub async fn player_setup(app: State<'_, Arc<App>>) -> Result<PlayerSetup, BridgeError> {
    Ok(PlayerSetup {
        settings: app.store().await.settings().player.clone(),
        policy: PlayerPolicy::default(),
        native_controls: native_controls(),
        host_pip: crate::presentation::host_pip(),
        host_session: crate::presentation::host_session(),
        fullscreen_only: crate::presentation::fullscreen_only(),
    })
}

/// Где своя панель ещё не заменила родные контролы. Самопроверка может
/// переключить это переменной `ANIX_NATIVE_CONTROLS=1|0` — только под
/// `ANIX_SMOKE`, чтобы проверить оба пути на одной машине.
fn native_controls() -> bool {
    if std::env::var("ANIX_SMOKE").is_ok_and(|v| v == "1")
        && let Ok(value) = std::env::var("ANIX_NATIVE_CONTROLS")
    {
        return value == "1";
    }
    // macOS — этап 2d, Android — этап 3, Windows — этап W: самопроверка
    // своей панели в WebView2 зелёная (521 OK, 2026-11-04). Linux не цель
    // (ADR-004), но WebKitGTK тот же WebKit, что и на macOS.
    false
}

/// Сохраняет настройки плеера. Скорость приводится к тому, что примет
/// `<video>`; неизвестный движок становится `auto`.
#[tauri::command]
pub async fn set_player_settings(
    app: State<'_, Arc<App>>,
    settings: PlayerSettings,
) -> Result<PlayerSettings, BridgeError> {
    let mut settings = settings;
    settings.rate = PlayerSettings::sanitized_rate(settings.rate);
    settings.skip_forward_seconds = PlayerSettings::sanitized_skip(settings.skip_forward_seconds);
    if !matches!(settings.engine.as_str(), "auto" | "hls" | "native") {
        settings.engine = "auto".into();
    }
    let saved = settings.clone();
    app.store().await.update(move |all| all.player = settings)?;
    Ok(saved)
}

/// Серия начата: история и отметка «просмотрено» на сервере.
///
/// Фронт зовёт это **всегда**; гостя и выключенные секреты решает ядро и
/// пишет в лог «пропущено: гость» — ветки «гость» во фронте нет.
/// Возвращает, ушла ли отметка.
#[tauri::command]
pub async fn record_watch_start(
    app: State<'_, Arc<App>>,
    release_id: i64,
    source_id: i64,
    position: i32,
) -> Result<bool, BridgeError> {
    if !app.signed_in().await {
        log::info!("отметка серии {release_id}:{source_id}:{position} пропущена: гость");
        return Ok(false);
    }
    app.api()
        .await
        .record_episode_start(release_id, source_id, position)
        .await?;
    log::info!("отметка серии {release_id}:{source_id}:{position}: просмотрено");
    Ok(true)
}

/// Сколько серий подряд автопереход включает сам, прежде чем спросить
/// «Вы ещё смотрите?» (`docs/PLAYER.md`, №18).
pub const AUTOPLAYS_BEFORE_ASKING: u32 = 3;

/// Сколько чужих озвучек перебирать в поисках следующей серии (№17a):
/// у популярных релизов их десятки, а каждая — три запроса.
const OTHER_VOICEOVERS_LIMIT: usize = 8;

/// Сколько ждать одну чужую озвучку при поиске следующей серии.
const OTHER_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// Следующая серия.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NextEpisode {
    pub position: i32,
    pub voiceover_id: i64,
    pub source_id: i64,
    /// Название озвучки — для карточки «Серия N есть в озвучке X».
    pub voiceover_name: String,
    /// Та же озвучка и источник, что сейчас.
    pub same_voiceover: bool,
    /// Включать ли её самой по отсчёту. Другую озвучку — никогда: она
    /// меняется только явным выбором.
    pub autoplay: bool,
    /// Вместо отсчёта спросить «Вы ещё смотрите?».
    pub ask_still_watching: bool,
}

/// Соседи серии в её источнике и следующая серия где бы то ни было.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EpisodeNeighbours {
    pub previous: Option<i32>,
    pub next: Option<NextEpisode>,
}

/// Ближайшая серия до и после `position` среди `positions`.
pub fn neighbours(position: i32, positions: &[i32]) -> (Option<i32>, Option<i32>) {
    let previous = positions.iter().copied().filter(|p| *p < position).max();
    let next = positions.iter().copied().filter(|p| *p > position).min();
    (previous, next)
}

/// Где искать следующую серию, если в своём источнике её нет: первая чужая
/// озвучка, где есть ближайший номер после `position`.
pub fn next_elsewhere(
    position: i32,
    others: &[(i64, i64, String, Vec<i32>)],
) -> Option<(i64, i64, String, i32)> {
    others
        .iter()
        .filter_map(|(voiceover, source, name, positions)| {
            neighbours(position, positions)
                .1
                .map(|next| (*voiceover, *source, name.clone(), next))
        })
        .min_by_key(|(_, _, _, next)| *next)
}

/// Предыдущая и следующая серия (`docs/PLAYER.md` §4.1, №16–18).
///
/// Следующая — в своём источнике; если её там нет, ищется в других
/// озвучках (№17a) и отдаётся без автозапуска. Включится ли она сама и не
/// пора ли спросить «Вы ещё смотрите?», тоже решает ядро.
#[tauri::command]
pub async fn episode_neighbours(
    app: State<'_, Arc<App>>,
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    position: i32,
) -> Result<EpisodeNeighbours, BridgeError> {
    let api = app.api().await;
    let own: Vec<i32> = api
        .episodes(release_id, voiceover_id, source_id)
        .await?
        .iter()
        .map(|episode| episode.position)
        .collect();
    let (previous, next_here) = neighbours(position, &own);
    let settings = app.store().await.settings().player.clone();
    let ask = app.autoplays().load(std::sync::atomic::Ordering::Relaxed) >= AUTOPLAYS_BEFORE_ASKING;

    let next = match next_here {
        Some(next) => {
            let name = api
                .voiceovers(release_id)
                .await
                .ok()
                .and_then(|list| list.into_iter().find(|v| v.id == voiceover_id))
                .map(|v| v.name)
                .unwrap_or_default();
            Some(NextEpisode {
                position: next,
                voiceover_id,
                source_id,
                voiceover_name: name,
                same_voiceover: true,
                autoplay: settings.autoplay_next && !ask,
                ask_still_watching: settings.autoplay_next && ask,
            })
        }
        None => {
            // Озвучки опрашиваются разом, а не по очереди: на последней
            // серии это было до 16 запросов подряд (источники, потом серии
            // каждой озвучки) — секунды до карточки «Следующая серия».
            // Порядок результатов — порядок озвучек: от него зависит, какую
            // предложить. Молчащая озвучка держит не дольше `OTHER_WAIT`.
            let candidates: Vec<_> = api
                .voiceovers(release_id)
                .await?
                .into_iter()
                .filter(|v| v.id != voiceover_id)
                .take(OTHER_VOICEOVERS_LIMIT)
                .collect();
            let lookups = candidates.into_iter().map(|voiceover| {
                let api = api.clone();
                async move {
                    let lookup = async {
                        let sources = api.sources(release_id, voiceover.id).await.ok()?;
                        let source = sources
                            .iter()
                            .find(|s| {
                                s.name.eq_ignore_ascii_case("kodik")
                                    && !super::source_looks_broken(s)
                            })
                            .or_else(|| sources.iter().find(|s| !super::source_looks_broken(s)))?;
                        let episodes = api
                            .episodes(release_id, voiceover.id, source.id)
                            .await
                            .ok()?;
                        Some((
                            voiceover.id,
                            source.id,
                            voiceover.name.clone(),
                            episodes.iter().map(|e| e.position).collect::<Vec<i32>>(),
                        ))
                    };
                    tokio::time::timeout(OTHER_WAIT, lookup)
                        .await
                        .ok()
                        .flatten()
                }
            });
            let others: Vec<_> = futures_util::future::join_all(lookups)
                .await
                .into_iter()
                .flatten()
                .collect();
            next_elsewhere(position, &others).map(|(voiceover, source, name, next)| NextEpisode {
                position: next,
                voiceover_id: voiceover,
                source_id: source,
                voiceover_name: name,
                same_voiceover: false,
                autoplay: false,
                ask_still_watching: false,
            })
        }
    };
    Ok(EpisodeNeighbours { previous, next })
}

/// Серию включил автопереход, человек ничего не нажимал.
#[tauri::command]
pub async fn player_autoplayed(app: State<'_, Arc<App>>) -> Result<u32, BridgeError> {
    Ok(app
        .autoplays()
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1)
}

/// Человек что-то сделал с плеером: счётчик автопереходов с нуля.
#[tauri::command]
pub async fn player_interaction(app: State<'_, Arc<App>>) -> Result<(), BridgeError> {
    app.autoplays()
        .store(0, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// Что плеер просит у хозяина вебвью: не гасить экран, иммерсивный
/// режим, PiP силами хозяина. Отвечает, что вышло.
#[tauri::command]
pub async fn player_presentation(
    handle: tauri::AppHandle,
    order: crate::presentation::PresentationOrder,
) -> Result<crate::presentation::PresentationAnswer, BridgeError> {
    Ok(crate::presentation::apply(&handle, order))
}

/// Подставное видео самопроверки и поломки по заказу
/// (`src-tauri/src/fixture.rs`). Только отладочная сборка под `ANIX_SMOKE`.
#[tauri::command]
pub async fn player_fixture(
    order: crate::fixture::FixtureOrder,
) -> Result<crate::fixture::FixtureStats, BridgeError> {
    crate::fixture::order(order)
        .await
        .map_err(BridgeError::BadInput)
}

/// Снимок вебвью в PNG — только самопроверка (`ANIX_SMOKE`), режим
/// `--only=capture` (`src-tauri/src/snapshot.rs`). Отвечает путём к файлу.
#[tauri::command]
pub async fn smoke_snapshot(
    window: tauri::WebviewWindow,
    name: String,
) -> Result<String, BridgeError> {
    crate::snapshot::take(&window, &name)
        .await
        .map(|path| path.display().to_string())
        .map_err(BridgeError::BadInput)
}

/// Счётчики подставного видео.
#[tauri::command]
pub async fn player_fixture_stats() -> Result<crate::fixture::FixtureStats, BridgeError> {
    Ok(crate::fixture::stats().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_span_counts_segments() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.000,\nseg0.ts\n#EXTINF:3.5,\nseg1.ts\n#EXT-X-ENDLIST\n";
        assert_eq!(playlist_span(text), Some((2, 7.5)));
        assert_eq!(
            playlist_span("#EXTM3U\n"),
            None,
            "без сегментов — не медиаплейлист"
        );
    }

    #[test]
    fn alignment_tolerates_k1_drift_only() {
        // Замер K1: 360p длиннее на 0,1 с при том же числе сегментов.
        assert!(aligned(&[(245, 1470.0), (245, 1470.1), (245, 1470.0)]));
        assert!(
            !aligned(&[(245, 1470.0), (244, 1466.0)]),
            "разное число сегментов"
        );
        assert!(
            !aligned(&[(245, 1470.0), (245, 1471.0)]),
            "секунда — уже рывок"
        );
        assert!(
            !aligned(&[(245, 1470.0)]),
            "одному варианту выравниваться не с кем"
        );
        assert!(!aligned(&[]));
    }

    #[test]
    fn master_lists_variants_with_resolution() {
        let text = master_playlist(&[
            (360, "http://p/360.m3u8".into()),
            (720, "http://p/720.m3u8".into()),
        ]);
        assert!(text.starts_with("#EXTM3U\n"));
        assert!(text.contains(
            "#EXT-X-STREAM-INF:BANDWIDTH=1440000,RESOLUTION=640x360\nhttp://p/360.m3u8\n"
        ));
        assert!(text.contains("RESOLUTION=1280x720\nhttp://p/720.m3u8\n"));
    }

    fn playable() -> anix_resolve::Playable {
        anix_resolve::Playable {
            variants: Vec::new(),
            skip: None,
        }
    }

    #[test]
    fn cache_forgets_stale_links() {
        let mut cache = PlayableCache::default();
        cache.put("a", playable(), 1_000);
        assert!(cache.get("a", 1_000 + LINK_FRESH_FOR_MS - 1).is_some());
        assert!(cache.get("a", 1_000 + LINK_FRESH_FOR_MS).is_none());
    }

    #[test]
    fn cache_is_bounded() {
        let mut cache = PlayableCache::default();
        for index in 0..(CACHE_LIMIT as i64 + 5) {
            cache.put(&index.to_string(), playable(), index);
        }
        assert_eq!(cache.entries.len(), CACHE_LIMIT);
        assert!(cache.get("0", 10).is_none(), "старейшая вытеснена");
    }

    #[test]
    fn neighbours_follow_numbers_not_list_order() {
        let positions = [3, 1, 2, 5];
        assert_eq!(neighbours(2, &positions), (Some(1), Some(3)));
        assert_eq!(
            neighbours(3, &positions),
            (Some(2), Some(5)),
            "пропуск номера"
        );
        assert_eq!(neighbours(1, &positions), (None, Some(2)));
        assert_eq!(neighbours(5, &positions), (Some(3), None));
    }

    #[test]
    fn next_elsewhere_picks_nearest_number() {
        let others = vec![
            (10, 100, "Первая".to_string(), vec![1, 2, 3, 6]),
            (20, 200, "Вторая".to_string(), vec![1, 2, 3, 4, 5]),
            (30, 300, "Третья".to_string(), vec![1, 2]),
        ];
        assert_eq!(
            next_elsewhere(3, &others),
            Some((20, 200, "Вторая".into(), 4))
        );
        assert_eq!(next_elsewhere(6, &others), None);
    }

    #[test]
    fn engines_follow_platform_and_choice() {
        if cfg!(target_os = "macos") {
            assert_eq!(engine_paths("auto"), ["hls", "native"]);
            assert_eq!(engine_paths("native"), ["native", "hls"]);
        } else {
            assert_eq!(engine_paths("auto"), ["hls"]);
            assert_eq!(engine_paths("native"), ["hls"], "родного HLS нет");
        }
        assert_eq!(engine_paths("hls"), ["hls"]);
    }
}
