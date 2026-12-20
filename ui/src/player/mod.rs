//! Плеер серии (ADR-017, `docs/PLAYER.md`).
//!
//! Видео идёт через hls.js (родной HLS — запасной путь там, где он есть),
//! сбои лечит машина восстановления, прогресс пишется во все моменты, когда
//! его можно потерять. Панель управления своя (`chrome.rs`); родные
//! контролы остаются там, где список паритета (§2) ещё не закрыт, — это
//! решает ядро (`native_controls`).
//!
//! Устройство:
//! - `engine.rs` + `engine.js` — узкая граница к hls.js;
//! - `recovery.rs` — что делать со сбоем (чистые правила, `cargo test`);
//! - `rules.rs` — клавиши, время, пропуск (чистые правила, `cargo test`);
//! - `chrome.rs` — панель и всё, что над видео;
//! - здесь — механика: таймеры, события `<video>`, жизненный цикл экрана.
//!
//! Жизненный цикл (ADR-011, CLAUDE.md): экран не размонтируется, поэтому
//! уход с него ставит паузу и **отпускает движок**, а возврат загружает
//! источник заново с той же секунды. Исключение — PiP: пока видео в
//! отдельном окне, уход с экрана его не трогает. Всё, что пишется после
//! `await` и из колбэков движка, пишется через `try_*`.

mod chrome;
mod engine;
pub mod recovery;
pub(crate) mod rules;
mod session;

pub use chrome::PlayerHooks;

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::bridge::{self, Playback, PlayerSetup};
use crate::screen::is_active;
use crate::shell::Mutations;
use engine::{Engine, EngineEvent};
use recovery::{Fault, Limits, Recovery, Step};

/// Какую серию играть. Новый `ticket` перезапускает ту же серию заново.
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeRef {
    pub embed: String,
    pub release_id: i64,
    pub source_id: i64,
    pub voiceover_id: i64,
    pub position: i32,
    pub title: String,
    pub image: Option<String>,
    /// С какой секунды начать. `None` — с той, что скажет ядро
    /// (`resume_position`); смена озвучки передаёт секунду явно.
    pub start: Option<f64>,
    pub ticket: u32,
    /// Запуск со страницы («Смотреть», «Продолжить», строка серии): плеер
    /// подводится в кадр (`docs/archive/PLAYER-UX.md`, 2.1). Автопереход, ⏮ ⏭ и
    /// смена озвучки из самого плеера — без подводки.
    pub reveal: bool,
}

thread_local! {
    static FULLSCREEN_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Только полный экран и PiP, без плеера на странице (решает ядро,
/// `fullscreen_only` в `player_setup`). Читается синхронно: экран релиза
/// решает по нему в момент касания серии, ответа моста ждать некогда.
///
/// Самопроверка без настоящих касаний ставит `data-smoke-inline` на
/// `<html>`: синтетический щелчок не даёт жеста, полный экран ей отклоняют,
/// и общие проверки плеера шли бы в театре. Путь «только полный экран»
/// проверяет набор с настоящими касаниями (`player-android.ts`), сняв метку.
pub fn fullscreen_only() -> bool {
    (FULLSCREEN_ONLY.with(std::cell::Cell::get) || smoke_flag("data-smoke-only-full"))
        && !smoke_inline()
}

/// Метка самопроверки «плеер на странице» — только в сборке самопроверки
/// (`?smoke=1` в адресе окна). Скрипт самопроверки грузится и в обычной
/// сборке, и однажды метка, поставленная им при загрузке, выключила
/// полный экран у человека (телефон, 2026-11-08).
fn smoke_inline() -> bool {
    smoke_flag("data-smoke-inline")
}

/// Метка самопроверки на `<html>` — только при `?smoke=1` в адресе окна.
/// `data-smoke-only-full` — обратная к `data-smoke-inline`: раскладка
/// телефона («только полный экран») на маке, в окне 844×390
/// (`docs/archive/PLAYER-UX.md`, этап 3; `checkPhoneLayout`).
fn smoke_flag(name: &str) -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let smoke = window
        .location()
        .search()
        .is_ok_and(|search| search.contains("smoke=1"));
    smoke
        && window
            .document()
            .and_then(|document| document.document_element())
            .is_some_and(|root| root.has_attribute(name))
}

/// Спрашивает ядро о плеере при запуске приложения — к первому касанию
/// серии признак уже известен.
///
/// На телефоне первый вызов при старте отклоняется: ядро ещё не готово
/// отвечать (замер 2026-11-08, релизная сборка). Поэтому несколько
/// попыток с паузой; не дождались — плеер узнает признак сам при первой
/// серии (`Core::want_full`).
pub fn warm_up() {
    leptos::task::spawn_local(async {
        for attempt in 0..10 {
            match bridge::player_setup().await {
                Ok(setup) => {
                    FULLSCREEN_ONLY.with(|cell| cell.set(setup.fullscreen_only));
                    log(&format!(
                        "только полный экран: {}",
                        if setup.fullscreen_only {
                            "да"
                        } else {
                            "нет"
                        }
                    ));
                    return;
                }
                Err(error) => {
                    log(&format!(
                        "настройки плеера при запуске: попытка {attempt} — {error:?}"
                    ));
                    sleep_ms(500).await;
                }
            }
        }
    });
}

/// Пауза для повторов без таймера-обёртки: обещание `setTimeout`.
async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Таймер `setTimeout`/`setInterval` вместе со своим замыканием.
///
/// Замыкание живёт рядом с идентификатором, а прежний таймер снимается
/// **до** того, как уронить его замыкание (CLAUDE.md): иначе вебвью
/// выстрелит по освобождённой памяти.
#[derive(Default)]
struct Timer {
    id: Option<i32>,
    interval: bool,
    closure: Option<Closure<dyn FnMut()>>,
}

impl Timer {
    fn start(&mut self, ms: u32, interval: bool, callback: impl FnMut() + 'static) {
        self.clear();
        let Some(window) = web_sys::window() else {
            return;
        };
        let closure = Closure::<dyn FnMut()>::new(callback);
        let function = closure.as_ref().unchecked_ref();
        let id = if interval {
            window.set_interval_with_callback_and_timeout_and_arguments_0(function, ms as i32)
        } else {
            window.set_timeout_with_callback_and_timeout_and_arguments_0(function, ms as i32)
        };
        self.id = id.ok();
        self.interval = interval;
        self.closure = Some(closure);
    }

    fn clear(&mut self) {
        if let (Some(id), Some(window)) = (self.id.take(), web_sys::window()) {
            if self.interval {
                window.clear_interval_with_handle(id);
            } else {
                window.clear_timeout_with_handle(id);
            }
        }
        self.closure = None;
    }
}

/// Плеер уничтожили с запущенным таймером — снимаем таймер вместе с
/// замыканием. Без этого замыкание освобождалось, а `setTimeout` или
/// `setInterval` оставался в очереди и стрелял по нему: вебвью писал
/// «closure invoked recursively or after being dropped» (плавала в полном
/// прогоне). `dispose` снимал не все таймеры (автопропуск забыт) и не
/// снимал ничего, если хранилище плеера освобождено раньше него; `Drop`
/// закрывает оба случая. Воспроизведение — `checkPlayerDisposeTimers`.
impl Drop for Timer {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Слушатель события хозяина: имя, на окне ли в фазе перехвата, замыкание.
type HostListener = (&'static str, bool, Closure<dyn FnMut(web_sys::Event)>);

/// Состояние плеера, которое не рисуется: движок, размотка, счётчики.
///
/// Движок под `Rc`: его методы зовутся **вне** заимствования состояния —
/// родной путь шлёт событие `ready` синхронно изнутри `load`, и обработчик
/// снова тянется к состоянию.
#[derive(Default)]
struct Core {
    engine: Option<Rc<Engine>>,
    episode: Option<EpisodeRef>,
    playback: Option<Playback>,
    setup: Option<PlayerSetup>,
    recovery: Option<Recovery>,
    generation: u32,
    /// Секунда последней записи прогресса.
    last_saved: f64,
    /// С этой секунды считаем «нормальное воспроизведение» для прощения сбоев.
    healthy_mark: f64,
    /// Позиция на прошлой проверке сторожа застревания.
    stall_last: f64,
    /// Движок отпущен, пока экран скрыт; здесь — секунда, где остановились.
    released_at: Option<f64>,
    /// Видео в окне PiP вебвью — торможение скрытого окна снято.
    web_pip: bool,
    /// Человек хочет, чтобы играло (было `play` без последующей паузы).
    intent_play: bool,
    /// С какой секунды начата текущая загрузка — для сторожа старта.
    load_start: f64,
    start_watchdog: Timer,
    stall_watchdog: Timer,
    /// Автоскрытие панели.
    autohide: Timer,
    /// Отсчёт карточки следующей серии.
    countdown: Timer,
    /// Крутилка буферизации через 500 мс и «Медленная загрузка» через 10 с.
    buffering: Timer,
    slow: Timer,
    /// Подсказка «Продолжаем с …» держится 5 с.
    resume_hint: Timer,
    /// Когда человек последний раз что-то делал — для счётчика
    /// автопереходов в ядре.
    last_interaction: f64,
    /// Время прошлого щелчка по видео — для двойного щелчка.
    last_click: f64,
    /// Касания (Android): одиночное ждёт 300 мс — не двойное ли.
    tap: Timer,
    /// Подсказка поверх видео («+10 с») гаснет сама.
    osd: Timer,
    /// Начало касания: x, y, время, секунда видео.
    touch: Option<(f64, f64, f64, f64)>,
    /// Свайп начался — касание уже не касание.
    swiping: bool,
    /// Прошлое касание: время и доля ширины — для двойного.
    last_tap: Option<(f64, f64)>,
    /// Серия двойных касаний: время последнего, зона, накопленный сдвиг.
    streak: Option<(f64, rules::TapZone, f64)>,
    /// Последний указатель был касанием — щелчок, который за ним придёт,
    /// уже обработан.
    touched: bool,
    /// Полный экран включён поворотом — поворот и выведет (№32).
    rotated_in: bool,
    /// Запрос полного экрана ушёл, ответа ещё нет.
    fullscreen_pending: bool,
    /// Серию открыли касанием, а признак «только полный экран» ещё не
    /// известен: войти в полный экран, как только приедут настройки.
    want_full: bool,
    /// Слушатели «назад» и поворота от хозяина вебвью.
    host_listeners: Vec<HostListener>,
    /// Слушатель `visibilitychange` на документе.
    hidden_listener: Option<Closure<dyn FnMut(web_sys::Event)>>,
    /// Автопропуск сегмента запрещён до конца серии: «Отмена» или ручная
    /// перемотка внутрь (№15). Опенинг, эндинг.
    skip_banned: [bool; 2],
    /// Плашка автопропуска ждёт 2 с.
    autoskip: Timer,
    /// Ссылка следующей серии уже заказана ядру (№38).
    prefetched: bool,
    /// Media Session вебвью: обработчики и обложка (№35).
    session: session::Session,
    /// Пуск прервала загрузка (`AbortError`) — повторить по `canplay`.
    retry_play: bool,
    /// Долгое нажатие ждёт 500 мс — не ×2 ли (№30).
    press: Timer,
    /// Идёт ×2: скорость, к которой вернуться, когда отпустят палец.
    boosted: Option<f64>,
    /// Кнопка «Разблокировать» показана на 3 с (№31).
    unlock: Timer,
    /// Последним указателем был палец: автоскрытие — `autohide_touch_ms`
    /// (5 с), после мыши и клавиш — `autohide_ms` (`docs/archive/PLAYER-UX.md`, 4.2).
    touch_input: bool,
    /// Пальцы на поверхности (`pointerId`) — для щипка (4.4).
    pointers: Vec<i32>,
    /// Был второй палец: жесты молчат, пока не оторваны все.
    multi: bool,
}

/// Что видно в разметке.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Idle,
    Resolving,
    Loading,
    Playing,
    Paused,
    Buffering,
    Recovering,
    Ended,
    Error,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Resolving => "resolving",
            Self::Loading => "loading",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Buffering => "buffering",
            Self::Recovering => "recovering",
            Self::Ended => "ended",
            Self::Error => "error",
        }
    }
}

/// Хендлы плеера — копируемые, чтобы раздавать их обработчикам.
#[derive(Clone, Copy)]
struct Ctx {
    core: StoredValue<Core, LocalStorage>,
    video: NodeRef<leptos::html::Video>,
    status: RwSignal<Status>,
    error: RwSignal<Option<String>>,
    engine_label: RwSignal<String>,
    quality: RwSignal<u32>,
    /// Сколько шагов восстановления сделано за жизнь плеера — для разметки:
    /// состояние «восстановление» бывает короче любого опроса.
    recoveries: RwSignal<u32>,
    mutations: Mutations,
    ui: chrome::Ui,
    hooks: PlayerHooks,
    active: Signal<bool>,
}

fn log(message: &str) {
    bridge::log("info", &format!("плеер: {message}"));
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

impl Ctx {
    fn video(self) -> Option<web_sys::HtmlVideoElement> {
        self.video.try_get_untracked().flatten()
    }

    fn engine(self) -> Option<Rc<Engine>> {
        self.core
            .try_with_value(|core| core.engine.clone())
            .flatten()
    }

    fn current(self, generation: u32) -> bool {
        self.core
            .try_with_value(|core| core.generation == generation)
            .unwrap_or(false)
    }

    fn set_status(self, status: Status) {
        if self.status.try_get_untracked() != Some(status) {
            let _ = self.status.try_set(status);
        }
    }

    fn policy_every(self) -> f64 {
        self.core
            .try_with_value(|core| {
                core.setup
                    .as_ref()
                    .map(|setup| setup.policy.progress_every_s)
            })
            .flatten()
            .unwrap_or(5.0)
    }

    /// Начинает серию заново: размотка, секунда возобновления, загрузка.
    fn begin(self, episode: EpisodeRef, start: Option<f64>) {
        self.save(true);
        let _ = self.ui.episode.try_set(Some(episode.position));
        let start = start.or(episode.start);
        let Some(generation) = self.core.try_update_value(|core| {
            core.generation += 1;
            core.episode = Some(episode.clone());
            core.playback = None;
            core.recovery = None;
            core.countdown.clear();
            core.resume_hint.clear();
            core.last_saved = 0.0;
            core.released_at = None;
            core.intent_play = true;
            core.start_watchdog.clear();
            core.skip_banned = [false; 2];
            core.autoskip.clear();
            core.prefetched = false;
            core.retry_play = false;
            core.generation
        }) else {
            return;
        };
        self.set_status(Status::Resolving);
        let _ = self.error.try_set(None);
        let ui = self.ui;
        let _ = ui.layout.try_set(None);
        let _ = ui.neighbours.try_set(None);
        let _ = ui.card.try_set(None);
        let _ = ui.card_dismissed.try_set(false);
        let _ = ui.ended.try_set(false);
        let _ = ui.resume_hint.try_set(None);
        let _ = ui.autoskip.try_set(None);
        let _ = ui.started.try_set(false);
        let _ = ui.time.try_set(0.0);
        let _ = ui.duration.try_set(0.0);
        self.buffered_enough();
        log(&format!(
            "серия {}:{}:{}, размотка",
            episode.release_id, episode.source_id, episode.position
        ));
        leptos::task::spawn_local(async move {
            if self.core.try_with_value(|core| core.setup.is_none()) == Some(true)
                && let Ok(setup) = bridge::player_setup().await
            {
                let _ = self.ui.native.try_set(setup.native_controls);
                let _ = self.ui.rate.try_set(setup.settings.rate);
                let _ = self.ui.auto.try_set(setup.settings.auto_quality);
                let _ = self.ui.auto_skip_on.try_set(setup.settings.auto_skip);
                let _ = self.ui.host_pip.try_set(setup.host_pip);
                FULLSCREEN_ONLY.with(|cell| cell.set(setup.fullscreen_only));
                let _ = self.ui.only_full.try_set(fullscreen_only());
                // Касание было, а признак узнали только сейчас: жест ещё
                // действует (в Chromium — 5 с), входим.
                let wanted = self
                    .core
                    .try_update_value(|core| std::mem::take(&mut core.want_full))
                    .unwrap_or(false);
                if wanted
                    && self.ui.only_full.try_get_untracked() == Some(true)
                    && self.ui.fullscreen.try_get_untracked() == Some(chrome::Fullscreen::Off)
                {
                    self.enter_fullscreen();
                }
                let _ = self
                    .ui
                    .skip_step
                    .try_set(f64::from(setup.settings.skip_forward_seconds));
                let _ = self.core.try_update_value(|core| core.setup = Some(setup));
            }
            let explicit = start.is_some();
            let resume = match start {
                Some(second) => Some(second),
                None => {
                    bridge::resume_position(episode.release_id, episode.source_id, episode.position)
                        .await
                        .ok()
                        .flatten()
                }
            };
            let prepared = bridge::prepare_playback(&episode.embed, None, false).await;
            if !self.current(generation) {
                return;
            }
            match prepared {
                Ok(playback) => {
                    self.adopt(playback, true);
                    let second = resume.unwrap_or(0.0);
                    self.load(second, true);
                    bridge::record_watch_start(
                        episode.release_id,
                        episode.source_id,
                        episode.position,
                    );
                    // Продолжаем сразу, без вопроса (вопрос 3); подсказка
                    // «С начала» не останавливает воспроизведение.
                    if !explicit && second > 0.0 {
                        self.show_resume_hint(second);
                    }
                    self.fetch_neighbours(generation, &episode);
                }
                Err(error) => self.fail(
                    &format!("Серия не открылась. {}", error.human()),
                    &format!("размотка: {} ({})", error.message, error.kind),
                ),
            }
        });
    }

    /// Принимает размотку. `fresh_machine` — новая серия: счётчики сбоев с нуля.
    fn adopt(self, playback: Playback, fresh_machine: bool) {
        let quality = playback.quality;
        let mut variants: Vec<u32> = playback.variants.iter().map(|v| v.quality).collect();
        variants.sort_unstable_by(|a, b| b.cmp(a));
        let _ = self.ui.variants.try_set(variants);
        let _ = self.ui.local.try_set(playback.local);
        let lower = playback
            .variants
            .iter()
            .any(|variant| variant.quality < playback.quality);
        let _ = self.core.try_update_value(|core| {
            if fresh_machine || core.recovery.is_none() {
                let limits = core
                    .setup
                    .as_ref()
                    .map(|setup| Limits {
                        media_recover_interval_ms: f64::from(
                            setup.policy.media_recover_interval_ms,
                        ),
                        media_recover_max: setup.policy.media_recover_max,
                        quality_steps_max: setup.policy.quality_steps_max,
                        fresh_reload_max: setup.policy.fresh_reload_max,
                    })
                    .unwrap_or_default();
                core.recovery = Some(Recovery::new(limits, playback.engines.len()));
            }
            if let Some(recovery) = core.recovery.as_mut() {
                recovery.set_lower_available(lower);
            }
            core.playback = Some(playback);
        });
        let _ = self.quality.try_set(quality);
    }

    /// Загружает текущую размотку текущим движком с секунды `start`.
    fn load(self, start: f64, autoplay: bool) {
        let Some(video) = self.video() else {
            return;
        };
        let auto = self.ui.auto.get_untracked();
        let Some(Some((url, engine_name, level))) = self.core.try_with_value(|core| {
            let playback = core.playback.as_ref()?;
            let index = core.recovery.as_ref().map_or(0, Recovery::engine);
            let engine = playback
                .engines
                .get(index)
                .cloned()
                .unwrap_or_else(|| "hls".into());
            // Мастер-плейлист — только hls.js: родной путь переключать
            // уровни по нашей просьбе не умеет (этап 4c).
            match playback.master.as_ref().filter(|_| engine == "hls") {
                Some(master) => Some((
                    master.url.clone(),
                    engine,
                    Some(engine::Level {
                        quality: playback.quality,
                        auto,
                    }),
                )),
                None => Some((playback.url.clone(), engine, None)),
            }
        }) else {
            return;
        };
        let _ = self.ui.master.try_set(level.is_some());
        let engine = match self.engine() {
            Some(engine) => engine,
            None => {
                let engine = Rc::new(Engine::new(&video, move |event| self.on_engine(event)));
                let _ = self
                    .core
                    .try_update_value(|core| core.engine = Some(Rc::clone(&engine)));
                engine
            }
        };
        let _ = self.core.try_update_value(|core| {
            core.healthy_mark = start;
            core.stall_last = -1.0;
            core.released_at = None;
            core.intent_play = autoplay;
        });
        let _ = self.core.try_update_value(|core| core.load_start = start);
        self.set_status(Status::Loading);
        log(&format!("загрузка: движок {engine_name}, с {start:.1} с"));
        engine.load(&url, &engine_name, start, level);
        // Пуск — по событию `ready`: `play()` до подключения MediaSource
        // отменяется самим подключением (AbortError).
    }

    /// Движок готов: пустить, если человек хочет смотреть.
    fn start_when_ready(self) {
        let Some(video) = self.video() else { return };
        let (intent, start) = self
            .core
            .try_with_value(|core| (core.intent_play, core.load_start))
            .unwrap_or((false, 0.0));
        if !intent {
            self.set_status(Status::Paused);
            return;
        }
        // Отказ автозапуска — не ошибка: человек нажмёт сам. Промис
        // дожидаемся, иначе отказ всплывёт необработанным.
        if let Ok(promise) = video.play() {
            leptos::task::spawn_local(async move {
                if let Err(error) = wasm_bindgen_futures::JsFuture::from(promise).await {
                    let name = js_sys::Reflect::get(&error, &JsValue::from_str("name"))
                        .ok()
                        .and_then(|name| name.as_string())
                        .unwrap_or_default();
                    // `AbortError` — пуск прервала сама загрузка (перемотка к
                    // секунде возобновления на медленной сети), а не отказ
                    // человеку: пускаем ещё раз, когда данные будут.
                    if name == "AbortError" {
                        let _ = self.core.try_update_value(|core| core.retry_play = true);
                        log("автозапуск прерван загрузкой — повторим, когда будут данные");
                        // `canplay` мог прийти раньше отказа — тогда сразу.
                        self.retry_play();
                    } else {
                        log(&format!("автозапуск отклонён: {error:?}"));
                    }
                }
            });
        }
        self.arm_start_watchdog(start);
    }

    /// Повтор пуска, прерванного загрузкой, — если человек всё ещё хочет
    /// смотреть.
    fn retry_play(self) {
        if self.core.try_with_value(|core| core.retry_play) != Some(true) {
            return;
        }
        let Some(video) = self.video() else { return };
        // Данных ещё нет — ждём следующего `canplay` или `progress`.
        if video.ready_state() < 3 {
            return;
        }
        let _ = self.core.try_update_value(|core| core.retry_play = false);
        if video.paused() {
            log("повторный пуск после прерванного");
            if let Ok(promise) = video.play() {
                leptos::task::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                });
            }
        }
    }

    /// Сторож старта: после `play` позиция обязана сдвинуться.
    fn arm_start_watchdog(self, start: f64) {
        let ms = self
            .core
            .try_with_value(|core| {
                core.setup
                    .as_ref()
                    .map(|setup| setup.policy.start_watchdog_ms)
            })
            .flatten()
            .unwrap_or(5_000);
        let _ = self.core.try_update_value(|core| {
            core.start_watchdog.start(ms, false, move || {
                let Some(video) = self.video() else { return };
                if !video.paused() && video.current_time() <= start + 0.05 {
                    self.fault(Fault::StartTimeout, "старт не сдвинулся");
                }
            });
        });
    }

    /// Сторож застревания: играем, позиция стоит, буфера нет, сеть есть.
    fn arm_stall_watchdog(self) {
        let ms = self
            .core
            .try_with_value(|core| core.setup.as_ref().map(|setup| setup.policy.stall_check_ms))
            .flatten()
            .unwrap_or(5_000);
        let _ = self.core.try_update_value(|core| {
            if core.stall_watchdog.id.is_some() {
                return;
            }
            core.stall_watchdog.start(ms, true, move || {
                let Some(video) = self.video() else { return };
                let now = video.current_time();
                let previous = self
                    .core
                    .try_update_value(|core| std::mem::replace(&mut core.stall_last, now))
                    .unwrap_or(-1.0);
                let offline = bridge::offline().get_untracked();
                if video.paused() || offline || video.ready_state() >= 3 {
                    return;
                }
                if (now - previous).abs() < 0.05 {
                    self.fault(Fault::Stall, "позиция стоит без буфера");
                }
            });
        });
    }

    fn on_engine(self, event: EngineEvent) {
        match event.kind.as_str() {
            "ready" => {
                let label = if event.engine == "hls" {
                    format!("hls {} {}", event.version, event.media_source)
                } else {
                    event.engine.clone()
                };
                let _ = self.engine_label.try_set(event.engine.clone());
                log(&format!(
                    "движок готов: {label}, качеств {}, живых hls.js {}",
                    event.levels,
                    engine::live_engines()
                ));
                self.start_when_ready();
            }
            "level" => {
                let _ = self.ui.level.try_set(event.quality);
                log(&format!(
                    "уровень: {}p{}",
                    event.quality,
                    if event.auto { ", «Авто»" } else { "" }
                ));
            }
            "worker" => log(&format!(
                "первый фрагмент в буфере: hls.js {}, перепаковка {}",
                event.version,
                if event.worker {
                    "в воркере"
                } else {
                    "в главном потоке"
                }
            )),
            "resumed" => log(
                "загрузка возобновлена: ManagedMediaSource её остановил (endstreaming), а видео хочет играть",
            ),
            // 403/404/410 на сегменте — ссылка мертва (так протухает
            // подпись kodik, замер K2). hls.js считает это нефатальным и
            // повторяет тот же адрес бесконечно, а плеер стоит: замер на
            // фикстуре — 18 с до сторожа застревания. Разматываем сразу.
            "error" if !event.fatal && event.fault == "network" && dead_link(event.status) => {
                self.fault(
                    Fault::Network,
                    &format!("{} (HTTP {})", event.details, event.status),
                );
            }
            "error" if !event.fatal => {
                // Остальные нефатальные hls.js лечит сам; в лог — чтобы
                // видеть, что лечил.
                log(&format!(
                    "нефатальная ошибка движка: {} {} (HTTP {})",
                    event.fault, event.details, event.status
                ));
            }
            "error" => {
                let fault = match event.fault.as_str() {
                    "network" => Fault::Network,
                    "media" => Fault::Media,
                    _ => Fault::Other,
                };
                let details = if event.status > 0 {
                    format!("{} (HTTP {})", event.details, event.status)
                } else {
                    event.details.clone()
                };
                self.fault(fault, &details);
            }
            _ => {}
        }
    }

    /// Сбой: спросить машину восстановления и выполнить шаг.
    fn fault(self, fault: Fault, details: &str) {
        if self.status.try_get_untracked() == Some(Status::Error) {
            return;
        }
        let Some(video) = self.video() else { return };
        let second = video.current_time();
        let Some(Some(step)) = self.core.try_update_value(|core| {
            core.start_watchdog.clear();
            core.recovery
                .as_mut()
                .map(|recovery| recovery.on_fault(fault, now_ms()))
        }) else {
            return;
        };
        log(&format!(
            "сбой {fault:?} на {second:.1} с ({details}) → {step:?}"
        ));
        let _ = self.recoveries.try_update(|count| *count += 1);
        let intent = self
            .core
            .try_with_value(|core| core.intent_play)
            .unwrap_or(true);
        match step {
            Step::RecoverMedia => {
                self.set_status(Status::Recovering);
                if let Some(engine) = self.engine() {
                    engine.recover_media();
                }
            }
            Step::Nudge => {
                if let Some(engine) = self.engine() {
                    engine.nudge(second);
                }
            }
            Step::LowerQuality => {
                let quality = self.quality.get_untracked().saturating_sub(1);
                self.reprepare(Some(quality), false, second, intent);
            }
            Step::Reload => {
                let quality = self.quality.get_untracked();
                self.reprepare(Some(quality), true, second, intent);
            }
            Step::NextEngine => {
                self.set_status(Status::Recovering);
                self.load(second, intent);
            }
            Step::GiveUp => self.fail(
                "Видео не загрузилось. Попробуйте ещё раз или другую озвучку",
                details,
            ),
        }
    }

    /// Повторная размотка: ниже качеством или в обход кэша — и с той же секунды.
    fn reprepare(self, max_quality: Option<u32>, fresh: bool, second: f64, autoplay: bool) {
        let Some(Some((generation, embed))) = self.core.try_with_value(|core| {
            core.episode
                .as_ref()
                .map(|episode| (core.generation, episode.embed.clone()))
        }) else {
            return;
        };
        self.set_status(Status::Recovering);
        leptos::task::spawn_local(async move {
            let prepared = bridge::prepare_playback(&embed, max_quality, fresh).await;
            if !self.current(generation) {
                return;
            }
            match prepared {
                Ok(playback) => {
                    log(&format!("перемотано заново: {}p", playback.quality));
                    self.adopt(playback, false);
                    self.load(second, autoplay);
                }
                Err(error) => self.fault(Fault::Network, &error.message),
            }
        });
    }

    /// Ошибка, на которой плеер сдался. `title` — человеку, коротко и что
    /// делать; `technical` — коды движка и ядра, в «Подробности» и в лог
    /// («fragLoadError (HTTP 403)» в заголовке ничего читателю не говорит).
    fn fail(self, title: &str, technical: &str) {
        log(&format!("ошибка: {title} — {technical}"));
        let _ = self.core.try_update_value(|core| {
            core.start_watchdog.clear();
            core.stall_watchdog.clear();
        });
        self.set_status(Status::Error);
        self.buffered_enough();
        let details = self
            .core
            .try_with_value(|core| {
                let engine = core
                    .playback
                    .as_ref()
                    .and_then(|playback| {
                        let index = core.recovery.as_ref().map_or(0, Recovery::engine);
                        playback.engines.get(index).cloned()
                    })
                    .unwrap_or_default();
                let episode = core
                    .episode
                    .as_ref()
                    .map(|e| format!("{}:{}:{}", e.release_id, e.source_id, e.position))
                    .unwrap_or_default();
                // Без адресов: в них сессионный токен прокси.
                format!(
                    "{technical}\nсерия {episode}, движок {engine}, качество {}p, шагов восстановления {}",
                    self.quality.get_untracked(),
                    self.recoveries.get_untracked()
                )
            })
            .unwrap_or_default();
        let _ = self.ui.details.try_set(details);
        let _ = self.error.try_set(Some(title.to_owned()));
        bridge::keep_awake(false);
        let _ = self.ui.visible.try_set(true);
    }

    /// «Повторить» с экрана ошибки — с той же секунды.
    fn retry(self) {
        let second = self
            .video()
            .map(|video| video.current_time())
            .unwrap_or(0.0);
        if let Some(Some(episode)) = self.core.try_with_value(|core| core.episode.clone()) {
            self.begin(episode, Some(second));
        }
    }

    /// Номер текущей серии.
    fn position(self) -> Option<i32> {
        self.core
            .try_with_value(|core| core.episode.as_ref().map(|episode| episode.position))
            .flatten()
    }

    /// Название релиза для верхней полосы.
    fn title(self) -> String {
        self.core
            .try_with_value(|core| core.episode.as_ref().map(|episode| episode.title.clone()))
            .flatten()
            .unwrap_or_default()
    }

    fn show_resume_hint(self, second: f64) {
        let _ = self.ui.resume_hint.try_set(Some(second));
        let _ = self.core.try_update_value(|core| {
            core.resume_hint
                .start(rules::RESUME_HINT_MS, false, move || {
                    let _ = self.ui.resume_hint.try_set(None);
                });
        });
    }

    /// Соседи серии от ядра: предыдущая, следующая, в какой озвучке, с
    /// отсчётом ли и не пора ли спросить «Вы ещё смотрите?».
    fn fetch_neighbours(self, generation: u32, episode: &EpisodeRef) {
        let (release, voiceover, source, position) = (
            episode.release_id,
            episode.voiceover_id,
            episode.source_id,
            episode.position,
        );
        leptos::task::spawn_local(async move {
            let neighbours = bridge::episode_neighbours(release, voiceover, source, position).await;
            if !self.current(generation) {
                return;
            }
            match neighbours {
                Ok(neighbours) => {
                    let _ = self.ui.neighbours.try_set(Some(neighbours));
                }
                Err(error) => log(&format!("соседи серии не пришли: {}", error.message)),
            }
        });
    }

    /// Пишет прогресс. Без `force` — не чаще раза в `progress_every_s`.
    fn save(self, force: bool) {
        let Some(video) = self.video() else { return };
        let second = video.current_time();
        let every = self.policy_every();
        let Some(Some(episode)) = self.core.try_update_value(|core| {
            // Отпущенный движок показывает ноль — это не прогресс.
            if core.released_at.is_some() || core.playback.is_none() {
                return None;
            }
            if !force && (second - core.last_saved).abs() < every {
                return None;
            }
            core.last_saved = second;
            core.episode.clone()
        }) else {
            return;
        };
        if second <= 0.0 {
            return;
        }
        let duration = video.duration();
        let mutations = self.mutations;
        let (release, source) = (episode.release_id, episode.source_id);
        bridge::remember_progress(
            episode.release_id,
            episode.source_id,
            episode.position,
            episode.voiceover_id,
            second,
            duration.is_finite().then_some(duration),
            episode.title,
            episode.image,
            move |mark| mutations.progress(release, source, mark),
        );
    }

    /// Экран скрыт: прогресс, пауза, движок отпускается. PiP — исключение.
    fn hide(self) {
        let Some(video) = self.video() else { return };
        if picture_in_picture(&video) {
            log("экран скрыт, но видео в PiP — играет дальше");
            return;
        }
        if self
            .core
            .try_with_value(|core| core.playback.is_none())
            .unwrap_or(true)
        {
            return;
        }
        self.save(true);
        self.exit_fullscreen();
        let _ = self.ui.menu.try_set(false);
        let second = video.current_time();
        let _ = video.pause();
        let _ = self.core.try_update_value(|core| {
            core.released_at = Some(second);
            core.start_watchdog.clear();
            core.stall_watchdog.clear();
        });
        if let Some(engine) = self.engine() {
            engine.unload();
        }
        bridge::keep_awake(false);
        self.session_release();
        self.set_status(Status::Idle);
        log(&format!("экран скрыт: движок отпущен на {second:.1} с"));
    }

    /// Экран снова показан: источник загружается с той же секунды, на паузе.
    fn show(self) {
        let Some(Some(second)) = self.core.try_with_value(|core| core.released_at) else {
            return;
        };
        let stale = self
            .core
            .try_with_value(|core| {
                core.playback
                    .as_ref()
                    .is_some_and(|playback| recovery::stale(now_ms(), playback.stale_after))
            })
            .unwrap_or(false);
        log(&format!("экран показан: загрузка с {second:.1} с"));
        if stale {
            let quality = self.quality.get_untracked();
            self.reprepare(Some(quality), true, second, false);
        } else {
            self.load(second, false);
        }
    }

    /// Плеер уничтожен вместе с экраном.
    fn dispose(self) {
        self.save(true);
        bridge::keep_awake(false);
        if self.core.try_with_value(|core| core.web_pip) == Some(true) {
            bridge::background_playback(false);
        }
        self.session_release();
        // Театр держит атрибут на `<html>` и полный экран окна — их
        // уничтожение плеера обязано вернуть.
        if self.ui.fullscreen.try_get_untracked() == Some(chrome::Fullscreen::Theatre) {
            self.exit_fullscreen();
        }
        let listener = self.core.try_update_value(|core| {
            core.start_watchdog.clear();
            core.stall_watchdog.clear();
            core.autohide.clear();
            core.countdown.clear();
            core.buffering.clear();
            core.slow.clear();
            core.resume_hint.clear();
            core.tap.clear();
            core.osd.clear();
            core.autoskip.clear();
            core.generation += 1;
            core.hidden_listener.take()
        });
        // Слушатели хозяина — на окне и документе: снять, иначе мёртвый
        // плеер ловил бы чужую «назад».
        let host = self
            .core
            .try_update_value(|core| std::mem::take(&mut core.host_listeners))
            .unwrap_or_default();
        if let Some(window) = web_sys::window() {
            for (name, capture, listener) in host {
                let callback = listener.as_ref().unchecked_ref();
                if capture {
                    let _ =
                        window.remove_event_listener_with_callback_and_bool(name, callback, true);
                } else if let Some(document) = window.document() {
                    let _ = document.remove_event_listener_with_callback(name, callback);
                }
            }
        }
        if let (Some(Some(listener)), Some(document)) =
            (listener, web_sys::window().and_then(|w| w.document()))
        {
            let _ = document.remove_event_listener_with_callback(
                "visibilitychange",
                listener.as_ref().unchecked_ref(),
            );
        }
        // Последняя ссылка на движок: `Drop` зовёт `destroy()`.
        let engine = self
            .core
            .try_update_value(|core| core.engine.take())
            .flatten();
        drop(engine);
        log(&format!(
            "плеер закрыт, живых hls.js {}",
            engine::live_engines()
        ));
    }

    // ── события <video> ──

    fn on_play(self) {
        let _ = self.core.try_update_value(|core| core.intent_play = true);
        let stale = self
            .core
            .try_with_value(|core| {
                core.released_at.is_none()
                    && core
                        .playback
                        .as_ref()
                        .is_some_and(|playback| recovery::stale(now_ms(), playback.stale_after))
            })
            .unwrap_or(false);
        if stale && let Some(video) = self.video() {
            // Пуск после долгой паузы: ссылка могла протухнуть (замер K2).
            log("пуск после паузы дольше срока ссылки — размотка заново");
            let quality = self.quality.get_untracked();
            self.reprepare(Some(quality), true, video.current_time(), true);
        }
    }

    fn on_playing(self) {
        self.set_status(Status::Playing);
        let _ = self.ui.started.try_set(true);
        let _ = self.ui.paused.try_set(false);
        let _ = self.ui.ended.try_set(false);
        self.buffered_enough();
        self.poke();
        let _ = self
            .core
            .try_update_value(|core| core.start_watchdog.clear());
        self.arm_stall_watchdog();
        bridge::keep_awake(true);
        self.session_playing(true);
    }

    fn on_pause(self) {
        if matches!(
            self.status.try_get_untracked(),
            // Смена источника тоже присылает `pause` — это не решение человека.
            Some(
                Status::Error
                    | Status::Idle
                    | Status::Recovering
                    | Status::Loading
                    | Status::Resolving
            )
        ) {
            return;
        }
        let _ = self.core.try_update_value(|core| core.intent_play = false);
        self.set_status(Status::Paused);
        let _ = self.ui.paused.try_set(true);
        let _ = self.ui.visible.try_set(true);
        self.save(true);
        bridge::keep_awake(false);
        self.session_playing(false);
    }

    fn web_pip(self, on: bool) {
        let _ = self.core.try_update_value(|core| core.web_pip = on);
        log(&format!(
            "PiP вебвью: {}",
            if on { "в окне" } else { "обратно" }
        ));
        bridge::background_playback(on);
    }

    fn on_ended(self) {
        self.set_status(Status::Ended);
        let _ = self.ui.paused.try_set(true);
        self.save(true);
        bridge::keep_awake(false);
        self.finish();
    }

    fn on_time(self) {
        let Some(video) = self.video() else { return };
        let second = video.current_time();
        let _ = self.ui.time.try_set(second);
        let buffered = video.buffered();
        let ahead = (0..buffered.length())
            .filter_map(|index| {
                let (start, end) = (buffered.start(index).ok()?, buffered.end(index).ok()?);
                (start <= second + 0.5).then_some(end)
            })
            .fold(0.0_f64, f64::max);
        let _ = self.ui.buffered.try_set(ahead);
        // Готовность — по `readyState`, а не по самому `timeupdate`: он
        // приходит и посреди перемотки, когда данных ещё нет.
        if video.ready_state() >= 3 && !video.seeking() {
            self.buffered_enough();
        }
        self.check_card(second);
        self.check_autoskip(second);
        self.check_prefetch(second);
        let _ = self.core.try_update_value(|core| {
            if second - core.healthy_mark >= recovery::HEALTHY_AFTER_SECONDS {
                core.healthy_mark = second;
                if let Some(recovery) = core.recovery.as_mut() {
                    recovery.healthy();
                }
            }
        });
        self.save(false);
    }

    /// Догрузка буфера — только полоса на шкале, без записи прогресса.
    fn on_time_quiet(self) {
        self.retry_play();
        let Some(video) = self.video() else { return };
        let second = video.current_time();
        let buffered = video.buffered();
        let ahead = (0..buffered.length())
            .filter_map(|index| {
                let (start, end) = (buffered.start(index).ok()?, buffered.end(index).ok()?);
                (start <= second + 0.5).then_some(end)
            })
            .fold(0.0_f64, f64::max);
        let _ = self.ui.buffered.try_set(ahead);
    }

    fn on_metadata(self) {
        let Some(video) = self.video() else { return };
        let rate = self
            .core
            .try_with_value(|core| core.setup.as_ref().map(|setup| setup.settings.rate))
            .flatten()
            .unwrap_or(1.0);
        video.set_default_playback_rate(rate);
        video.set_playback_rate(rate);
        // hls.js ставит `startPosition` с первым фрагментом; на медленном
        // устройстве до него видно 0:00. Секунду ставим сразу.
        let start = self
            .core
            .try_with_value(|core| core.load_start)
            .unwrap_or(0.0);
        if start > 0.0 && video.current_time() < 0.1 {
            video.set_current_time(start);
        }
    }

    fn on_duration(self) {
        let Some(video) = self.video() else { return };
        let duration = video.duration();
        if !duration.is_finite() || duration <= 0.0 {
            return;
        }
        let _ = self.ui.duration.try_set(duration);
        self.session_position();
        let Some(Some((generation, episode, skip))) = self.core.try_with_value(|core| {
            let playback = core.playback.as_ref()?;
            Some((core.generation, core.episode.clone()?, playback.skip))
        }) else {
            return;
        };
        leptos::task::spawn_local(async move {
            let layout = bridge::playback_layout(
                episode.release_id,
                episode.source_id,
                episode.position,
                skip,
                duration,
            )
            .await;
            if let Ok(layout) = layout
                && self.current(generation)
            {
                let _ = self.ui.layout.try_set(Some(layout));
            }
        });
    }
}

/// Ответ, после которого тот же адрес повторять бесполезно: ссылка мертва.
fn dead_link(status: u16) -> bool {
    matches!(status, 403 | 404 | 410)
}

/// Видео сейчас в отдельном окне PiP.
fn picture_in_picture(video: &web_sys::HtmlVideoElement) -> bool {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let element = js_sys::Reflect::get(&document, &JsValue::from_str("pictureInPictureElement"))
        .unwrap_or(JsValue::NULL);
    element.loose_eq(video)
}

/// Плеер серии.
///
/// Своя панель там, где ядро сняло родные контролы (`native_controls`), —
/// сейчас на macOS. Кнопка полного экрана в родных контролах есть только
/// потому, что Fullscreen API включает `src-tauri/src/fullscreen.rs`.
#[component]
pub fn Player(episode: Signal<Option<EpisodeRef>>, hooks: PlayerHooks) -> impl IntoView {
    let active = is_active();
    let ctx = Ctx {
        core: StoredValue::new_local(Core::default()),
        video: NodeRef::new(),
        status: RwSignal::new(Status::Idle),
        error: RwSignal::new(None),
        engine_label: RwSignal::new(String::new()),
        quality: RwSignal::new(0),
        recoveries: RwSignal::new(0),
        mutations: expect_context::<Mutations>(),
        ui: chrome::Ui::new(),
        hooks,
        active,
    };
    let ui = ctx.ui;

    // Новая серия (или та же с новым билетом) — начать заново.
    Effect::new(move |previous: Option<Option<EpisodeRef>>| {
        let wanted = episode.get();
        if let Some(wanted) = wanted.clone()
            && previous.flatten().as_ref() != Some(&wanted)
        {
            // Видео смонтировано тем же проходом: начинаем в микрозадаче,
            // когда `NodeRef` уже заполнен.
            let start = wanted.clone();
            queue_microtask(move || {
                let reveal = start.reveal;
                ctx.begin(start, None);
                ctx.focus();
                if reveal {
                    ctx.reveal();
                }
                // Плеера на странице нет — серия открывается сразу в полном
                // экране. Тем же проходом, что и касание: без жеста
                // `requestFullscreen` отклоняют, и тогда остаётся театр.
                if ui.fullscreen.get_untracked() == chrome::Fullscreen::Off {
                    if ui.only_full.get_untracked() {
                        ctx.enter_fullscreen();
                    } else {
                        let _ = ctx.core.try_update_value(|core| core.want_full = true);
                    }
                }
            });
        }
        wanted
    });

    // Экран не размонтируется (ADR-011): уход ставит паузу и отпускает
    // движок, возврат загружает источник с той же секунды.
    Effect::new(move |previous: Option<bool>| {
        let on = active.get();
        match previous {
            Some(true) if !on => ctx.hide(),
            Some(false) if on => ctx.show(),
            _ => {}
        }
        on
    });

    // Сеть вернулась — дозапросить с текущей секунды (№26).
    let offline = bridge::offline();
    Effect::new(move |previous: Option<bool>| {
        let now = offline.get();
        if previous == Some(true) && !now {
            ctx.online_again();
        }
        now
    });

    // Окно свернули или закрыли — прогресс пишется сразу: дальше может не
    // быть ни одного события.
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            let hidden = web_sys::window()
                .and_then(|window| window.document())
                .is_some_and(|document| document.hidden());
            if hidden {
                ctx.save(true);
            }
        });
        let _ = document.add_event_listener_with_callback(
            "visibilitychange",
            listener.as_ref().unchecked_ref(),
        );
        ctx.core
            .update_value(|core| core.hidden_listener = Some(listener));
    }

    // Клавиши и полный экран — на окне и документе; отвечает только плеер
    // показанного экрана (§4.6, §4.11).
    let keys = window_event_listener(leptos::ev::keydown, move |event| ctx.on_key(&event));
    let fullscreen = window_event_listener_untyped("fullscreenchange", move |_| {
        ctx.on_fullscreen_change();
    });
    // Окно закрывают — последняя возможность записать секунду.
    let closing = window_event_listener_untyped("pagehide", move |_| ctx.save(true));
    on_cleanup(move || {
        keys.remove();
        fullscreen.remove();
        closing.remove();
    });

    ctx.listen_host();
    on_cleanup(move || ctx.dispose());

    view! {
        <div
            class="player"
            tabindex="0"
            node_ref=ui.container
            data-player=""
            data-player-state=move || ctx.status.get().name()
            data-player-engine=move || ctx.engine_label.get()
            data-player-quality=move || ctx.quality.get().to_string()
            data-player-local=move || ui.local.get().then_some("")
            data-player-fit=move || ui.fit.get().attr()
            data-player-position=move || episode.get().map(|episode| episode.position.to_string())
            data-player-pip=move || ui.pip.get().then_some("")
            data-player-locked=move || ui.locked.get().then_some("")
            data-player-auto=move || (ui.master.get() && ui.auto.get()).then_some("")
            data-player-level=move || (ui.level.get() > 0).then(|| ui.level.get().to_string())
            data-player-recoveries=move || ctx.recoveries.get().to_string()
            data-player-fullscreen=move || ui.fullscreen.get().attr()
            data-player-native=move || ui.native.get().then_some("")
            data-player-only-full=move || ui.only_full.get().then_some("")
            data-chrome=move || if ui.visible.get() { "visible" } else { "hidden" }
            aria-label="Плеер"
            // Контекстное меню голого видео разворачивает его в родной
            // полный экран без надстроек (замер M2) — не даём (№42).
            on:contextmenu=move |event: web_sys::MouseEvent| {
                if !ui.native.get_untracked() {
                    event.prevent_default();
                }
            }
            on:dblclick=move |event: web_sys::MouseEvent| {
                if !ui.native.get_untracked() {
                    event.prevent_default();
                }
            }
            // Только мышь и перо. У касания `pointerleave` приходит сразу
            // после того, как палец оторван, и прятал панель через 0,5 с
            // после касания, которое её показало («появляются и сразу
            // пропадают», телефон 2026-11-08); `pointermove` дрожащего
            // пальца показывал её мимо логики касаний. Касание ведёт
            // поверхность (`touch_down`/`touch_up`).
            on:pointermove=move |event: web_sys::PointerEvent| {
                if event.pointer_type() != "touch" {
                    // Указатель над видео, а не над панелью: флаг «над
                    // панелью» снимается и здесь. Свой `pointerleave` панель
                    // теряла (быстрый уход, синтетические события), флаг
                    // застревал в `true`, и панель не пряталась уже никогда —
                    // самопроверка ловила это изредка (2026-11-08).
                    let over_chrome = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                        .and_then(|target| target.closest(".player-chrome").ok().flatten())
                        .is_some();
                    if !over_chrome {
                        let _ = ctx.ui.over_chrome.try_set(false);
                    }
                    let _ = ctx.core.try_update_value(|core| core.touch_input = false);
                    ctx.poke();
                }
            }
            on:pointerleave=move |event: web_sys::PointerEvent| {
                if event.pointer_type() != "touch" {
                    ctx.leave();
                }
            }
            on:pointerdown=move |event: web_sys::PointerEvent| {
                // Касание кнопок панели продлевает её показ — раньше это
                // делал `pointermove`, у касания его больше не слушаем.
                // Касание самого видео решает поверхность.
                let on_video = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    .and_then(|target| target.closest(".player-surface").ok().flatten())
                    .is_some();
                // Касание полосы мимо кнопки — тоже сюда: панель не прячется,
                // а продлевается (4.1), и таймер — пальцевый (4.2).
                if event.pointer_type() == "touch" && ctx.ui.visible.get_untracked() && !on_video
                {
                    let _ = ctx.core.try_update_value(|core| core.touch_input = true);
                    ctx.poke();
                }
                chrome::close_menu_outside(ctx, &event);
            }
        >
            <video
                class="player-video"
                node_ref=ctx.video
                controls=move || ui.native.get()
                // Прозрачная заглушка: без `poster` Android WebView рисует
                // до первого кадра свою серую плашку с кнопкой ▶. Пока кадра
                // нет, плеер показывает свой экран загрузки (`player-veil`).
                poster="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7"
                playsinline=true
                on:play=move |_| ctx.on_play()
                on:playing=move |_| ctx.on_playing()
                on:pause=move |_| ctx.on_pause()
                on:waiting=move |_| {
                    ctx.set_status(Status::Buffering);
                    ctx.on_waiting();
                }
                on:ended=move |_| ctx.on_ended()
                // PiP вебвью (macOS): пока видео в окне PiP, скрытое окно
                // приложения не тормозится (`throttling.rs`).
                on:enterpictureinpicture=move |_: web_sys::Event| ctx.web_pip(true)
                on:leavepictureinpicture=move |_: web_sys::Event| ctx.web_pip(false)
                on:seeking=move |event| {
                    let waiting = event
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::HtmlVideoElement>().ok())
                        .is_some_and(|video| video.ready_state() < 3 && !video.paused());
                    if waiting {
                        ctx.on_waiting();
                    }
                }
                on:canplay=move |_| {
                    ctx.buffered_enough();
                    ctx.retry_play();
                }
                on:timeupdate=move |_| ctx.on_time()
                on:progress=move |_| ctx.on_time_quiet()
                on:loadedmetadata=move |_| ctx.on_metadata()
                on:durationchange=move |_| ctx.on_duration()
                on:volumechange=move |event| {
                    if let Some(video) = event.target().and_then(|t| t.dyn_into::<web_sys::HtmlVideoElement>().ok()) {
                        let _ = ui.volume.try_set(video.volume());
                        let _ = ui.muted.try_set(video.muted());
                    }
                }
                on:ratechange=move |event| {
                    if let Some(video) = event.target().and_then(|t| t.dyn_into::<web_sys::HtmlVideoElement>().ok()) {
                        let _ = ui.rate.try_set(video.playback_rate());
                    }
                    ctx.session_position();
                }
            />
            <chrome::PlayerLayers ctx=ctx />
        </div>
    }
}
