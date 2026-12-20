//! Своя панель плеера и всё, что над видео (ADR-017, `docs/PLAYER.md`
//! §4.8–4.12): шкала, нижний ряд, меню, панели серий и озвучки, пропуск,
//! карточка следующей серии, конец серии, ошибка, «нет сети», полный экран
//! и театр, автоскрытие, клавиши.
//!
//! Решения с политикой — пороги конца серии, следующая серия, «Вы ещё
//! смотрите?» — приходят из ядра; здесь только механика и разметка.
//!
//! Слои снизу вверх (§4.8): видео → поверхность щелчков → крутилка →
//! панель → надстройки (пропуск, карточка, подсказка) → панели и экраны.
//! Надстройки — над панелью (`docs/archive/PLAYER-UX.md`, 1.1): под её градиентом
//! светлая кнопка карточки выглядела серой, как выключенная.
//! Панель прячется через `opacity` и `pointer-events`, не через
//! `visibility`: кнопки остаются в порядке фокуса, и `:focus-within`
//! возвращает её.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::rules::{self, KeyAction};
use super::{Ctx, Status, log, now_ms};
use crate::bridge::{self, Episode, EpisodeMark, EpisodeNeighbours, PlaybackLayout, Voiceover};
use crate::icon::{Icon, IconSize};

/// Что приходит от экрана релиза: серии, озвучки и как переключиться.
#[derive(Clone, Copy)]
pub struct PlayerHooks {
    pub episodes: Signal<Vec<Episode>>,
    pub marks: Signal<Vec<EpisodeMark>>,
    pub voiceovers: Signal<Vec<Voiceover>>,
    pub voiceover_id: Signal<Option<i64>>,
    /// Включить серию: номер и включил ли её автопереход.
    pub on_episode: Callback<(i32, bool)>,
    /// Сменить озвучку: озвучка, источник (если известен), серия, секунда.
    pub on_voiceover: Callback<(i64, Option<i64>, i32, f64)>,
    /// Рядом с плеером стоит колонка «Серии» с выбором озвучки — страница
    /// релиза в три колонки. Тогда кнопок «Озвучка» и «Серии» в панели нет
    /// (`docs/archive/PLAYER-UX.md`, 2.5).
    pub beside_column: Signal<bool>,
}

/// Полный экран плеера.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fullscreen {
    Off,
    /// Полный экран элемента — контейнер `.player` (основной путь).
    Element,
    /// Театр: контейнер на всё окно и полный экран окна (§4.9).
    Theatre,
}

impl Fullscreen {
    pub(super) fn attr(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Element => Some("element"),
            Self::Theatre => Some("theatre"),
        }
    }
}

/// Что показывает меню: всё (⚙), только скорость или только качество.
/// На телефоне шестерёнки нет — качество и скорость открываются своими
/// кнопками наверху (`docs/archive/PLAYER-UX.md`, 3.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuKind {
    Settings,
    Speed,
    Quality,
}

impl MenuKind {
    fn title(self) -> &'static str {
        match self {
            Self::Settings => "Настройки",
            Self::Speed => "Скорость",
            Self::Quality => "Качество",
        }
    }

    fn attr(self) -> &'static str {
        match self {
            Self::Settings => "",
            Self::Speed => "speed",
            Self::Quality => "quality",
        }
    }
}

/// Панель поверх видео.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Episodes,
    Voiceover,
    /// Справка по клавишам «?» (№40).
    Help,
}

/// Состояние, которое рисуется. Сигналы копируемы — раздаются обработчикам.
#[derive(Clone, Copy)]
pub struct Ui {
    /// Номер серии в плеере. Сигналом: верхняя строка полного экрана,
    /// экран загрузки и панель «Серии» рисуют текущую серию, а само
    /// состояние плеера (`core.episode`) — не реактивное. Без него строка
    /// обновлялась только попутно, от записи прогресса прежней серии.
    pub episode: RwSignal<Option<i32>>,
    pub native: RwSignal<bool>,
    pub time: RwSignal<f64>,
    pub duration: RwSignal<f64>,
    pub buffered: RwSignal<f64>,
    pub paused: RwSignal<bool>,
    pub volume: RwSignal<f64>,
    pub muted: RwSignal<bool>,
    pub rate: RwSignal<f64>,
    /// Панель видна.
    pub visible: RwSignal<bool>,
    /// Курсор над панелью — она не прячется.
    pub over_chrome: RwSignal<bool>,
    /// Перетаскивание бегунка: доля, куда тянут.
    pub dragging: RwSignal<Option<f64>>,
    /// Наведение на шкалу: доля под курсором.
    pub hover: RwSignal<Option<f64>>,
    pub menu: RwSignal<bool>,
    pub pane: RwSignal<Option<Pane>>,
    pub fullscreen: RwSignal<Fullscreen>,
    /// Время показывает остаток, а не пройденное.
    pub remaining: RwSignal<bool>,
    pub layout: RwSignal<Option<PlaybackLayout>>,
    pub neighbours: RwSignal<Option<EpisodeNeighbours>>,
    /// Карточка следующей серии показана; число — секунды отсчёта (если идёт).
    pub card: RwSignal<Option<Option<u32>>>,
    /// «Досмотреть титры»: карточка этой серии больше не появляется.
    pub card_dismissed: RwSignal<bool>,
    /// Экран «Серия закончилась».
    pub ended: RwSignal<bool>,
    /// Подсказка «Продолжаем с 12:34 · С начала».
    pub resume_hint: RwSignal<Option<f64>>,
    pub buffering: RwSignal<bool>,
    pub slow: RwSignal<bool>,
    /// Подробности ошибки для «Подробностей».
    pub details: RwSignal<String>,
    pub variants: RwSignal<Vec<u32>>,
    /// Играет скачанный файл: качество одно, выбирать нечего (этап 4a).
    pub local: RwSignal<bool>,
    /// Загружен мастер-плейлист: качество меняется без перезагрузки, есть
    /// «Авто» (этап 4c).
    pub master: RwSignal<bool>,
    /// «Авто» выбрано (настройка `auto_quality`).
    pub auto: RwSignal<bool>,
    /// Какой уровень играет на деле — высота кадра; 0 — ещё неизвестно.
    pub level: RwSignal<u32>,
    /// Плашка автопропуска: какой сегмент сейчас будет пропущен (№15).
    pub autoskip: RwSignal<Option<rules::Segment>>,
    /// Масштаб кадра (№39).
    pub fit: RwSignal<rules::Fit>,
    /// Настройка автопропуска — для переключателя в меню.
    pub auto_skip_on: RwSignal<bool>,
    /// PiP силами хозяина есть (Android, этап 4b).
    pub host_pip: RwSignal<bool>,
    /// Плеера внутри страницы нет: только полный экран и PiP (Android).
    pub only_full: RwSignal<bool>,
    /// Шаг перемотки ⏩ вне размеченного участка — из настроек (фаза G).
    pub skip_step: RwSignal<f64>,
    /// Серия уже играла: до этого ожидание — экран загрузки, после —
    /// кольцо буферизации поверх кадра.
    pub started: RwSignal<bool>,
    /// Чем открыто меню: ⚙, кнопкой скорости или качества.
    pub menu_kind: RwSignal<MenuKind>,
    /// Блокировка 🔒 (№31): панель спрятана, жесты молчат.
    pub locked: RwSignal<bool>,
    /// Кнопка «Разблокировать» видна (после касания по заблокированному).
    pub unlock_shown: RwSignal<bool>,
    /// Плеер сейчас в окне PiP хозяина: видео на всё окно, панели нет.
    pub pip: RwSignal<bool>,
    /// Вежливая `aria-live`-область: что произошло.
    pub announce: RwSignal<String>,
    /// Подсказка поверх видео: «+10 с», «→ 12:34».
    pub osd: RwSignal<Option<String>>,
    /// Куда встаёт подсказка двойного касания: `back` или `forward` — в
    /// треть кадра, куда нажали (4.3); `None` — по центру.
    pub osd_side: RwSignal<Option<&'static str>>,
    pub container: NodeRef<leptos::html::Div>,
    pub chrome: NodeRef<leptos::html::Div>,
    pub fullscreen_button: NodeRef<leptos::html::Button>,
    pub menu_button: NodeRef<leptos::html::Button>,
}

impl Ui {
    pub fn new() -> Self {
        Self {
            episode: RwSignal::new(None),
            native: RwSignal::new(false),
            time: RwSignal::new(0.0),
            duration: RwSignal::new(0.0),
            buffered: RwSignal::new(0.0),
            paused: RwSignal::new(true),
            volume: RwSignal::new(1.0),
            muted: RwSignal::new(false),
            rate: RwSignal::new(1.0),
            visible: RwSignal::new(true),
            over_chrome: RwSignal::new(false),
            dragging: RwSignal::new(None),
            hover: RwSignal::new(None),
            menu: RwSignal::new(false),
            pane: RwSignal::new(None),
            fullscreen: RwSignal::new(Fullscreen::Off),
            remaining: RwSignal::new(false),
            layout: RwSignal::new(None),
            neighbours: RwSignal::new(None),
            card: RwSignal::new(None),
            card_dismissed: RwSignal::new(false),
            ended: RwSignal::new(false),
            resume_hint: RwSignal::new(None),
            buffering: RwSignal::new(false),
            slow: RwSignal::new(false),
            details: RwSignal::new(String::new()),
            variants: RwSignal::new(Vec::new()),
            local: RwSignal::new(false),
            master: RwSignal::new(false),
            auto: RwSignal::new(false),
            level: RwSignal::new(0),
            autoskip: RwSignal::new(None),
            fit: RwSignal::new(rules::Fit::Contain),
            auto_skip_on: RwSignal::new(false),
            host_pip: RwSignal::new(false),
            only_full: RwSignal::new(super::fullscreen_only()),
            skip_step: RwSignal::new(rules::SKIP_FORWARD_SECONDS),
            menu_kind: RwSignal::new(MenuKind::Settings),
            started: RwSignal::new(false),
            locked: RwSignal::new(false),
            unlock_shown: RwSignal::new(false),
            pip: RwSignal::new(false),
            announce: RwSignal::new(String::new()),
            osd: RwSignal::new(None),
            osd_side: RwSignal::new(None),
            container: NodeRef::new(),
            chrome: NodeRef::new(),
            fullscreen_button: NodeRef::new(),
            menu_button: NodeRef::new(),
        }
    }
}

/// Интервал меток в секундах: начало, конец.
type Interval = (f64, f64);

fn document() -> Option<web_sys::Document> {
    web_sys::window().and_then(|window| window.document())
}

fn reflect(target: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(target, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

/// Зовёт метод, возвращающий промис, и дожидается его: отказ не должен
/// всплыть необработанным. `done` получает, удалось ли.
fn call_promise(target: &JsValue, method: &str, done: impl FnOnce(Result<(), String>) + 'static) {
    let function = reflect(target, method);
    let Ok(function) = function.dyn_into::<js_sys::Function>() else {
        done(Err(format!("{method} нет")));
        return;
    };
    match function.call0(target) {
        Ok(value) => match value.dyn_into::<js_sys::Promise>() {
            Ok(promise) => leptos::task::spawn_local(async move {
                let result = wasm_bindgen_futures::JsFuture::from(promise).await;
                done(result.map(|_| ()).map_err(|error| {
                    let name = reflect(&error, "name").as_string().unwrap_or_default();
                    let message = reflect(&error, "message").as_string().unwrap_or_default();
                    format!("{name}: {message}")
                }));
            }),
            Err(_) => done(Ok(())),
        },
        Err(error) => done(Err(format!("{error:?}"))),
    }
}

impl Ctx {
    // ── состояние панели ──

    /// Держать ли панель видимой, что бы ни говорил таймер.
    fn pinned(self) -> bool {
        let ui = self.ui;
        let status = self.status.get_untracked();
        let focused_inside = document()
            .and_then(|document| document.active_element())
            .zip(ui.chrome.get_untracked())
            .is_some_and(|(active, chrome)| chrome.contains(Some(&active)));
        ui.paused.get_untracked()
            || !matches!(status, Status::Playing)
            || ui.menu.get_untracked()
            || ui.pane.with_untracked(|value| value.is_some())
            || ui.dragging.with_untracked(|value| value.is_some())
            || ui.over_chrome.get_untracked()
            || ui.buffering.get_untracked()
            || bridge::offline().get_untracked()
            || focused_inside
    }

    /// Показать панель и перезапустить таймер автоскрытия (вопрос 5 и
    /// правка 2026-11-12: 3 с под мышью, 5 с под пальцем).
    pub(super) fn poke(self) {
        // Под замком панель не показываем: вместо неё — «Разблокировать».
        if self.ui.locked.get_untracked() {
            self.show_unlock();
            return;
        }
        let _ = self.ui.visible.try_set(true);
        // Под пальцем — 5 с, под мышью и клавишами — 3 с; числа — от ядра
        // (`docs/archive/PLAYER-UX.md`, 4.2).
        let ms = self
            .core
            .try_with_value(|core| {
                core.setup.as_ref().map(|setup| {
                    if core.touch_input {
                        setup.policy.autohide_touch_ms
                    } else {
                        setup.policy.autohide_ms
                    }
                })
            })
            .flatten()
            .unwrap_or(3_000);
        self.hide_after(ms);
    }

    /// Спрятать панель через `ms`. Если в этот миг её держит что-то
    /// временное (буферизация, предзагрузка, меню) — спросить ещё раз
    /// через секунду, а не сдаться: иначе короткая буферизация ровно на
    /// третьей секунде оставляла панель на экране навсегда (самопроверка
    /// ловила это изредка, на телефоне — «панель не уходит»).
    fn hide_after(self, ms: u32) {
        let _ = self.core.try_update_value(|core| {
            core.autohide.start(ms, false, move || {
                if self.pinned() {
                    // Микрозадачей: перезапуск снимает этот же таймер и
                    // уронил бы замыкание, которое сейчас исполняется.
                    if self.ui.visible.get_untracked() {
                        queue_microtask(move || self.hide_after(1_000));
                    }
                } else {
                    let _ = self.ui.visible.try_set(false);
                }
            });
        });
    }

    /// Курсор ушёл с плеера: спрятать через полсекунды, если играет.
    pub(super) fn leave(self) {
        let _ = self.core.try_update_value(|core| {
            core.autohide.start(500, false, move || {
                if !self.pinned() {
                    let _ = self.ui.visible.try_set(false);
                }
            });
        });
    }

    /// Человек что-то сделал: счётчик автопереходов в ядре — с нуля. Не
    /// чаще раза в несколько секунд — это не событие, а признак присутствия.
    fn interacted(self) {
        let now = now_ms();
        let fresh = self
            .core
            .try_update_value(|core| {
                let fresh = now - core.last_interaction > 5_000.0;
                if fresh {
                    core.last_interaction = now;
                }
                fresh
            })
            .unwrap_or(false);
        if fresh {
            bridge::player_interaction();
        }
    }

    fn say(self, message: &str) {
        let _ = self.ui.announce.try_set(message.to_owned());
    }

    // ── действия ──

    pub(super) fn toggle_play(self) {
        let Some(video) = self.video() else { return };
        if video.paused() {
            if let Ok(promise) = video.play() {
                leptos::task::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                });
            }
        } else {
            let _ = video.pause();
        }
    }

    pub(super) fn seek_to(self, second: f64) {
        let Some(video) = self.video() else { return };
        let duration = video.duration();
        let target = if duration.is_finite() {
            second.clamp(0.0, (duration - 0.25).max(0.0))
        } else {
            second.max(0.0)
        };
        // Ручная перемотка внутрь сегмента — человек хочет его видеть:
        // автопропуск этого сегмента выключается до конца серии (§4.12).
        let (opening, ending) = self.spans();
        let landed = rules::segment_at(target, opening, ending);
        if let Some(segment) = landed {
            let _ = self
                .core
                .try_update_value(|core| core.skip_banned[segment.index()] = true);
        }
        if self.ui.autoskip.with_untracked(|value| value.is_some()) {
            self.cancel_autoskip(false);
        }
        video.set_current_time(target);
        let _ = self.ui.time.try_set(target);
        self.session_position();
        // Перемотка назад от карточки или конца — карточка уходит.
        if self.ui.ended.get_untracked() {
            let _ = self.ui.ended.try_set(false);
        }
    }

    fn seek_by(self, delta: f64) {
        if let Some(video) = self.video() {
            self.seek_to(video.current_time() + delta);
        }
    }

    fn set_volume(self, volume: f64) {
        let Some(video) = self.video() else { return };
        let volume = volume.clamp(0.0, 1.0);
        video.set_volume(volume);
        if volume > 0.0 && video.muted() {
            video.set_muted(false);
        }
    }

    fn toggle_mute(self) {
        if let Some(video) = self.video() {
            video.set_muted(!video.muted());
        }
    }

    /// Скорость — одна на всё приложение (вопрос 4): пишется в ядро.
    pub(super) fn set_rate(self, rate: f64) {
        let Some(video) = self.video() else { return };
        video.set_default_playback_rate(rate);
        video.set_playback_rate(rate);
        let settings = self
            .core
            .try_update_value(|core| {
                core.setup.as_mut().map(|setup| {
                    setup.settings.rate = rate;
                    setup.settings.clone()
                })
            })
            .flatten();
        if let Some(settings) = settings {
            leptos::task::spawn_local(async move {
                let _ = bridge::set_player_settings(&settings).await;
            });
        }
        self.say(&format!("Скорость {}", rules::rate_label(rate)));
    }

    /// «Авто» в меню качества: уровень выбирает hls.js по каналу (№9,
    /// этап 4c). Есть только с мастер-плейлистом.
    pub(super) fn switch_auto(self) {
        if !self.ui.master.get_untracked() || self.ui.auto.get_untracked() {
            return;
        }
        let Some(engine) = self.engine() else { return };
        if engine.set_level(0, true) {
            let _ = self.ui.auto.try_set(true);
            self.persist_auto(true);
            log("качество: «Авто»");
            self.say("Качество: авто");
        }
    }

    fn persist_auto(self, auto: bool) {
        let settings = self
            .core
            .try_update_value(|core| {
                core.setup.as_mut().map(|setup| {
                    setup.settings.auto_quality = auto;
                    setup.settings.clone()
                })
            })
            .flatten();
        if let Some(settings) = settings {
            leptos::task::spawn_local(async move {
                let _ = bridge::set_player_settings(&settings).await;
            });
        }
    }

    /// Смена качества: та же секунда, та же пауза (№8). С мастер-плейлистом
    /// — уровень hls.js без перезагрузки (вариант B), иначе — новая загрузка
    /// выбранного варианта (вариант A).
    pub(super) fn switch_quality(self, quality: u32) {
        let Some(video) = self.video() else { return };
        let auto = self.ui.auto.get_untracked();
        if quality == self.quality.get_untracked() && !auto {
            return;
        }
        if auto {
            let _ = self.ui.auto.try_set(false);
            self.persist_auto(false);
        }
        if self.ui.master.get_untracked()
            && let Some(engine) = self.engine()
            && engine.set_level(quality, false)
        {
            bridge::set_preferred_quality(quality);
            let _ = self.quality.try_set(quality);
            let _ = self.core.try_update_value(|core| {
                if let Some(playback) = core.playback.as_mut() {
                    playback.quality = quality;
                }
            });
            log(&format!("качество: {quality}p уровнем, без перезагрузки"));
            self.say(&format!("Качество {quality}p"));
            return;
        }
        self.save(true);
        bridge::set_preferred_quality(quality);
        let second = video.current_time();
        let playing = !video.paused();
        log(&format!("качество: {quality}p с {second:.1} с"));
        self.say(&format!("Качество {quality}p"));
        self.reprepare(Some(quality), false, second, playing);
    }

    /// Следующий вариант ниже текущего, если он есть.
    fn lower_quality(self) -> Option<u32> {
        let current = self.quality.get_untracked();
        self.ui
            .variants
            .get_untracked()
            .into_iter()
            .filter(|quality| *quality < current)
            .max()
    }

    // ── полный экран ──

    pub(super) fn toggle_fullscreen(self) {
        if self.ui.fullscreen.get_untracked() == Fullscreen::Off {
            self.enter_fullscreen();
        } else {
            self.exit_fullscreen();
        }
    }

    /// Основной путь — полный экран контейнера; отказ или его отсутствие —
    /// театр (§4.9). `webkitEnterFullscreen` не зовётся никогда.
    pub(super) fn enter_fullscreen(self) {
        let Some(container) = self.ui.container.get_untracked() else {
            return;
        };
        let enabled = document()
            .map(|document| reflect(&document, "fullscreenEnabled").as_bool() == Some(true))
            .unwrap_or(false);
        if !enabled {
            log("полный экран элемента недоступен — театр");
            self.theatre(true);
            return;
        }
        let _ = self
            .core
            .try_update_value(|core| core.fullscreen_pending = true);
        // Без плеера на странице: пока система поворачивает экран и отдаёт
        // полный экран, плеер уже накрывает окно. Иначе между касанием и
        // полным экраном мелькала повёрнутая в альбомную страница серий
        // (снимок с эмулятора, 2026-11-08).
        if self.ui.only_full.get_untracked() {
            set_opening(true);
        }
        call_promise(&container, "requestFullscreen", move |result| {
            let _ = self
                .core
                .try_update_value(|core| core.fullscreen_pending = false);
            set_opening(false);
            if let Err(error) = result {
                log(&format!("полный экран отклонён ({error}) — театр"));
                self.theatre(true);
            }
        });
    }

    pub(super) fn exit_fullscreen(self) {
        match self.ui.fullscreen.get_untracked() {
            Fullscreen::Off => {}
            Fullscreen::Element => {
                if let Some(document) = document() {
                    call_promise(&document, "exitFullscreen", |_| {});
                }
            }
            Fullscreen::Theatre => self.theatre(false),
        }
    }

    /// Театр: контейнер на всё окно, у предков снимаются `transform`,
    /// `contain` и `overflow` (`data-player-theatre` на `<html>`), окно — в
    /// полный экран.
    fn theatre(self, on: bool) {
        if let Some(root) = document().and_then(|document| document.document_element()) {
            if on {
                let _ = root.set_attribute("data-player-theatre", "");
            } else {
                let _ = root.remove_attribute("data-player-theatre");
            }
        }
        bridge::set_window_fullscreen(on);
        bridge::immersive(on);
        let _ = self.ui.fullscreen.try_set(if on {
            Fullscreen::Theatre
        } else {
            Fullscreen::Off
        });
        log(if on {
            "театр: вход"
        } else {
            "театр: выход"
        });
        self.say(if on {
            "Полный экран"
        } else {
            "Обычный размер"
        });
        if !on {
            self.focus_fullscreen_button();
            self.left_fullscreen();
        }
    }

    /// Без плеера внутри страницы выход из полного экрана — это «закрыть
    /// плеер»: пауза и запись секунды. PiP — исключение: окно PiP и есть
    /// показ, а полный экран элемента система может снять при входе в него.
    fn left_fullscreen(self) {
        if !self.ui.only_full.get_untracked() {
            return;
        }
        let pip = self.ui.pip.get_untracked()
            || document()
                .and_then(|document| document.document_element())
                .is_some_and(|root| root.has_attribute("data-pip"));
        if pip {
            return;
        }
        if let Some(video) = self.video()
            && !video.paused()
        {
            let _ = video.pause();
            log("полный экран закрыт — пауза");
        }
        self.save(true);
    }

    /// Изменение полного экрана элемента — от нас или от системы (Esc).
    ///
    /// Любое изменение снимает «открытие» (`set_opening`): полный экран
    /// уже пришёл или его уже нет.
    pub(super) fn on_fullscreen_change(self) {
        let Some(container) = self.ui.container.get_untracked() else {
            return;
        };
        let element = document()
            .map(|document| reflect(&document, "fullscreenElement"))
            .unwrap_or(JsValue::NULL);
        let ours = element.loose_eq(&container);
        let was = self.ui.fullscreen.get_untracked();
        set_opening(false);
        if ours && was != Fullscreen::Element {
            // Театр мог встать раньше, чем пришло подтверждение: его
            // атрибут на `<html>` полному экрану элемента не нужен.
            if was == Fullscreen::Theatre
                && let Some(root) = document().and_then(|document| document.document_element())
            {
                let _ = root.remove_attribute("data-player-theatre");
            }
            let _ = self.ui.fullscreen.try_set(Fullscreen::Element);
            log("полный экран: контейнер");
            self.say("Полный экран");
        } else if !ours && was == Fullscreen::Element {
            let _ = self.ui.fullscreen.try_set(Fullscreen::Off);
            log("полный экран: выход");
            self.focus_fullscreen_button();
            self.left_fullscreen();
        }
    }

    fn focus_fullscreen_button(self) {
        if let Some(button) = self.ui.fullscreen_button.get_untracked() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = button.focus_with_options(&options);
        }
    }

    fn toggle_pip(self) {
        let Some(video) = self.video() else { return };
        // Android: у вебвью PiP нет, его делает активити (этап 4b). Выход —
        // системными кнопками окна PiP, отсюда только вход.
        let web_pip = document()
            .map(|document| reflect(&document, "pictureInPictureEnabled").as_bool() == Some(true))
            .unwrap_or(false);
        if !web_pip && self.ui.host_pip.get_untracked() {
            let (width, height) = (video.video_width(), video.video_height());
            let (width, height) = if width > 0 && height > 0 {
                (width, height)
            } else {
                (16, 9)
            };
            leptos::task::spawn_local(async move {
                let entered = bridge::host_pip(width, height).await;
                log(&format!(
                    "PiP хозяина: {}",
                    if entered { "вошли" } else { "отказ" }
                ));
            });
            return;
        }
        let active = document()
            .map(|document| reflect(&document, "pictureInPictureElement"))
            .is_some_and(|element| element.loose_eq(&video));
        if active {
            if let Some(document) = document() {
                call_promise(&document, "exitPictureInPicture", |_| {});
            }
        } else {
            call_promise(&video, "requestPictureInPicture", |result| {
                if let Err(error) = result {
                    log(&format!("PiP отклонён: {error}"));
                }
            });
        }
    }

    /// Фокус на плеер — после «Смотреть» пробел обязан ставить паузу, а
    /// не нажимать кнопку ещё раз (§4.11).
    pub(super) fn focus(self) {
        if let Some(container) = self.ui.container.get_untracked() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = container.focus_with_options(&options);
        }
    }

    /// Плеер после запуска со страницы — в кадре целиком (2.1): иначе при
    /// 1100×800 панель управления оставалась за нижним краем окна, а при
    /// 500×800 был виден один верхний край плеера. Прокручивается экран
    /// (`.screen`), как у `scroll_row_into_view`, и так же сразу — без
    /// плавности, которую пришлось бы гасить при `prefers-reduced-motion`.
    /// Виден целиком — прокрутка не трогается; выше видимой части или выше
    /// окна ростом — по верху; ниже — по низу. Отступ — `space-4`.
    /// Не в полном экране, театре, PiP и не на телефоне.
    pub(super) fn reveal(self) {
        let ui = self.ui;
        if ui.only_full.get_untracked()
            || ui.fullscreen.get_untracked() != Fullscreen::Off
            || ui.pip.get_untracked()
        {
            return;
        }
        let (Some(container), Some(screen)) =
            (ui.container.get_untracked(), crate::nav::active_screen())
        else {
            return;
        };
        if !screen.contains(Some(&container)) {
            return;
        }
        let margin = self.space_4();
        let view = screen.get_bounding_client_rect();
        let window_bottom = web_sys::window()
            .and_then(|window| window.inner_height().ok())
            .and_then(|height| height.as_f64())
            .unwrap_or(view.bottom());
        let (top, bottom) = (view.top(), view.bottom().min(window_bottom));
        let player = container.get_bounding_client_rect();
        if player.top() >= top && player.bottom() <= bottom {
            return;
        }
        let to_top = player.top() - (top + margin);
        let to_bottom = player.bottom() - (bottom - margin);
        // Выше видимой части или не помещается целиком — по верху.
        let delta = if player.top() < top || player.height() + 2.0 * margin > bottom - top {
            to_top
        } else {
            to_bottom.min(to_top)
        };
        screen.set_scroll_top(screen.scroll_top() + delta.round() as i32);
        log(&format!("плеер подведён в кадр: сдвиг {delta:.0} px"));
    }

    // ── пропуск и следующая серия ──

    /// Что сделает ⏩ сейчас (`rules::skip_action`). Реактивно — по нему
    /// рисуется кнопка; из обработчика зовётся через `untrack`.
    fn skip_action(self) -> Option<rules::SkipAction> {
        let ui = self.ui;
        let layout = ui.layout.get();
        let pair = |span: Option<bridge::SkipRange>| span.map(|span| (span.start, span.end));
        let (opening, ending, at_end) = layout
            .as_ref()
            .map(|layout| {
                (
                    pair(layout.skip.opening),
                    pair(layout.skip.ending),
                    layout.skip.ending_at_end,
                )
            })
            .unwrap_or((None, None, false));
        let has_next = ui
            .neighbours
            .get()
            .and_then(|neighbours| neighbours.next)
            .is_some_and(|next| next.same_voiceover);
        rules::skip_action(
            ui.time.get(),
            opening,
            ending,
            at_end,
            has_next,
            ui.skip_step.get(),
            ui.duration.get(),
        )
    }

    /// Номер следующей серии в этой озвучке — для имени кнопки.
    fn next_position(self) -> Option<i32> {
        self.ui
            .neighbours
            .get()
            .and_then(|neighbours| neighbours.next)
            .filter(|next| next.same_voiceover)
            .map(|next| next.position)
    }

    /// ⏩ и клавиша S — одна функция с одним правилом (1.3).
    fn skip(self) {
        // Без реактивной подписки: зовётся из обработчика.
        let Some(action) = untrack(|| self.skip_action()) else {
            return;
        };
        match action {
            rules::SkipAction::SegmentEnd { end, .. } => self.seek_to(end + 0.1),
            rules::SkipAction::Next => {
                self.go_next(false);
                return;
            }
            rules::SkipAction::Forward { target, .. } => self.seek_to(target),
        }
        if let Some(text) = action.osd() {
            self.say(&text);
            self.show_osd(text);
        }
    }

    /// Метки серии секундами: опенинг, эндинг.
    fn spans(self) -> (Option<Interval>, Option<Interval>) {
        let pair = |span: Option<bridge::SkipRange>| span.map(|span| (span.start, span.end));
        self.ui
            .layout
            .get_untracked()
            .map(|layout| (pair(layout.skip.opening), pair(layout.skip.ending)))
            .unwrap_or((None, None))
    }

    /// Автопропуск (№15): вошли в сегмент — плашка на 2 с с «Отменой»,
    /// потом прыжок. Только когда играет: на паузе ждать нечего.
    pub(super) fn check_autoskip(self, time: f64) {
        if self.ui.autoskip.with_untracked(|value| value.is_some()) {
            return;
        }
        let Some((enabled, banned)) = self.core.try_with_value(|core| {
            (
                core.setup
                    .as_ref()
                    .is_some_and(|setup| setup.settings.auto_skip),
                core.skip_banned,
            )
        }) else {
            return;
        };
        if !enabled || self.video().is_none_or(|video| video.paused()) {
            return;
        }
        let (opening, ending) = self.spans();
        let Some(segment) = rules::autoskip_segment(time, opening, ending, banned) else {
            return;
        };
        let _ = self.ui.autoskip.try_set(Some(segment));
        log(&format!("автопропуск {segment:?}: через 2 с"));
        let _ = self.core.try_update_value(|core| {
            core.autoskip
                .start(rules::AUTOSKIP_DELAY_MS, false, move || {
                    self.perform_autoskip()
                });
        });
    }

    fn perform_autoskip(self) {
        let Some(Some(segment)) = self.ui.autoskip.try_get_untracked() else {
            return;
        };
        let _ = self.ui.autoskip.try_set(None);
        let (opening, ending) = self.spans();
        let span = match segment {
            rules::Segment::Opening => opening,
            rules::Segment::Ending => ending,
        };
        let Some((_, end)) = span else { return };
        // Прыжок за сегмент — не ручная перемотка: в сегмент он не попадает,
        // и запрета не ставит. Эндинг в конце серии — прыжок в конец: дальше
        // как при обычном конце — карточка, отсчёт, «Вы ещё смотрите?».
        let ending_at_end = self
            .ui
            .layout
            .get_untracked()
            .is_some_and(|layout| layout.skip.ending_at_end);
        let target = if segment == rules::Segment::Ending && ending_at_end {
            self.video().map_or(end, |video| video.duration())
        } else {
            end + 0.1
        };
        log(&format!("автопропуск {segment:?}: прыжок на {target:.1} с"));
        self.seek_to(target);
        self.say("Пропущено");
    }

    /// «Отмена» на плашке (`ban`) или перемотка во время неё.
    pub(super) fn cancel_autoskip(self, ban: bool) {
        let segment = self.ui.autoskip.get_untracked();
        let _ = self.ui.autoskip.try_set(None);
        let _ = self.core.try_update_value(|core| {
            core.autoskip.clear();
            if ban && let Some(segment) = segment {
                core.skip_banned[segment.index()] = true;
            }
        });
        if ban {
            log("автопропуск отменён до конца серии");
        }
    }

    /// Автопропуск в меню: одна настройка на всё (решение пользователя).
    fn toggle_auto_skip(self) {
        let settings = self
            .core
            .try_update_value(|core| {
                core.setup.as_mut().map(|setup| {
                    setup.settings.auto_skip = !setup.settings.auto_skip;
                    setup.settings.clone()
                })
            })
            .flatten();
        if let Some(settings) = settings {
            let on = settings.auto_skip;
            let _ = self.ui.auto_skip_on.try_set(on);
            if !on {
                self.cancel_autoskip(false);
            }
            self.say(if on {
                "Автопропуск включён"
            } else {
                "Автопропуск выключен"
            });
            leptos::task::spawn_local(async move {
                let _ = bridge::set_player_settings(&settings).await;
            });
        }
    }

    /// Предзагрузка ссылки следующей серии (№38): за минуту до карточки —
    /// чтобы к «Смотреть» ядро уже не ждало видеохост.
    pub(super) fn check_prefetch(self, time: f64) {
        if self.core.try_with_value(|core| core.prefetched) != Some(false) {
            return;
        }
        let Some(Some(at)) = self
            .ui
            .layout
            .try_get_untracked()
            .map(|layout| layout.map(|layout| layout.end.next_card_at))
        else {
            return;
        };
        if time < at - 60.0 {
            return;
        }
        let Some(Some(next)) = self
            .ui
            .neighbours
            .try_get_untracked()
            .map(|neighbours| neighbours.and_then(|n| n.next))
        else {
            return;
        };
        if !next.same_voiceover {
            return;
        }
        let embed = self
            .hooks
            .episodes
            .get_untracked()
            .into_iter()
            .find(|episode| episode.position == next.position)
            .and_then(|episode| episode.url);
        let _ = self.core.try_update_value(|core| core.prefetched = true);
        if let Some(embed) = embed {
            log(&format!("предзагрузка серии {}", next.position));
            bridge::prefetch_playback(&embed);
        }
    }

    /// Следующая серия: своя — по `on_episode`, в другой озвучке — по
    /// `on_voiceover` (№17a, только явным выбором).
    pub(super) fn go_next(self, auto: bool) {
        let Some(next) = self
            .ui
            .neighbours
            .get_untracked()
            .and_then(|neighbours| neighbours.next)
        else {
            return;
        };
        if auto {
            bridge::player_autoplayed();
        } else {
            bridge::player_interaction();
        }
        self.clear_card();
        log(&format!(
            "следующая серия {}{}",
            next.position,
            if auto {
                " (автопереход)"
            } else {
                ""
            }
        ));
        if next.same_voiceover {
            self.hooks.on_episode.run((next.position, auto));
        } else {
            self.hooks.on_voiceover.run((
                next.voiceover_id,
                Some(next.source_id),
                next.position,
                0.0,
            ));
        }
    }

    pub(super) fn go_previous(self) {
        if let Some(previous) = self
            .ui
            .neighbours
            .get_untracked()
            .and_then(|neighbours| neighbours.previous)
        {
            bridge::player_interaction();
            self.hooks.on_episode.run((previous, false));
        }
    }

    pub(super) fn clear_card(self) {
        let _ = self.ui.card.try_set(None);
        let _ = self.core.try_update_value(|core| core.countdown.clear());
    }

    /// Каждая секунда: пора ли показать карточку следующей серии (§4.12).
    pub(super) fn check_card(self, time: f64) {
        let ui = self.ui;
        if ui.card_dismissed.get_untracked() {
            return;
        }
        if ui.card.with_untracked(|value| value.is_some()) {
            // Перемотали назад, до порога карточки: отсчёт не должен
            // доиграть и увести в следующую серию из середины этой.
            // Дойдёт до порога снова — карточка покажется заново.
            let at = ui
                .layout
                .try_get_untracked()
                .flatten()
                .map(|layout| layout.end.next_card_at);
            if at.is_some_and(|at| at > 0.0 && time < at) {
                log("карточка следующей серии убрана: перемотали назад");
                self.clear_card();
            }
            return;
        }
        let Some(Some(next)) = ui
            .neighbours
            .try_get_untracked()
            .map(|neighbours| neighbours.and_then(|n| n.next))
        else {
            return;
        };
        let Some(Some(at)) = ui
            .layout
            .try_get_untracked()
            .map(|layout| layout.map(|layout| layout.end.next_card_at))
        else {
            return;
        };
        if at <= 0.0 || time < at {
            return;
        }
        let counting = next.same_voiceover && next.autoplay && !next.ask_still_watching;
        let _ = ui
            .card
            .try_set(Some(counting.then_some(rules::NEXT_COUNTDOWN)));
        log(&format!(
            "карточка следующей серии {}: {}",
            next.position,
            if next.ask_still_watching {
                "«Вы ещё смотрите?»"
            } else if counting {
                "отсчёт"
            } else {
                "без отсчёта"
            }
        ));
        if counting {
            let _ = self.core.try_update_value(|core| {
                core.countdown
                    .start(1_000, true, move || self.tick_countdown());
            });
        }
    }

    /// Секунда отсчёта. Пауза, перемотка назад и скрытый экран его держат.
    fn tick_countdown(self) {
        let ui = self.ui;
        let Some(Some(Some(left))) = ui.card.try_get_untracked() else {
            return;
        };
        let hidden = !self.active.get_untracked();
        if ui.paused.get_untracked()
            || hidden
            || ui.dragging.with_untracked(|value| value.is_some())
        {
            return;
        }
        if left <= 1 {
            self.go_next(true);
        } else {
            let _ = ui.card.try_set(Some(Some(left - 1)));
        }
    }

    /// Конец серии: автопереход, если карточка его обещала, иначе экран
    /// «Серия закончилась» (№19).
    pub(super) fn finish(self) {
        let ui = self.ui;
        let next = ui.neighbours.get_untracked().and_then(|n| n.next);
        let autoplay = next
            .as_ref()
            .is_some_and(|next| next.same_voiceover && next.autoplay && !next.ask_still_watching)
            && !ui.card_dismissed.get_untracked();
        if autoplay {
            self.go_next(true);
            return;
        }
        self.clear_card();
        let _ = ui.ended.try_set(true);
        if ui.fullscreen.get_untracked() != Fullscreen::Off && next.is_none() {
            self.exit_fullscreen();
        }
    }

    // ── буферизация и сеть ──

    pub(super) fn on_waiting(self) {
        let _ = self.core.try_update_value(|core| {
            let delay = core
                .setup
                .as_ref()
                .map_or(500, |setup| setup.policy.buffering_delay_ms);
            core.buffering.start(delay, false, move || {
                let _ = self.ui.buffering.try_set(true);
            });
            core.slow.start(rules::SLOW_AFTER_MS, false, move || {
                let _ = self.ui.slow.try_set(true);
                log("медленная загрузка");
            });
        });
    }

    pub(super) fn buffered_enough(self) {
        let _ = self.core.try_update_value(|core| {
            core.buffering.clear();
            core.slow.clear();
        });
        if self.ui.buffering.get_untracked() {
            let _ = self.ui.buffering.try_set(false);
        }
        if self.ui.slow.get_untracked() {
            let _ = self.ui.slow.try_set(false);
        }
    }

    /// Сеть вернулась: дозапросить с текущей секунды (или размотать заново,
    /// если ссылка устарела).
    pub(super) fn online_again(self) {
        let Some(video) = self.video() else { return };
        if self
            .core
            .try_with_value(|core| core.playback.is_none() || core.released_at.is_some())
            != Some(false)
        {
            return;
        }
        let second = video.current_time();
        let stale = self
            .core
            .try_with_value(|core| {
                core.playback
                    .as_ref()
                    .is_some_and(|playback| super::recovery::stale(now_ms(), playback.stale_after))
            })
            .unwrap_or(false);
        log(&format!("сеть вернулась на {second:.1} с"));
        if stale {
            let quality = self.quality.get_untracked();
            self.reprepare(Some(quality), true, second, !video.paused());
        } else if let Some(engine) = self.engine() {
            engine.nudge(second);
        }
    }

    // ── клавиши ──

    /// Единый обработчик клавиш плеера (§4.11). Ставится на окно; отвечает
    /// только плеер показанного экрана — в полном экране или с фокусом
    /// внутри своего контейнера.
    pub(super) fn on_key(self, event: &web_sys::KeyboardEvent) {
        if !self.active.get_untracked() || self.ui.native.get_untracked() {
            return;
        }
        let Some(container) = self.ui.container.get_untracked() else {
            return;
        };
        let fullscreen = self.ui.fullscreen.get_untracked() != Fullscreen::Off;
        let target = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
        let inside = target
            .as_ref()
            .is_some_and(|target| container.contains(Some(target)));
        if !fullscreen && !inside {
            return;
        }
        if event.meta_key() || event.ctrl_key() || event.alt_key() {
            return;
        }
        let code = event.code();
        if code == "Escape" {
            if self.ui.menu.get_untracked() {
                self.close_menu();
            } else if self.ui.pane.with_untracked(|value| value.is_some()) {
                let _ = self.ui.pane.try_set(None);
            } else if self.ui.card.with_untracked(|value| value.is_some()) {
                let _ = self.ui.card_dismissed.try_set(true);
                self.clear_card();
            } else if self.ui.fullscreen.get_untracked() == Fullscreen::Theatre {
                self.theatre(false);
            } else {
                return;
            }
            event.prevent_default();
            return;
        }
        // Поле ввода и пробел на кнопке — не наше.
        if let Some(target) = &target {
            let field = target
                .closest("input, textarea, select, [contenteditable]")
                .ok()
                .flatten();
            let is_range = target
                .dyn_ref::<web_sys::HtmlInputElement>()
                .is_some_and(|input| input.type_() == "range");
            if field.is_some() && !is_range {
                return;
            }
            let button = target.closest("button").ok().flatten().is_some();
            if button && matches!(code.as_str(), "Space" | "Enter") {
                return;
            }
        }
        let Some(action) = rules::key_action(&code, event.shift_key()) else {
            return;
        };
        event.prevent_default();
        self.interacted();
        let _ = self.core.try_update_value(|core| core.touch_input = false);
        self.poke();
        let duration = self.video().map(|video| video.duration()).unwrap_or(0.0);
        match action {
            KeyAction::TogglePlay => self.toggle_play(),
            KeyAction::Seek(delta) => self.seek_by(delta),
            KeyAction::Volume(delta) => {
                let volume = self.video().map(|video| video.volume()).unwrap_or(1.0);
                self.set_volume(volume + delta);
            }
            KeyAction::ToggleMute => self.toggle_mute(),
            KeyAction::Fullscreen => self.toggle_fullscreen(),
            KeyAction::Skip => self.skip(),
            KeyAction::NextEpisode => self.go_next(false),
            KeyAction::PreviousEpisode => self.go_previous(),
            KeyAction::Rate(step) => {
                self.set_rate(rules::step_rate(self.ui.rate.get_untracked(), step))
            }
            KeyAction::Fraction(share) if duration.is_finite() => self.seek_to(duration * share),
            KeyAction::Fraction(_) => {}
            KeyAction::Start => self.seek_to(0.0),
            KeyAction::End if duration.is_finite() => self.seek_to(duration),
            KeyAction::End => {}
            KeyAction::Frame(step) => {
                if let Some(video) = self.video() {
                    let _ = video.pause();
                    self.seek_to(video.current_time() + f64::from(step) * rules::FRAME_SECONDS);
                }
            }
            KeyAction::Help => {
                self.ui.pane.update(|pane| {
                    *pane = if *pane == Some(Pane::Help) {
                        None
                    } else {
                        Some(Pane::Help)
                    }
                });
            }
        }
    }

    /// Открыть меню в режиме `kind` или закрыть, если оно уже так открыто.
    fn toggle_menu(self, kind: MenuKind) {
        let ui = self.ui;
        if ui.menu.get_untracked() && ui.menu_kind.get_untracked() == kind {
            self.close_menu();
        } else {
            let _ = ui.menu_kind.try_set(kind);
            let _ = ui.menu.try_set(true);
        }
    }

    /// Масштаб по кругу (`rules::Fit::ALL`); режим называет OSD (3.4).
    fn cycle_fit(self) {
        let now = self.ui.fit.get_untracked();
        let index = rules::Fit::ALL
            .iter()
            .position(|fit| *fit == now)
            .unwrap_or(0);
        let next = rules::Fit::ALL[(index + 1) % rules::Fit::ALL.len()];
        let _ = self.ui.fit.try_set(next);
        self.say(&format!("Масштаб: {}", next.label().to_lowercase()));
        self.show_osd(next.label().to_string());
    }

    fn close_menu(self) {
        let _ = self.ui.menu.try_set(false);
        if let Some(button) = self.ui.menu_button.get_untracked() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = button.focus_with_options(&options);
        }
    }

    /// Щелчок по видео: пауза сразу; второй щелчок в 300 мс отменяет её и
    /// переключает полный экран (№1).
    fn surface_click(self) {
        self.interacted();
        if self.ui.menu.get_untracked() {
            self.close_menu();
            return;
        }
        if self.ui.pane.with_untracked(|value| value.is_some()) {
            let _ = self.ui.pane.try_set(None);
            return;
        }
        let now = now_ms();
        let double = self
            .core
            .try_update_value(|core| {
                let double = now - core.last_click < rules::DOUBLE_CLICK_MS;
                core.last_click = if double { 0.0 } else { now };
                double
            })
            .unwrap_or(false);
        self.toggle_play();
        if double {
            self.toggle_fullscreen();
        }
        self.poke();
    }
}

impl Ctx {
    // ── касания (Android, сенсорный Windows) ──

    fn show_osd(self, text: String) {
        self.show_osd_at(text, None);
    }

    /// Подсказка у края: двойное касание ставит её в свою треть (4.3).
    fn show_osd_at(self, text: String, side: Option<&'static str>) {
        let _ = self.ui.osd_side.try_set(side);
        let _ = self.ui.osd.try_set(Some(text));
        let _ = self.core.try_update_value(|core| {
            core.osd.start(800, false, move || {
                let _ = self.ui.osd.try_set(None);
            });
        });
    }

    fn surface_width(self) -> f64 {
        self.ui
            .container
            .get_untracked()
            .map(|container| container.get_bounding_client_rect().width())
            .filter(|width| *width > 0.0)
            .unwrap_or(1.0)
    }

    fn surface_left(self) -> f64 {
        self.ui
            .container
            .get_untracked()
            .map(|container| container.get_bounding_client_rect().left())
            .unwrap_or(0.0)
    }

    fn touch_down(self, event: &web_sys::PointerEvent) {
        if self.ui.locked.get_untracked() {
            let _ = self.core.try_update_value(|core| core.touched = true);
            self.show_unlock();
            return;
        }
        // Второй палец (4.4): щипок — не свайп, не касание и не удержание.
        // Жест первого пальца отменяется, и до отрыва всех пальцев новые
        // не начинаются. Сам щипок ничего не делает.
        let id = event.pointer_id();
        let multi = self
            .core
            .try_update_value(|core| {
                core.touch_input = true;
                if !core.pointers.contains(&id) {
                    core.pointers.push(id);
                }
                if core.pointers.len() > 1 {
                    core.multi = true;
                    core.touch = None;
                    core.swiping = false;
                    core.last_tap = None;
                    core.press.clear();
                    core.tap.clear();
                }
                core.multi
            })
            .unwrap_or(false);
        if multi {
            if self.unboost() {
                log("второй палец: ×2 снято");
            }
            let _ = self.ui.osd.try_set(None);
            return;
        }
        // Палец держат на месте — через 500 мс ×2 (№30).
        let _ = self.core.try_update_value(|core| {
            core.press
                .start(rules::LONG_PRESS_MS, false, move || self.boost());
        });
        let second = self
            .video()
            .map(|video| video.current_time())
            .unwrap_or(0.0);
        let _ = self.core.try_update_value(|core| {
            core.touched = true;
            core.swiping = false;
            core.touch = Some((
                f64::from(event.client_x()),
                f64::from(event.client_y()),
                now_ms(),
                second,
            ));
        });
    }

    fn touch_move(self, event: &web_sys::PointerEvent) {
        if self.core.try_with_value(|core| core.multi) == Some(true) {
            return;
        }
        // Под ×2 палец может ёрзать — это не свайп.
        if self.core.try_with_value(|core| core.boosted.is_some()) == Some(true) {
            return;
        }
        let Some(Some((x, y, _, second))) = self.core.try_with_value(|core| core.touch) else {
            return;
        };
        let (dx, dy) = (
            f64::from(event.client_x()) - x,
            f64::from(event.client_y()) - y,
        );
        let width = self.surface_width();
        let left = self.surface_left();
        // Свайп от самого края — системная «назад», не наш.
        let from_edge =
            x - left < rules::EDGE_DEAD_ZONE || left + width - x < rules::EDGE_DEAD_ZONE;
        let swiping = self
            .core
            .try_with_value(|core| core.swiping)
            .unwrap_or(false);
        if !swiping && (from_edge || dx.abs() < rules::SWIPE_SLOP || dx.abs() < dy.abs()) {
            return;
        }
        if !swiping {
            log(&format!("свайп начат: {dx:.0} px из {width:.0}"));
        }
        let _ = self.core.try_update_value(|core| {
            core.swiping = true;
            core.press.clear();
        });
        let shift = rules::swipe_seconds(dx / width);
        let duration = self.ui.duration.get_untracked();
        let target = (second + shift).clamp(0.0, duration.max(0.0));
        self.show_osd(format!(
            "{} · {}",
            rules::clock(target),
            rules::shift_label(shift)
        ));
    }

    /// Палец оторван или касание забрала система: был ли это щипок.
    pub(super) fn release_pointer(self, id: i32) -> bool {
        self.core
            .try_update_value(|core| {
                core.pointers.retain(|known| *known != id);
                let multi = core.multi;
                if multi && core.pointers.is_empty() {
                    core.multi = false;
                }
                multi
            })
            .unwrap_or(false)
    }

    fn touch_up(self, event: &web_sys::PointerEvent) {
        if self.release_pointer(event.pointer_id()) {
            let _ = self.core.try_update_value(|core| core.touch = None);
            return;
        }
        let _ = self.core.try_update_value(|core| core.press.clear());
        // Отпустили после ×2 — скорость обратно, касанием это не считается.
        if self.unboost() {
            let _ = self.core.try_update_value(|core| core.touch = None);
            return;
        }
        let Some(Some((x, _, _, second))) = self.core.try_update_value(|core| core.touch.take())
        else {
            return;
        };
        let swiping = self
            .core
            .try_with_value(|core| core.swiping)
            .unwrap_or(false);
        let width = self.surface_width();
        self.interacted();
        if swiping {
            let shift = rules::swipe_seconds((f64::from(event.client_x()) - x) / width);
            self.seek_to(second + shift);
            log(&format!("свайп: {}", rules::shift_label(shift)));
            return;
        }
        let share = ((f64::from(event.client_x()) - self.surface_left()) / width).clamp(0.0, 1.0);
        let now = now_ms();
        let double = self
            .core
            .try_update_value(|core| {
                let double = core
                    .last_tap
                    .is_some_and(|(at, _)| now - at < rules::DOUBLE_CLICK_MS);
                core.last_tap = if double { None } else { Some((now, share)) };
                if double {
                    core.tap.clear();
                }
                double
            })
            .unwrap_or(false);
        if double {
            self.double_tap(share, now);
            return;
        }
        // Одиночное: ждём, не придёт ли второе. Дальше — правило 4.1
        // (`docs/DECISIONS.md`, ADR-019, правка 2026-11-12): скрытую панель
        // касание показывает; видимую по свободному месту — прячет, как
        // `SwiftPlayerActivity` оригинала; в полосе управления мимо кнопки —
        // продлевает, чтобы недолёт до кнопки не убирал панель из-под пальца.
        let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
        let _ = self.core.try_update_value(|core| {
            core.tap
                .start(rules::DOUBLE_CLICK_MS as u32, false, move || {
                    self.single_tap(x, y);
                });
        });
    }

    /// Одиночное касание поверхности после окна двойного (4.1).
    fn single_tap(self, x: f64, y: f64) {
        let ui = self.ui;
        if ui.locked.get_untracked() || !ui.visible.get_untracked() {
            self.poke();
            return;
        }
        if rules::in_strip(x, y, &self.strips(), self.space_4()) {
            self.poke();
            return;
        }
        let _ = self.core.try_update_value(|core| core.autohide.clear());
        let _ = ui.visible.try_set(false);
    }

    /// Полосы управления по фактическим прямоугольникам: верхняя полоса
    /// (где она есть), шкала с рядом под ней и центральная группа телефона.
    fn strips(self) -> Vec<rules::Strip> {
        let Some(chrome) = self.ui.chrome.get_untracked() else {
            return Vec::new();
        };
        let rect = |selector: &str| {
            chrome
                .query_selector(selector)
                .ok()
                .flatten()
                .map(|node| node.get_bounding_client_rect())
                .filter(|rect| rect.width() > 0.0 && rect.height() > 0.0)
                .map(|rect| (rect.left(), rect.top(), rect.right(), rect.bottom()))
        };
        let union = |a: Option<rules::Strip>, b: Option<rules::Strip>| match (a, b) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
            (a, b) => a.or(b),
        };
        // Верхняя полоса — её кнопки («назад» и группа справа), а не вся
        // строка: строка во всю ширину, и центр верхней трети кадра —
        // свободное место, касание по нему прячет панель.
        let mut strips: Vec<rules::Strip> = chrome
            .query_selector_all(".player-top > .player-button, .player-top-actions")
            .ok()
            .map(|nodes| {
                (0..nodes.length())
                    .filter_map(|index| nodes.item(index))
                    .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
                    .map(|node| node.get_bounding_client_rect())
                    .filter(|rect| rect.width() > 0.0)
                    .map(|rect| (rect.left(), rect.top(), rect.right(), rect.bottom()))
                    .collect()
            })
            .unwrap_or_default();
        strips.extend(
            [
                union(rect(".player-timeline"), rect(".player-bar")),
                rect(".player-center"),
            ]
            .into_iter()
            .flatten(),
        );
        strips
    }

    /// `space-4` из каскада — поле вокруг полос касания и отступ подводки.
    fn space_4(self) -> f64 {
        document()
            .and_then(|document| document.document_element())
            .and_then(|root| {
                web_sys::window()?
                    .get_computed_style(&root)
                    .ok()
                    .flatten()?
                    .get_property_value("--space-4")
                    .ok()
            })
            .and_then(|value| value.trim().trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(16.0)
    }

    /// ×2 по долгому нажатию (№30): скорость вдвое, не выше 3×, только
    /// пока палец на экране. Настройку скорости не трогает.
    fn boost(self) {
        let still = self
            .core
            .try_with_value(|core| core.touch.is_some() && !core.swiping && core.boosted.is_none())
            .unwrap_or(false);
        let Some(video) = self.video() else { return };
        if !still || video.paused() {
            log(&format!(
                "×2 не включено: палец на месте {still}, пауза {}",
                video.paused()
            ));
            return;
        }
        let current = video.playback_rate();
        let Some(rate) = rules::boost_rate(current) else {
            return;
        };
        video.set_playback_rate(rate);
        let _ = self
            .core
            .try_update_value(|core| core.boosted = Some(current));
        let _ = self
            .ui
            .osd
            .try_set(Some(format!("{} ▶▶", rules::rate_label(rate))));
        log(&format!("×2: {current} → {rate}"));
    }

    /// Снять ×2. `true` — оно было.
    pub(super) fn unboost(self) -> bool {
        let Some(Some(previous)) = self.core.try_update_value(|core| core.boosted.take()) else {
            return false;
        };
        if let Some(video) = self.video() {
            video.set_playback_rate(previous);
        }
        let _ = self.ui.osd.try_set(None);
        log(&format!("×2 снято: обратно {previous}"));
        true
    }

    /// Блокировка 🔒 (№31): панель и жесты выключены, ориентация закреплена
    /// у хозяина. Снимается кнопкой «Разблокировать».
    pub(super) fn toggle_lock(self) {
        let on = !self.ui.locked.get_untracked();
        let _ = self.ui.locked.try_set(on);
        bridge::orientation_lock(on);
        if on {
            let _ = self.ui.menu.try_set(false);
            let _ = self.ui.pane.try_set(None);
            let _ = self.ui.visible.try_set(false);
            self.say("Экран заблокирован");
            self.show_unlock();
        } else {
            let _ = self.ui.unlock_shown.try_set(false);
            let _ = self.core.try_update_value(|core| core.unlock.clear());
            self.say("Экран разблокирован");
            self.poke();
        }
        log(&format!("блокировка: {}", if on { "вкл" } else { "выкл" }));
    }

    fn show_unlock(self) {
        let _ = self.ui.unlock_shown.try_set(true);
        let _ = self.core.try_update_value(|core| {
            core.unlock.start(3_000, false, move || {
                let _ = self.ui.unlock_shown.try_set(false);
            });
        });
    }

    /// Двойное касание: ±10 с по краям, с накоплением в серии (№28).
    fn double_tap(self, share: f64, now: f64) {
        let zone = rules::tap_zone(share);
        if zone == rules::TapZone::Centre {
            self.toggle_play();
            return;
        }
        let step = if zone == rules::TapZone::Back {
            -rules::DOUBLE_TAP_STEP
        } else {
            rules::DOUBLE_TAP_STEP
        };
        let total = self
            .core
            .try_update_value(|core| {
                let total = match core.streak {
                    Some((at, was, sum))
                        if was == zone && now - at < rules::DOUBLE_TAP_STREAK_MS =>
                    {
                        sum + step
                    }
                    _ => step,
                };
                core.streak = Some((now, zone, total));
                // Третье касание серии тоже двойное: окно продлевается.
                core.last_tap = Some((now, share));
                total
            })
            .unwrap_or(step);
        self.seek_by(step);
        let side = if zone == rules::TapZone::Back {
            "back"
        } else {
            "forward"
        };
        self.show_osd_at(rules::shift_label(total), Some(side));
    }

    // ── хозяин вебвью: «назад» и поворот ──

    /// «Назад» в театре, с открытым меню или панелью сначала закрывает
    /// их — и только потом уходит с экрана. Слушатель на окне в фазе
    /// перехвата: он раньше слушателя каркаса на документе.
    pub(super) fn listen_host(self) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let back = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if !self.active.get_untracked() {
                return;
            }
            let ui = self.ui;
            let handled = if ui.menu.get_untracked() {
                self.close_menu();
                true
            } else if ui.pane.with_untracked(|value| value.is_some()) {
                let _ = ui.pane.try_set(None);
                true
            } else if ui.fullscreen.get_untracked() != Fullscreen::Off {
                self.exit_fullscreen();
                true
            } else {
                false
            };
            if handled {
                event.prevent_default();
                event.stop_immediate_propagation();
            }
        });
        let _ = window.add_event_listener_with_callback_and_bool(
            "anix:back",
            back.as_ref().unchecked_ref(),
            true,
        );
        let rotate = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            let detail = event
                .dyn_ref::<web_sys::CustomEvent>()
                .map(|event| event.detail())
                .unwrap_or(JsValue::UNDEFINED);
            // Кнопка сессии хозяина (Android, №35): гарнитура, шторка.
            if let Some(action) = reflect(&detail, "media").as_string() {
                self.session_action(&action, reflect(&detail, "seekTime").as_f64());
                return;
            }
            // Окно PiP хозяина открылось или закрылось (этап 4b).
            if let Some(pip) = reflect(&detail, "pip").as_bool()
                && self.active.get_untracked()
            {
                let _ = self.ui.pip.try_set(pip);
                log(&format!("PiP: {}", if pip { "в окне" } else { "обратно" }));
                // Из PiP — обратно в полный экран: плеера на странице нет,
                // и без него видео осталось бы невидимым. Закрытое крестиком
                // окно (`pause`) не возвращает — там пауза ниже.
                if !pip
                    && self.ui.only_full.get_untracked()
                    && self.ui.fullscreen.get_untracked() == Fullscreen::Off
                    && reflect(&detail, "pause").as_bool() != Some(true)
                {
                    self.enter_fullscreen();
                }
            }
            // Наушники отключены (№41) или окно PiP закрыли крестиком:
            // пауза у плеера показанного экрана.
            if reflect(&detail, "pause").as_bool() == Some(true) {
                if self.active.get_untracked()
                    && let Some(video) = self.video()
                {
                    let _ = video.pause();
                    log("пауза: наушники отключены");
                }
                return;
            }
            let orientation = reflect(&detail, "orientation")
                .as_string()
                .unwrap_or_default();
            self.on_rotation(&orientation);
        });
        if let Some(document) = window.document() {
            let _ = document
                .add_event_listener_with_callback("anix:player", rotate.as_ref().unchecked_ref());
        }
        let _ = self.core.try_update_value(|core| {
            core.host_listeners.push(("anix:back", true, back));
            core.host_listeners.push(("anix:player", false, rotate));
        });
    }

    /// Поворот (№32): в альбомную при видимом играющем плеере — полный
    /// экран; обратно в портрет — выход, если входили поворотом.
    fn on_rotation(self, orientation: &str) {
        // Без плеера на странице полный экран открывает касание серии, а
        // закрывает «назад»: поворот ни то ни другое не решает.
        if !self.active.get_untracked()
            || self.ui.only_full.get_untracked()
            || self.ui.native.get_untracked()
            || self.ui.locked.get_untracked()
        {
            return;
        }
        // Окно PiP вытянуто по кадру — это не поворот телефона (этап 4b).
        let pip = self.ui.pip.get_untracked()
            || document()
                .and_then(|document| document.document_element())
                .is_some_and(|root| root.has_attribute("data-pip"));
        if pip {
            return;
        }
        // Поворот, который сделал сам полный экран (хозяин ставит альбомную),
        // — не повод входить ещё раз: запрос ещё в пути, а второй получит
        // отказ и уведёт в театр поверх полного экрана.
        let pending = self
            .core
            .try_with_value(|core| core.fullscreen_pending)
            .unwrap_or(false);
        let element = document()
            .map(|document| !reflect(&document, "fullscreenElement").is_null())
            .unwrap_or(false);
        let immersive = document()
            .and_then(|document| document.document_element())
            .is_some_and(|root| root.has_attribute("data-immersive"));
        let fullscreen = self.ui.fullscreen.get_untracked() != Fullscreen::Off
            || pending
            || element
            || immersive;
        let playing = !self.ui.paused.get_untracked();
        if orientation == "landscape" && playing && !fullscreen {
            log("поворот в альбомную — полный экран");
            let _ = self.core.try_update_value(|core| core.rotated_in = true);
            self.enter_fullscreen();
        } else if orientation == "portrait"
            && fullscreen
            && self
                .core
                .try_with_value(|core| core.rotated_in)
                .unwrap_or(false)
        {
            log("поворот в портрет — выход из полного экрана");
            let _ = self.core.try_update_value(|core| core.rotated_in = false);
            self.exit_fullscreen();
        }
    }
}

/// «Плеер открывается»: метка на `<html>`, пока идёт запрос полного
/// экрана (`app.css`, зона P5). Плеер на это время — на всё окно.
fn set_opening(on: bool) {
    let Some(root) = document().and_then(|document| document.document_element()) else {
        return;
    };
    let _ = if on {
        root.set_attribute("data-player-opening", "")
    } else {
        root.remove_attribute("data-player-opening")
    };
}

/// Кнопка панели: подпись — и доступное имя, и подсказка.
fn control_button(
    label: Signal<String>,
    icon: Signal<String>,
    control: &'static str,
    action: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="player-button"
            data-player-control=control
            aria-label=move || label.get()
            title=move || label.get()
            on:click=move |_| action()
        >
            // Панель плеера — значки 24 Light, пауза/воспроизведение — Fill
            // (DESIGN.md → «Окна и панель плеера»).
            <Icon name=icon size=IconSize::Lg filled={control == "play"} />
        </button>
    }
}

/// Кнопка центральной группы телефона: значок Fill без подложки (3.3).
fn center_button(
    label: String,
    icon: &'static str,
    control: &'static str,
    action: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="player-button player-center-side"
            data-player-control=control
            aria-label=label.clone()
            title=label
            on:click=move |event| {
                event.stop_propagation();
                action.run(());
            }
        >
            <Icon name=icon size=IconSize::Lg filled=true />
        </button>
    }
}

/// Слои над видео: всё, кроме самого `<video>`.
#[component]
pub fn PlayerLayers(ctx: Ctx) -> impl IntoView {
    let ui = ctx.ui;

    // Окно плеера открыто одно: настройки, скорость, серии, озвучка или
    // справка. Открылось одно — прежнее закрывается; пришёл экран ошибки
    // или конца серии — закрываются все. Раньше меню и карточка могли
    // лежать друг на друге (замечание владельца, 2026-11-08).
    Effect::new(move |previous: Option<bool>| {
        let open = ui.menu.get();
        if open && previous != Some(true) {
            let _ = ui.pane.try_set(None);
        }
        open
    });
    Effect::new(move |previous: Option<bool>| {
        let open = ui.pane.with(|value| value.is_some());
        if open && previous != Some(true) && ui.menu.get_untracked() {
            let _ = ui.menu.try_set(false);
        }
        open
    });
    Effect::new(move |_| {
        if ctx.error.with(|value| value.is_some()) || ui.ended.get() {
            let _ = ui.menu.try_set(false);
            let _ = ui.pane.try_set(None);
        }
    });
    let hooks = ctx.hooks;
    let fullscreen_on = move || ui.fullscreen.get() != Fullscreen::Off;

    // ── шкала ──
    let track = NodeRef::<leptos::html::Div>::new();
    let share_at = move |event: &web_sys::PointerEvent| -> f64 {
        let Some(track) = track.get_untracked() else {
            return 0.0;
        };
        let rect = track.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return 0.0;
        }
        ((f64::from(event.client_x()) - rect.left()) / rect.width()).clamp(0.0, 1.0)
    };
    let last_drag_seek = StoredValue::new(0.0_f64);
    let seek_share = move |share: f64| {
        let duration = ui.duration.get_untracked();
        if duration > 0.0 {
            ctx.seek_to(duration * share);
        }
    };
    let progress = move || {
        let share = ui
            .dragging
            .get()
            .unwrap_or_else(|| rules::fraction(ui.time.get(), ui.duration.get()));
        format!(
            "--progress: {:.4}; --buffered: {:.4}",
            share,
            rules::fraction(ui.buffered.get(), ui.duration.get())
        )
    };
    let segments = move || {
        let duration = ui.duration.get();
        let Some(layout) = ui.layout.get() else {
            return Vec::new();
        };
        [
            ("opening", layout.skip.opening),
            ("ending", layout.skip.ending),
        ]
        .into_iter()
        .filter_map(|(kind, span)| {
            let span = span?;
            (duration > 0.0).then(|| {
                let left = span.start / duration * 100.0;
                let width = (span.end - span.start) / duration * 100.0;
                view! {
                    <span
                        class="player-segment"
                        data-segment=kind
                        style=format!("left: {left:.3}%; width: {width:.3}%")
                    ></span>
                }
            })
        })
        .collect::<Vec<_>>()
    };
    let preview = move || {
        let share = ui.dragging.get().or_else(|| ui.hover.get())?;
        let duration = ui.duration.get();
        let second = duration * share;
        let chapter = ui.layout.get().and_then(|layout| {
            let inside = |span: Option<bridge::SkipRange>| {
                span.is_some_and(|span| second >= span.start && second < span.end)
            };
            if inside(layout.skip.opening) {
                Some("Опенинг")
            } else if inside(layout.skip.ending) {
                Some("Эндинг")
            } else {
                None
            }
        });
        Some(view! {
            <span class="player-preview" style=format!("left: {:.3}%", share * 100.0)>
                {rules::clock(second)}
                {chapter.map(|chapter| view! { <span class="player-preview-chapter">{chapter}</span> })}
            </span>
        })
    };

    // ── время ──
    let time_label = move || {
        let duration = ui.duration.get();
        // Пока тянут ползунок — время под пальцем, а не играющее.
        let time = ui
            .dragging
            .get()
            .map_or_else(|| ui.time.get(), |share| share * duration);
        if ui.remaining.get() {
            format!(
                "−{} / {}",
                rules::clock(duration - time),
                rules::clock(duration)
            )
        } else {
            format!("{} / {}", rules::clock(time), rules::clock(duration))
        }
    };

    // Текущее качество словом: «720p», при «Авто» — «Авто».
    let quality_text = move || {
        if ui.master.get() && ui.auto.get() {
            "Авто".to_string()
        } else {
            let quality = ctx.quality.get();
            if quality > 0 {
                format!("{quality}p")
            } else {
                "Качество".to_string()
            }
        }
    };
    let has_previous = move || ui.neighbours.get().is_some_and(|n| n.previous.is_some());
    let next_here = move || {
        ui.neighbours
            .get()
            .and_then(|n| n.next)
            .filter(|next| next.same_voiceover)
    };
    let web_pip = document()
        .map(|document| reflect(&document, "pictureInPictureEnabled").as_bool() == Some(true))
        .unwrap_or(false);
    let pip_available = move || web_pip || ui.host_pip.get();
    let touch_screen = web_sys::window()
        .and_then(|window| window.match_media("(any-pointer: coarse)").ok().flatten())
        .is_some_and(|query| query.matches());
    let many_voiceovers = move || hooks.voiceovers.with(|value| value.len()) > 1;
    let beside_column = move || {
        hooks.beside_column.get() && ui.fullscreen.get() == Fullscreen::Off && !ui.pip.get()
    };
    let current_position = move || ui.episode.get();

    // Перемотка опенинга ⏩ — в ряду всегда, пока у серии есть длительность
    // (1.3). Подписи нет, имя называет действие; Fill — внутри размеченного
    // участка. На десктопе в подсказке ещё и клавиша.
    // Узел один на всю серию: меняются имя и начертание, а не сама кнопка —
    // иначе она пересоздавалась бы на каждой секунде и теряла фокус.
    let skip_label = move || {
        ctx.skip_action()
            .map(|action| action.label(ctx.next_position()))
            .unwrap_or_default()
    };
    let skip_button = move || {
        view! {
            <Show when=move || ctx.skip_action().is_some()>
                <button
                    type="button"
                    class="player-button"
                    data-player-control="skip"
                    aria-label=skip_label
                    title=move || {
                        if ui.only_full.get() {
                            skip_label()
                        } else {
                            format!("{} (S)", skip_label())
                        }
                    }
                    on:click=move |event| {
                        event.stop_propagation();
                        ctx.interacted();
                        ctx.skip();
                    }
                >
                    <Icon
                        name="fast-forward"
                        size=IconSize::Lg
                        filled=Signal::derive(move || ctx.skip_action().is_some_and(|action| action.marked()))
                    />
                </button>
            </Show>
        }
    };

    // Над кадром при опенинге — только плашка автопропуска (если он
    // включён): своей кнопки «Пропустить» поверх видео нет, перемотка — ⏩
    // в ряду панели и клавиша S.
    let autoskip = move || {
        ui.autoskip.get().map(|segment| {
            let (text, kind) = match segment {
                rules::Segment::Opening => ("Пропускаем опенинг", "opening"),
                rules::Segment::Ending => ("Пропускаем эндинг", "ending"),
            };
            view! {
                    <div class="player-autoskip" role="status" data-autoskip=kind on:click=|event| event.stop_propagation()>
                        <span class="player-autoskip-text">{text}</span>
                        <button
                            type="button"
                            class="player-autoskip-cancel"
                            data-autoskip-cancel=""
                            on:click=move |_| {
                                ctx.interacted();
                                ctx.cancel_autoskip(true);
                            }
                        >
                            "Отмена"
                        </button>
                    </div>
                }
        })
    };

    let card = move || {
        let left = ui.card.get()?;
        let next = ui.neighbours.get().and_then(|n| n.next)?;
        let position = next.position;
        let body = if next.ask_still_watching {
            view! {
                <p class="player-card-title">"Вы ещё смотрите?"</p>
                <div class="player-card-actions">
                    <button type="button" class="btn btn--primary" on:click=move |_| {
                        bridge::player_interaction();
                        ctx.go_next(false);
                    }>{format!("Смотреть серию {position}")}</button>
                    <button type="button" class="btn btn--secondary" on:click=move |_| {
                        let _ = ui.card_dismissed.try_set(true);
                        ctx.clear_card();
                    }>"Хватит"</button>
                </div>
            }
            .into_any()
        } else if !next.same_voiceover {
            let name = next.voiceover_name.clone();
            let (voiceover, source) = (next.voiceover_id, next.source_id);
            view! {
                <p class="player-card-title">{format!("Серия {position} есть в озвучке {name}")}</p>
                <div class="player-card-actions">
                    <button type="button" class="btn btn--primary" on:click=move |_| {
                        bridge::player_interaction();
                        ctx.clear_card();
                        hooks.on_voiceover.run((voiceover, Some(source), position, 0.0));
                    }>{format!("Смотреть в {}", next.voiceover_name)}</button>
                    <button type="button" class="btn btn--secondary" on:click=move |_| {
                        let _ = ui.pane.try_set(Some(Pane::Voiceover));
                    }>"Выбрать озвучку"</button>
                </div>
            }
            .into_any()
        } else {
            view! {
                <p class="player-card-title">
                    {format!("Следующая серия {position}")}
                    {left.map(|left| view! { <span class="player-card-countdown">{format!(" через {left}")}</span> })}
                </p>
                <div class="player-card-actions">
                    <button type="button" class="btn btn--primary" on:click=move |_| ctx.go_next(false)>
                        "Смотреть"
                    </button>
                    <button type="button" class="btn btn--secondary" on:click=move |_| {
                        let _ = ui.card_dismissed.try_set(true);
                        ctx.clear_card();
                    }>"Досмотреть титры"</button>
                </div>
            }
            .into_any()
        };
        Some(view! {
            <div class="player-card" data-next-card=if left.is_some() { "countdown" } else { "still" } on:click=|event| event.stop_propagation()>
                {body}
            </div>
        })
    };

    let resume = move || {
        let second = ui.resume_hint.get()?;
        Some(view! {
            <div class="player-resume" data-player-resume="">
                <span>{format!("Продолжаем с {}", rules::clock(second))}</span>
                <button type="button" class="player-link" on:click=move |event| {
                    event.stop_propagation();
                    ctx.interacted();
                    ctx.seek_to(0.0);
                    let _ = ui.resume_hint.try_set(None);
                }>"С начала"</button>
            </div>
        })
    };

    // ── меню ──
    let menu = move || {
        ui.menu.get().then(|| {
            let rates = move || rules::RATES
                .iter()
                .map(|&rate| {
                    let current = move || (ui.rate.get() - rate).abs() < 0.01;
                    view! {
                        <button
                            type="button"
                            role="menuitemradio"
                            class="player-menu-item"
                            data-rate=rate.to_string()
                            aria-checked=move || current().to_string()
                            on:click=move |_| {
                                ctx.interacted();
                                ctx.set_rate(rate);
                                // Открыли кнопкой скорости — выбор и есть
                                // всё, зачем пришли.
                                if ui.menu_kind.get_untracked() == MenuKind::Speed {
                                    ctx.close_menu();
                                }
                            }
                        >
                            {rules::rate_label(rate)}
                        </button>
                    }
                })
                .collect::<Vec<_>>();
            let qualities = move || ui
                .variants
                .get()
                .into_iter()
                .map(|quality| {
                    let current = move || !(ui.master.get() && ui.auto.get()) && ctx.quality.get() == quality;
                    view! {
                        <button
                            type="button"
                            role="menuitemradio"
                            class="player-menu-item"
                            data-quality=quality.to_string()
                            aria-checked=move || current().to_string()
                            on:click=move |_| {
                                ctx.interacted();
                                ctx.close_menu();
                                ctx.switch_quality(quality);
                            }
                        >
                            {format!("{quality}p")}
                        </button>
                    }
                })
                .collect::<Vec<_>>();
            view! {
                <div
                    class="player-menu"
                    role="menu"
                    aria-label=move || match ui.menu_kind.get() {
                        MenuKind::Settings => "Настройки плеера",
                        kind => kind.title(),
                    }
                    data-player-menu=move || ui.menu_kind.get().attr()
                    on:click=|event| event.stop_propagation()
                >
                    // Шапка — та же, что у карточек серий, озвучки и
                    // справки: название и ✕. Окна плеера устроены одинаково.
                    <div class="player-pane-head">
                        <p class="player-pane-title">
                            {move || ui.menu_kind.get().title()}
                        </p>
                        <button
                            type="button"
                            class="player-button"
                            data-player-close=""
                            aria-label="Закрыть"
                            on:click=move |_| ctx.close_menu()
                        >
                            <Icon name="x" size=IconSize::Md />
                        </button>
                    </div>
                    <div class="player-menu-body">
                    // На телефоне эти кнопки уходят из ряда в меню (§4.8).
                    <div class="player-menu-phone" hidden=move || ui.only_full.get()>
                        <button type="button" class="player-menu-item" on:click=move |_| {
                            ctx.close_menu();
                            let _ = ui.pane.try_set(Some(Pane::Episodes));
                        }>"Серии"</button>
                        <Show when=many_voiceovers>
                            <button type="button" class="player-menu-item" on:click=move |_| {
                                ctx.close_menu();
                                let _ = ui.pane.try_set(Some(Pane::Voiceover));
                            }>"Озвучка"</button>
                        </Show>
                        <button type="button" class="player-menu-item" on:click=move |_| ctx.toggle_mute()>
                            {move || if ui.muted.get() { "Звук: выкл" } else { "Звук: вкл" }}
                        </button>
                    </div>
                    // Скорость — своей кнопкой в панели, на всех платформах: она
                    // открывает это же меню, но только со скоростью. В ⚙ её
                    // нет — настройки и скорость не открываются вместе.
                    <Show when=move || ui.menu_kind.get() == MenuKind::Speed>
                        <div class="player-menu-grid">{rates()}</div>
                    </Show>
                    // Качество — у ⚙ и у своей кнопки телефона (3.2); у
                    // кнопки качества заголовок раздела уже в шапке окна.
                    <Show when=move || ui.menu_kind.get() != MenuKind::Speed>
                    <Show when=move || ui.menu_kind.get() == MenuKind::Settings>
                        <p class="player-menu-title">"Качество"</p>
                    </Show>
                    {move || if ui.local.get() {
                        // Скачанное — одним качеством, без сети выбирать не из чего.
                        let quality = ctx.quality.get();
                        let text = if quality > 0 { format!("Скачано, {quality}p") } else { "Скачано".to_owned() };
                        view! { <p class="player-menu-note" data-player-local-quality="">{text}</p> }.into_any()
                    } else {
                        let auto = view! {
                            <Show when=move || ui.master.get()>
                                <button
                                    type="button"
                                    role="menuitemradio"
                                    class="player-menu-item player-menu-item--wide"
                                    data-quality="auto"
                                    aria-checked=move || ui.auto.get().to_string()
                                    on:click=move |_| {
                                        ctx.interacted();
                                        ctx.close_menu();
                                        ctx.switch_auto();
                                    }
                                >
                                    {move || match (ui.auto.get(), ui.level.get()) {
                                        (true, level) if level > 0 => format!("Авто, {level}p"),
                                        _ => "Авто".to_owned(),
                                    }}
                                </button>
                            </Show>
                        };
                        view! { <div class="player-menu-grid">{auto}{qualities()}</div> }.into_any()
                    }}
                    </Show>
                    // Остальное — только у ⚙.
                    <Show when=move || ui.menu_kind.get() == MenuKind::Settings>
                    <p class="player-menu-title">"Масштаб"</p>
                    <div class="player-menu-grid player-menu-grid--three">
                        {rules::Fit::ALL
                            .into_iter()
                            .map(|fit| view! {
                                <button
                                    type="button"
                                    role="menuitemradio"
                                    class="player-menu-item"
                                    data-fit=fit.attr()
                                    aria-checked=move || (ui.fit.get() == fit).to_string()
                                    on:click=move |_| {
                                        ctx.interacted();
                                        let _ = ui.fit.try_set(fit);
                                        ctx.say(&format!("Масштаб: {}", fit.label().to_lowercase()));
                                    }
                                >
                                    {fit.label()}
                                </button>
                            })
                            .collect::<Vec<_>>()}
                    </div>
                    <button
                        type="button"
                        role="menuitemcheckbox"
                        class="player-menu-item player-menu-toggle"
                        data-menu-autoskip=""
                        aria-checked=move || ui.auto_skip_on.get().to_string()
                        on:click=move |_| {
                            ctx.interacted();
                            ctx.toggle_auto_skip();
                        }
                    >
                        <span>"Пропускать опенинг и эндинг"</span>
                        <span class="player-menu-state">{move || if ui.auto_skip_on.get() { "Вкл" } else { "Выкл" }}</span>
                    </button>
                    <button
                        type="button"
                        class="player-menu-item player-menu-toggle player-menu-keys"
                        data-menu-help=""
                        on:click=move |_| {
                            ctx.close_menu();
                            let _ = ui.pane.try_set(Some(Pane::Help));
                        }
                    >
                        <span>"Горячие клавиши"</span>
                        <span class="player-menu-state">"?"</span>
                    </button>
                    </Show>
                    </div>
                </div>
            }
        })
    };

    // ── панели серий и озвучки ──
    let pane = move || {
        let kind = ui.pane.get()?;
        let body = match kind {
            Pane::Episodes => {
                let marks = hooks.marks.get();
                let current = current_position();
                hooks
                    .episodes
                    .get()
                    .into_iter()
                    .map(|episode| {
                        let position = episode.position;
                        let mark = marks.iter().find(|mark| mark.position == position).copied();
                        // Сетка номеров, как скорости в ⚙ (замечание с Windows,
                        // 2026-11-04): шторка во всю высоту ради одного номера
                        // была неудобна. Название и отметка — в подсказке.
                        let (state, percent) = match mark {
                            Some(mark) if mark.finished => ("просмотрено".to_string(), 100),
                            Some(mark) if mark.percent > 0 => (format!("{} %", mark.percent), mark.percent),
                            _ => (String::new(), 0),
                        };
                        let title = [
                            Some(format!("{position} серия")),
                            episode.name.clone().filter(|name| !name.is_empty()),
                            episode.is_filler.then(|| "филлер".to_owned()),
                            (!state.is_empty()).then_some(state),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ");
                        view! {
                            <button
                                type="button"
                                class="player-pane-row player-episode"
                                aria-current=(Some(position) == current).then_some("true")
                                aria-label=title.clone()
                                title=title
                                data-filler=episode.is_filler.then_some("")
                                data-watched=(percent >= 100).then_some("")
                                on:click=move |_| {
                                    bridge::player_interaction();
                                    let _ = ui.pane.try_set(None);
                                    hooks.on_episode.run((position, false));
                                }
                            >
                                {position}
                                {(percent > 0 && percent < 100).then(|| view! {
                                    <span class="player-episode-progress" style=format!("width: {percent}%")></span>
                                })}
                            </button>
                        }
                        .into_any()
                    })
                    .collect::<Vec<_>>()
            }
            Pane::Voiceover => {
                let current = hooks.voiceover_id.get();
                hooks
                    .voiceovers
                    .get()
                    .into_iter()
                    .map(|voiceover| {
                        let id = voiceover.id;
                        view! {
                            <button
                                type="button"
                                class="player-pane-row"
                                aria-current=(Some(id) == current).then_some("true")
                                on:click=move |_| {
                                    bridge::player_interaction();
                                    let _ = ui.pane.try_set(None);
                                    if Some(id) != current {
                                        let second = ctx.video().map(|v| v.current_time()).unwrap_or(0.0);
                                        if let Some(position) = ctx.position() {
                                            ctx.save(true);
                                            hooks.on_voiceover.run((id, None, position, second));
                                        }
                                    }
                                }
                            >
                                <span class="player-pane-name">{voiceover.name.clone()}</span>
                                <span class="player-pane-note">{crate::components::counted(i64::from(voiceover.episodes_count), "серия", "серии", "серий")}</span>
                            </button>
                        }
                        .into_any()
                    })
                    .collect::<Vec<_>>()
            }
            Pane::Help => rules::key_help(ui.skip_step.get())
                .into_iter()
                .map(|(keys, what)| {
                    view! {
                        <div class="player-pane-row player-help-row">
                            <kbd class="player-help-keys">{keys}</kbd>
                            <span class="player-pane-name">{what}</span>
                        </div>
                    }
                    .into_any()
                })
                .collect::<Vec<_>>(),
        };
        let (title, name) = match kind {
            Pane::Episodes => ("Серии", "episodes"),
            Pane::Voiceover => ("Озвучка", "voiceover"),
            Pane::Help => ("Горячие клавиши", "help"),
        };
        Some(view! {
            <div class="player-pane" role="dialog" aria-label=title data-player-pane=name on:click=|event| event.stop_propagation()>
                <div class="player-pane-head">
                    <p class="player-pane-title">{title}</p>
                    <button type="button" class="player-button" data-player-close="" aria-label="Закрыть" on:click=move |_| { let _ = ui.pane.try_set(None); }>
                        <Icon name="x" size=IconSize::Md />
                    </button>
                </div>
                <div class="player-pane-list" class:player-pane-list--grid=matches!(kind, Pane::Episodes)>{body}</div>
            </div>
        })
    };

    // ── экраны поверх ──
    let error_pane = move || {
        let message = ctx.error.get()?;
        let details = ui.details.get();
        let copy_text = details.clone();
        Some(view! {
            <div class="player-screen player-error" role="alert" on:click=|event| event.stop_propagation()>
                <p class="player-screen-title">{message}</p>
                <div class="player-card-actions">
                    <button type="button" class="btn btn--primary" on:click=move |_| ctx.retry()>"Повторить"</button>
                    <Show when=many_voiceovers>
                        <button type="button" class="btn btn--secondary" on:click=move |_| {
                            let _ = ui.pane.try_set(Some(Pane::Voiceover));
                        }>"Другая озвучка"</button>
                    </Show>
                </div>
                <details class="player-details">
                    <summary>"Подробности"</summary>
                    <pre>{details}</pre>
                    <button type="button" class="player-link" on:click=move |_| {
                        let text = copy_text.clone();
                        leptos::task::spawn_local(async move {
                            let copied = crate::release::copy_to_clipboard(&text).await;
                            ctx.say(if copied { "Подробности скопированы" } else { "Буфер обмена недоступен" });
                        });
                    }>"Скопировать"</button>
                </details>
            </div>
        })
    };

    let end_screen = move || {
        if !ui.ended.get() || ctx.error.with(|value| value.is_some()) {
            return None;
        }
        let next = ui.neighbours.get().and_then(|n| n.next);
        Some(view! {
            <div class="player-screen" data-player-ended="" on:click=|event| event.stop_propagation()>
                <p class="player-screen-title">"Серия закончилась"</p>
                <div class="player-card-actions">
                    {next.map(|next| view! {
                        <button type="button" class="btn btn--primary" on:click=move |_| ctx.go_next(false)>
                            {format!("Следующая серия {}", next.position)}
                        </button>
                    })}
                    <button type="button" class="btn btn--secondary" on:click=move |_| {
                        let _ = ui.ended.try_set(false);
                        ctx.seek_to(0.0);
                        ctx.toggle_play();
                    }>"Повторить"</button>
                </div>
            </div>
        })
    };

    let offline = RwSignal::from(bridge::offline());
    let offline_badge = move || {
        (offline.get() && ctx.status.get() != Status::Idle).then(|| {
            view! {
                <div class="player-offline" role="status" data-player-offline="">
                    "Нет сети — доигрываем загруженное"
                </div>
            }
        })
    };

    // Экран загрузки серии: размытый постер, название, номер серии и
    // кольцо акцента — пока нет первого кадра (размотка, загрузка,
    // восстановление). Без него вебвью показывал свою серую заглушку с
    // кнопкой ▶, а потом голую крутилку на чёрном: «загрузка очень дешёвая,
    // стандартная браузерная» (телефон, 2026-11-08). Как в оригинале:
    // загрузка — это тоже экран серии, а не пустое окно.
    let proxy = use_context::<bridge::ProxyBase>();
    let veil = move || {
        let status = ctx.status.get();
        let first_frame = ui.started.get();
        let shown = matches!(status, Status::Resolving | Status::Loading)
            || (status == Status::Recovering && !first_frame)
            || (ui.buffering.get() && !first_frame);
        shown.then(|| {
            let position = current_position();
            let image = ctx
                .core
                .try_with_value(|core| core.episode.as_ref().and_then(|episode| episode.image.clone()))
                .flatten()
                .map(|image| {
                    let base = proxy.and_then(|proxy| proxy.0.get_untracked());
                    bridge::image(&base, &image, 480)
                });
            let line = match status {
                Status::Resolving => "Ищем видео",
                Status::Recovering => "Восстанавливаем",
                _ => "Загружаем",
            };
            view! {
                <div class="player-veil" data-player-veil="" role="status" aria-live="polite">
                    {image.map(|src| view! {
                        <img class="player-veil-backdrop" src=src alt="" aria-hidden="true" decoding="async" />
                    })}
                    <div class="player-veil-body">
                        <span class="player-ring" aria-hidden="true"></span>
                        <p class="player-veil-title">{ctx.title()}</p>
                        <p class="player-veil-episode">
                            {position.map(|p| format!("{p} серия")).unwrap_or_default()}
                        </p>
                        <p class="player-veil-status">{line}</p>
                    </div>
                </div>
            }
        })
    };

    let buffering = move || {
        // Пока виден экран загрузки, вторая крутилка поверх него не нужна.
        let first_frame = ui.started.get();
        (ui.buffering.get() && first_frame).then(|| {
            view! {
                <div class="player-buffering" data-player-buffering="" aria-hidden="true">
                    <span class="player-ring"></span>
                </div>
            }
        })
    };
    let slow = move || {
        ui.slow.get().then(|| {
            let lower = ctx.lower_quality();
            view! {
                <div class="player-slow" role="status" data-player-slow="" on:click=|event| event.stop_propagation()>
                    <span>"Медленная загрузка"</span>
                    {lower.map(|quality| view! {
                        <button type="button" class="player-link" on:click=move |_| ctx.switch_quality(quality)>
                            "Понизить качество"
                        </button>
                    })}
                </div>
            }
        })
    };

    // ── телефон: кнопки верхней полосы и центр (3.2–3.5) ──

    // Скорость: текущее значение, на телефоне — с `caret-down` 12.
    let speed_button = move || {
        view! {
            <Show when=move || !ui.native.get()>
                <button
                    type="button"
                    class="player-button player-button--text"
                    data-player-control="speed"
                    aria-label=move || format!("Скорость: {}", rules::rate_label(ui.rate.get()))
                    aria-haspopup="menu"
                    aria-expanded=move || (ui.menu.get() && ui.menu_kind.get() == MenuKind::Speed).to_string()
                    on:click=move |event| {
                        event.stop_propagation();
                        ctx.interacted();
                        ctx.toggle_menu(MenuKind::Speed);
                    }
                >
                    <span>{move || rules::rate_label(ui.rate.get())}</span>
                    <Show when=move || ui.only_full.get()>
                        <Icon name="caret-down" size=IconSize::Xs />
                    </Show>
                </button>
            </Show>
        }
    };
    // Качество: «720p ▾», при «Авто» — «Авто ▾»; открывает то же окно, что
    // раздел «Качество» в ⚙. У скачанной серии выбора нет — и кнопки нет.
    let quality_button = move || {
        view! {
            <Show when=move || !ui.local.get()>
                <button
                    type="button"
                    class="player-button player-button--text"
                    data-player-control="quality"
                    aria-label=move || format!("Качество: {}", quality_text())
                    aria-haspopup="menu"
                    aria-expanded=move || (ui.menu.get() && ui.menu_kind.get() == MenuKind::Quality).to_string()
                    on:click=move |event| {
                        event.stop_propagation();
                        ctx.interacted();
                        ctx.toggle_menu(MenuKind::Quality);
                    }
                >
                    <span>{quality_text}</span>
                    <Icon name="caret-down" size=IconSize::Xs />
                </button>
            </Show>
        }
    };
    let lock_button = move || {
        control_button(
            Signal::stored("Заблокировать экран".into()),
            Signal::stored("lock-simple".into()),
            "lock",
            move || ctx.toggle_lock(),
        )
    };
    // Масштаб по кругу: «Вписать» → «Растянуть» → «Заполнить» (3.4).
    let fit_button = move || {
        view! {
            <button
                type="button"
                class="player-button"
                data-player-control="fit"
                aria-label=move || format!("Масштаб: {}", ui.fit.get().label().to_lowercase())
                title=move || format!("Масштаб: {}", ui.fit.get().label().to_lowercase())
                on:click=move |event| {
                    event.stop_propagation();
                    ctx.interacted();
                    ctx.cycle_fit();
                }
            >
                <Icon name="arrows-out" size=IconSize::Lg />
            </button>
        }
    };
    // ⏮ ⏯ ⏭ по центру кадра: Fill, без подложек. Место под отсутствующую
    // соседнюю серию остаётся пустым — ⏯ всегда точно в центре; при
    // буферизации на месте ⏯ кольцо, а сама кнопка спрятана (3.3).
    let center = move || {
        view! {
            <div class="player-center">
                {move || if has_previous() {
                    center_button("Предыдущая серия".into(), "skip-back", "previous", Callback::new(move |()| ctx.go_previous())).into_any()
                } else {
                    view! { <span class="player-center-gap" aria-hidden="true"></span> }.into_any()
                }}
                {move || if ui.buffering.get() {
                    view! { <span class="player-center-gap player-center-gap--main" aria-hidden="true"></span> }.into_any()
                } else {
                    view! {
                        <button
                            type="button"
                            class="player-button player-center-main"
                            data-player-control="play"
                            aria-label=move || if ui.paused.get() { "Смотреть" } else { "Пауза" }
                            title=move || if ui.paused.get() { "Смотреть" } else { "Пауза" }
                            on:click=move |event| {
                                event.stop_propagation();
                                ctx.interacted();
                                ctx.toggle_play();
                            }
                        >
                            <Icon
                                name=Signal::derive(move || String::from(if ui.paused.get() { "play" } else { "pause" }))
                                size=IconSize::Lg
                                filled=true
                            />
                        </button>
                    }
                    .into_any()
                }}
                {move || if next_here().is_some() {
                    center_button("Следующая серия".into(), "skip-forward", "next", Callback::new(move |()| ctx.go_next(false))).into_any()
                } else {
                    view! { <span class="player-center-gap" aria-hidden="true"></span> }.into_any()
                }}
            </div>
        }
    };
    let top_bar = move || {
        fullscreen_on().then(|| {
            let position = current_position();
            let episode = position.and_then(|position| {
                hooks
                    .episodes
                    .with(|all| all.iter().find(|e| e.position == position).cloned())
            });
            let filler = episode.as_ref().is_some_and(|e| e.is_filler);
            // Имя серии у API обычно повторяет номер («3 серия»), и строка
            // читалась «Серия 3 · 3 серия». Номер из начала имени снимаем,
            // а голое «серия» после него не показываем вовсе.
            let name = episode.and_then(|e| e.name).unwrap_or_default();
            let name = match position {
                Some(p) => {
                    let rest = name
                        .trim()
                        .strip_prefix(&p.to_string())
                        .filter(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
                        .map(|rest| rest.trim_start_matches(['.', ')', '-', '\u{2013}', '\u{2014}', ':', ' ']).trim())
                        .unwrap_or(name.trim())
                        .to_string();
                    if rest.to_lowercase() == "серия" {
                        String::new()
                    } else {
                        rest
                    }
                }
                None => name,
            };
            view! {
                <div class="player-top">
                    <button type="button" class="player-button" aria-label="Выйти из полного экрана" on:click=move |_| ctx.exit_fullscreen()>
                        <Icon name="arrow-left" size=IconSize::Lg />
                    </button>
                    <div class="player-top-text">
                        <p class="player-top-title">{ctx.title()}</p>
                        <p class="player-top-episode">
                            {position.map(|p| format!("Серия {p}")).unwrap_or_default()}
                            {(!name.is_empty()).then(|| format!(" · {name}"))}
                        </p>
                    </div>
                    {filler.then(|| view! { <span class="player-badge">"Филлер"</span> })}
                    // Телефон: справа качество, скорость и замок (3.2).
                    <Show when=move || ui.only_full.get()>
                        <div class="player-top-actions">
                            {quality_button}
                            {speed_button}
                            {lock_button}
                        </div>
                    </Show>
                </div>
            }
        })
    };

    view! {
        <Show when=move || !ui.native.get()>
            // Поверхность щелчков: пауза, двойной щелчок — полный экран.
            <div
                class="player-surface"
                on:pointerdown=move |event: web_sys::PointerEvent| {
                    if event.pointer_type() == "touch" {
                        ctx.touch_down(&event);
                    } else {
                        let _ = ctx.core.try_update_value(|core| core.touched = false);
                    }
                }
                on:pointermove=move |event: web_sys::PointerEvent| {
                    if event.pointer_type() == "touch" {
                        ctx.touch_move(&event);
                    }
                }
                on:pointerup=move |event: web_sys::PointerEvent| {
                    if event.pointer_type() == "touch" {
                        ctx.touch_up(&event);
                    }
                }
                on:pointercancel=move |event: web_sys::PointerEvent| {
                    ctx.release_pointer(event.pointer_id());
                    let _ = ctx.core.try_update_value(|core| core.press.clear());
                    ctx.unboost();
                    // Касание забрала прокрутка или система: свайпа не было.
                    if ctx.core.try_update_value(|core| core.touch.take().is_some()).unwrap_or(false) {
                        log("касание отменено системой");
                    }
                }
                on:click=move |_| {
                    // За касанием приходит и щелчок — он уже обработан.
                    if !ctx.core.try_with_value(|core| core.touched).unwrap_or(false) {
                        ctx.surface_click();
                    }
                }
                on:dblclick=|event| event.prevent_default()
            ></div>
            {move || ui.osd.get().map(|text| view! {
                <div class="player-osd" aria-hidden="true" data-osd-side=move || ui.osd_side.get()>{text}</div>
            })}
            {veil}
            {buffering}
            <Show when=move || ui.locked.get() && ui.unlock_shown.get()>
                <button
                    type="button"
                    class="player-unlock"
                    data-player-unlock=""
                    on:click=move |event| {
                        event.stop_propagation();
                        ctx.toggle_lock();
                    }
                >
                    <Icon name="lock-simple" size=IconSize::Md />
                    "Разблокировать"
                </button>
            </Show>
            <div
                class="player-chrome"
                node_ref=ui.chrome
                data-player-chrome=move || if ui.visible.get() { "visible" } else { "hidden" }
                on:pointerenter=move |_| { let _ = ui.over_chrome.try_set(true); }
                on:pointerleave=move |_| { let _ = ui.over_chrome.try_set(false); }
                on:focusin=move |_| ctx.poke()
            >
                // Телефон: кадр под панелью затемнён (3.1) — слой уходит и
                // приходит вместе с панелью.
                <Show when=move || ui.only_full.get()>
                    <div class="player-dim" aria-hidden="true"></div>
                </Show>
                {top_bar}
                <Show when=move || ui.only_full.get()>{center}</Show>
                <div
                    class="player-timeline"
                    role="slider"
                    tabindex="0"
                    aria-label="Позиция"
                    aria-valuemin="0"
                    aria-valuemax=move || format!("{:.0}", ui.duration.get())
                    aria-valuenow=move || format!("{:.0}", ui.time.get())
                    aria-valuetext=move || rules::timeline_text(ui.time.get(), ui.duration.get())
                    data-player-timeline=""
                    data-dragging=move || ui.dragging.with(|value| value.is_some()).then_some("")
                    style=progress
                    on:pointerdown=move |event: web_sys::PointerEvent| {
                        if let Some(target) = event.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                            let _ = target.set_pointer_capture(event.pointer_id());
                        }
                        ctx.interacted();
                        let share = share_at(&event);
                        let _ = ui.dragging.try_set(Some(share));
                        last_drag_seek.set_value(now_ms());
                        // Палец: ползунок идёт за ним сам, а видео встаёт
                        // туда, где палец отпустили. Перемотка на каждом
                        // шаге перезапрашивала поток, и ползунок отставал от
                        // пальца (телефон, 2026-11-08). Мышь — как раньше.
                        if event.pointer_type() != "touch" {
                            seek_share(share);
                        }
                    }
                    on:pointermove=move |event: web_sys::PointerEvent| {
                        let share = share_at(&event);
                        if ui.dragging.with_untracked(|value| value.is_some()) {
                            let _ = ui.dragging.try_set(Some(share));
                            // Запись позиции не чаще раза в 100 мс (№2).
                            if event.pointer_type() != "touch"
                                && now_ms() - last_drag_seek.get_value() >= 100.0
                            {
                                last_drag_seek.set_value(now_ms());
                                seek_share(share);
                            }
                        } else {
                            let _ = ui.hover.try_set(Some(share));
                        }
                    }
                    on:pointerup=move |event: web_sys::PointerEvent| {
                        if ui.dragging.with_untracked(|value| value.is_some()) {
                            seek_share(share_at(&event));
                            let _ = ui.dragging.try_set(None);
                            ctx.poke();
                        }
                    }
                    on:pointercancel=move |_| { let _ = ui.dragging.try_set(None); }
                    on:pointerleave=move |_| { let _ = ui.hover.try_set(None); }
                >
                    <div class="player-timeline-track" node_ref=track>
                        <span class="player-timeline-buffer"></span>
                        {segments}
                        <span class="player-timeline-played"></span>
                        <span class="player-timeline-thumb"></span>
                    </div>
                    {preview}
                </div>
                <div class="player-bar">
                    <div class="player-bar-group">
                        // На телефоне ⏮ ⏯ ⏭ — в центре кадра (3.3).
                        <Show when=move || !ui.only_full.get()>
                        <Show when=has_previous>
                            {control_button(Signal::stored("Предыдущая серия".into()), Signal::stored("skip-back".into()), "previous", move || ctx.go_previous())}
                        </Show>
                        {control_button(
                            Signal::derive(move || if ui.paused.get() { "Смотреть".into() } else { "Пауза".into() }),
                            Signal::derive(move || if ui.paused.get() { "play".into() } else { "pause".into() }),
                            "play",
                            move || { ctx.interacted(); ctx.toggle_play(); },
                        )}
                        <Show when=move || next_here().is_some()>
                            {control_button(Signal::stored("Следующая серия".into()), Signal::stored("skip-forward".into()), "next", move || ctx.go_next(false))}
                        </Show>
                        </Show>
                        // ⏩ — сразу после ⏭ (1.3); на телефоне — крайняя
                        // справа в нижнем ряду.
                        <Show when=move || !ui.only_full.get()>{skip_button}</Show>
                        // Громкость на телефоне — клавишами телефона: медиа
                        // одно, и ползунок только занимал полпанели.
                        <div class="player-volume" hidden=move || ui.only_full.get()>
                            {control_button(
                                Signal::derive(move || if ui.muted.get() { "Включить звук".into() } else { "Выключить звук".into() }),
                                Signal::derive(move || if ui.muted.get() || ui.volume.get() == 0.0 { "speaker-slash".into() } else { "speaker-high".into() }),
                                "mute",
                                move || ctx.toggle_mute(),
                            )}
                            <input
                                type="range"
                                class="player-volume-range"
                                min="0"
                                max="1"
                                step="0.05"
                                aria-label="Громкость плеера"
                                prop:value=move || if ui.muted.get() { 0.0 } else { ui.volume.get() }
                                on:input=move |event| {
                                    let value = event_target_value(&event).parse::<f64>().unwrap_or(1.0);
                                    ctx.set_volume(value);
                                }
                            />
                        </div>
                        <button
                            type="button"
                            class="player-time"
                            data-player-control="time"
                            aria-label=move || if ui.remaining.get() { "Показать пройденное" } else { "Показать остаток" }
                            on:click=move |_| ui.remaining.update(|on| *on = !*on)
                        >
                            {time_label}
                        </button>
                    </div>
                    <div class="player-bar-group">
                        // На телефоне озвучку и серию выбирают на странице
                        // серий до запуска; в полной панели хватает ⏮ ⏭.
                        // Рядом с колонкой «Серии» (страница в три колонки)
                        // кнопки дублировали бы её — их нет; в полном экране,
                        // театре и в одну колонку они есть (2.5).
                        <Show when=move || many_voiceovers() && !ui.only_full.get() && !beside_column()>
                            // Микрофон: облачко в приложении — комментарии (2.3).
                            {control_button(Signal::stored("Озвучка".into()), Signal::stored("microphone".into()), "voiceover", move || {
                                ctx.interacted();
                                ui.pane.update(|pane| *pane = if *pane == Some(Pane::Voiceover) { None } else { Some(Pane::Voiceover) });
                            })}
                        </Show>
                        <Show when=move || !ui.only_full.get() && !beside_column()>
                            {control_button(Signal::stored("Серии".into()), Signal::stored("rows".into()), "episodes", move || {
                                ctx.interacted();
                                ui.pane.update(|pane| *pane = if *pane == Some(Pane::Episodes) { None } else { Some(Pane::Episodes) });
                            })}
                        </Show>
                        // Скорость — своей кнопкой с текущим значением; на
                        // телефоне она наверху (3.2).
                        <Show when=move || !ui.only_full.get()>{speed_button}</Show>
                        // Шестерёнки на телефоне нет: качество и скорость —
                        // наверху, масштаб — кнопкой, автопропуск — в
                        // настройках приложения (3.4).
                        <Show when=move || !ui.only_full.get()>
                        <button
                            type="button"
                            class="player-button"
                            node_ref=ui.menu_button
                            data-player-control="settings"
                            aria-label="Настройки плеера"
                            title="Настройки плеера"
                            aria-haspopup="menu"
                            aria-expanded=move || ui.menu.get().to_string()
                            on:click=move |event| {
                                event.stop_propagation();
                                ctx.interacted();
                                ctx.toggle_menu(MenuKind::Settings);
                            }
                        >
                            <Icon name="gear-six" size=IconSize::Lg />
                        </button>
                        </Show>
                        // Блокировка — только у пальца (№31): мышью случайно
                        // не нажмёшь. Android — по слову ядра (на эмуляторе
                        // `pointer: coarse` врёт), остальные — по сенсорному
                        // указателю.
                        // На телефоне замок — наверху (3.2).
                        {move || ((touch_screen || ui.host_pip.get()) && !ui.only_full.get()).then(lock_button)}
                        // Масштаб — кнопкой по кругу, только на телефоне: на
                        // десктопе он в ⚙ (3.4).
                        <Show when=move || ui.only_full.get()>{fit_button}</Show>
                        {move || pip_available().then(|| control_button(Signal::stored("Картинка в картинке".into()), Signal::stored("picture-in-picture".into()), "pip", move || ctx.toggle_pip()))}
                        // Без плеера на странице выходить из полного экрана
                        // некуда, кроме как закрыть плеер, — это «назад» в
                        // верхней строке и системная «назад».
                        <Show when=move || ui.only_full.get()>{skip_button}</Show>
                        <button
                            type="button"
                            class="player-button"
                            node_ref=ui.fullscreen_button
                            data-player-control="fullscreen"
                            hidden=move || ui.only_full.get()
                            aria-label=move || if fullscreen_on() { "Выйти из полного экрана" } else { "Полный экран" }
                            title=move || if fullscreen_on() { "Выйти из полного экрана" } else { "Полный экран" }
                            on:click=move |_| { ctx.interacted(); ctx.toggle_fullscreen(); }
                        >
                            <Icon name=Signal::derive(move || String::from(if fullscreen_on() { "corners-in" } else { "corners-out" })) size=IconSize::Lg />
                        </button>
                    </div>
                </div>
            </div>
            // Надстройки — после панели, то есть над её градиентом: порядком
            // в разметке, без `z-index` (1.1). Сам контейнер щелчки не ловит.
            <div class="player-extras">{autoskip} {card} {resume} {slow}</div>
            {menu}
            {pane}
            {end_screen}
            {offline_badge}
        </Show>
        {error_pane}
        <div class="player-live" aria-live="polite">{move || ui.announce.get()}</div>
    }
}

/// Для `move ||` в `view!`: текущее состояние меню закрывается кликом мимо.
pub fn close_menu_outside(ctx: Ctx, event: &web_sys::PointerEvent) {
    if !ctx.ui.menu.get_untracked() {
        return;
    }
    let inside = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|target| {
            target
                .closest(
                    ".player-menu, [data-player-control='settings'], [data-player-control='speed'], [data-player-control='quality']",
                )
                .ok()
                .flatten()
        })
        .is_some();
    if !inside {
        let _ = ctx.ui.menu.try_set(false);
    }
}
