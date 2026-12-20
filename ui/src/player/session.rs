//! Media Session (№35, этап 4d, `docs/PLAYER.md` §4.10).
//!
//! Что играет — системе: «Сейчас играет», медиаклавиши F7–F9, кнопки
//! гарнитуры. Два пути, а выбирает ядро (`host_session` в `player_setup`):
//!
//! - **вебвью** (macOS, Windows): `navigator.mediaSession` — метаданные,
//!   обработчики действий, позиция. Привязки web-sys к ней нестабильны,
//!   поэтому — через `Reflect`;
//! - **хозяин** (Android): в Android WebView Media Session нет (замер S0),
//!   сессию держит активити (`MediaSessionCompat`); сюда приходят её
//!   кнопки событием `anix:player { media }`, туда уходит состояние
//!   командой `player_presentation`.
//!
//! Сессию держит только плеер показанного экрана: экраны не
//! размонтируются (ADR-011), и чужой плеер не должен перехватывать клавиши.
//! Обложка — `blob:`, а не адрес прокси с токеном: адрес уходит из вебвью
//! в систему.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use super::{Ctx, log};
use crate::bridge;

/// Действия, которые мы обрабатываем. Порядок — для снятия.
const ACTIONS: [&str; 7] = [
    "play",
    "pause",
    "seekbackward",
    "seekforward",
    "seekto",
    "previoustrack",
    "nexttrack",
];

/// Шаг медиаклавиш перемотки — тот же, что у J/L и двойного касания.
const SEEK_STEP: f64 = 10.0;

fn reflect(target: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(target, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

fn set(target: &JsValue, name: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(target, &JsValue::from_str(name), value);
}

/// `navigator.mediaSession`, если она есть.
pub(super) fn web_session() -> Option<JsValue> {
    let window: JsValue = web_sys::window()?.into();
    let session = reflect(&reflect(&window, "navigator"), "mediaSession");
    session.is_object().then_some(session)
}

/// `URL.revokeObjectURL` — без фичи `Url` у web-sys.
fn revoke(url: &str) {
    if let Some(window) = web_sys::window() {
        let _ = call(
            &reflect(&window.into(), "URL"),
            "revokeObjectURL",
            &[JsValue::from_str(url)],
        );
    }
}

fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let function = reflect(target, method).dyn_into::<js_sys::Function>()?;
    let list = args.iter().collect::<js_sys::Array>();
    function.apply(target, &list)
}

/// Обработчики сессии вебвью. Замыкания живут здесь, пока сессия наша.
#[derive(Default)]
pub(super) struct Session {
    handlers: Vec<Closure<dyn FnMut(JsValue)>>,
    /// Обложка — `blob:`; отпускается при смене серии.
    artwork: Option<String>,
    /// Серия, для которой поставлены метаданные.
    episode: Option<(i64, i64, i32)>,
}

impl Ctx {
    fn host_session(self) -> bool {
        self.core
            .try_with_value(|core| core.setup.as_ref().is_some_and(|setup| setup.host_session))
            .unwrap_or(false)
    }

    /// Пошло воспроизведение: сессия — наша, состояние «играет».
    pub(super) fn session_playing(self, playing: bool) {
        if !self.active.get_untracked() {
            return;
        }
        if self.host_session() {
            self.publish_host(playing);
            return;
        }
        let Some(session) = web_session() else { return };
        if playing {
            self.install_handlers(&session);
            self.session_metadata(&session);
        } else if reflect(&session, "metadata").is_null()
            || self
                .core
                .try_with_value(|core| core.session.handlers.is_empty())
                .unwrap_or(true)
        {
            // Сессия уже отпущена — `pause` от выгрузки видео её не вернёт.
            return;
        }
        set(
            &session,
            "playbackState",
            &JsValue::from_str(if playing { "playing" } else { "paused" }),
        );
        self.session_position();
    }

    /// Позиция для шкалы «Сейчас играет»: на старте, перемотке, смене
    /// скорости и длительности.
    pub(super) fn session_position(self) {
        if !self.active.get_untracked() {
            return;
        }
        let Some(video) = self.video() else { return };
        let duration = video.duration();
        if !duration.is_finite() || duration <= 0.0 {
            return;
        }
        if self.host_session() {
            self.publish_host(!video.paused());
            return;
        }
        let Some(session) = web_session() else { return };
        let state = js_sys::Object::new();
        set(&state, "duration", &JsValue::from_f64(duration));
        set(
            &state,
            "position",
            &JsValue::from_f64(video.current_time().clamp(0.0, duration)),
        );
        set(
            &state,
            "playbackRate",
            &JsValue::from_f64(video.playback_rate()),
        );
        let _ = call(&session, "setPositionState", &[state.into()]);
    }

    /// Экран скрыт или плеер закрыт: сессию отпускаем — клавиши больше
    /// не наши.
    pub(super) fn session_release(self) {
        if self.host_session() {
            bridge::host_media(None);
            return;
        }
        let Some(session) = web_session() else { return };
        for action in ACTIONS {
            let _ = call(
                &session,
                "setActionHandler",
                &[JsValue::from_str(action), JsValue::NULL],
            );
        }
        set(&session, "playbackState", &JsValue::from_str("none"));
        set(&session, "metadata", &JsValue::NULL);
        let artwork = self
            .core
            .try_update_value(|core| {
                core.session.handlers.clear();
                core.session.episode = None;
                core.session.artwork.take()
            })
            .flatten();
        if let Some(url) = artwork {
            revoke(&url);
        }
    }

    /// Медиаклавиша или кнопка гарнитуры — от вебвью или от хозяина.
    pub(super) fn session_action(self, action: &str, seek_time: Option<f64>) {
        if !self.active.get_untracked() {
            return;
        }
        log(&format!("Media Session: {action}"));
        let Some(video) = self.video() else { return };
        match action {
            "play" => {
                let _ = video.play();
            }
            "pause" => {
                let _ = video.pause();
            }
            "seekbackward" => self.seek_to(video.current_time() - SEEK_STEP),
            "seekforward" => self.seek_to(video.current_time() + SEEK_STEP),
            "seekto" => {
                if let Some(second) = seek_time {
                    self.seek_to(second);
                }
            }
            "previoustrack" => self.go_previous(),
            "nexttrack" => self.go_next(false),
            _ => return,
        }
        bridge::player_interaction();
    }

    fn install_handlers(self, session: &JsValue) {
        if self
            .core
            .try_with_value(|core| !core.session.handlers.is_empty())
            .unwrap_or(true)
        {
            return;
        }
        let mut handlers = Vec::new();
        for action in ACTIONS {
            let handler = Closure::<dyn FnMut(JsValue)>::new(move |details: JsValue| {
                let seek_time = reflect(&details, "seekTime").as_f64();
                self.session_action(action, seek_time);
            });
            // Действие, которого браузер не знает, бросает исключение — не
            // повод отказываться от остальных.
            if call(
                session,
                "setActionHandler",
                &[JsValue::from_str(action), handler.as_ref().clone()],
            )
            .is_ok()
            {
                handlers.push(handler);
            }
        }
        log(&format!(
            "Media Session: обработчиков {} из {}",
            handlers.len(),
            ACTIONS.len()
        ));
        let _ = self
            .core
            .try_update_value(|core| core.session.handlers = handlers);
    }

    fn session_metadata(self, session: &JsValue) {
        let Some(Some(episode)) = self.core.try_with_value(|core| core.episode.clone()) else {
            return;
        };
        let key = (episode.release_id, episode.source_id, episode.position);
        if self.core.try_with_value(|core| core.session.episode) == Some(Some(key)) {
            return;
        }
        let _ = self
            .core
            .try_update_value(|core| core.session.episode = Some(key));
        let Ok(constructor) = reflect(
            &web_sys::window().map(JsValue::from).unwrap_or_default(),
            "MediaMetadata",
        )
        .dyn_into::<js_sys::Function>() else {
            return;
        };
        let init = js_sys::Object::new();
        set(
            &init,
            "title",
            &JsValue::from_str(&format!("{} серия", episode.position)),
        );
        set(&init, "artist", &JsValue::from_str(&episode.title));
        set(&init, "album", &JsValue::from_str("AnixApp"));
        let Ok(metadata) = js_sys::Reflect::construct(&constructor, &js_sys::Array::of1(&init))
        else {
            return;
        };
        set(session, "metadata", &metadata);
        // Обложка догружается: сначала название, картинка — когда приедет.
        if let Some(image) = episode.image {
            let session = session.clone();
            leptos::task::spawn_local(async move {
                let Some(url) = artwork_blob(&image).await else {
                    return;
                };
                if self.core.try_with_value(|core| core.session.episode) != Some(Some(key)) {
                    revoke(&url);
                    return;
                }
                let picture = js_sys::Object::new();
                set(&picture, "src", &JsValue::from_str(&url));
                set(&picture, "sizes", &JsValue::from_str("480x480"));
                set(&metadata, "artwork", &js_sys::Array::of1(&picture));
                set(&session, "metadata", &metadata);
                let previous = self
                    .core
                    .try_update_value(|core| core.session.artwork.replace(url))
                    .flatten();
                if let Some(previous) = previous {
                    revoke(&previous);
                }
            });
        }
    }

    /// Состояние для сессии хозяина (Android).
    fn publish_host(self, playing: bool) {
        let Some(video) = self.video() else { return };
        let Some(Some(episode)) = self.core.try_with_value(|core| core.episode.clone()) else {
            return;
        };
        let duration = video.duration();
        bridge::host_media(Some(bridge::HostMedia {
            title: format!("{} серия", episode.position),
            artist: episode.title,
            playing,
            position: video.current_time(),
            duration: if duration.is_finite() { duration } else { 0.0 },
            rate: video.playback_rate(),
        }));
    }
}

/// Постер в `blob:` — через прокси (ресайз, зеркала), но наружу уходит
/// только `blob:`, без адреса с токеном.
async fn artwork_blob(image: &str) -> Option<String> {
    let base = bridge::proxy_base().await.ok();
    let url = bridge::image(&base, image, 480);
    let window: JsValue = web_sys::window()?.into();
    let promise = call(&window, "fetch", &[JsValue::from_str(&url)]).ok()?;
    let response =
        wasm_bindgen_futures::JsFuture::from(promise.dyn_into::<js_sys::Promise>().ok()?)
            .await
            .ok()?;
    if reflect(&response, "ok").as_bool() != Some(true) {
        return None;
    }
    let promise = call(&response, "blob", &[]).ok()?;
    let blob = wasm_bindgen_futures::JsFuture::from(promise.dyn_into::<js_sys::Promise>().ok()?)
        .await
        .ok()?;
    let create = reflect(&reflect(&window, "URL"), "createObjectURL");
    create
        .dyn_into::<js_sys::Function>()
        .ok()?
        .call1(&JsValue::UNDEFINED, &blob)
        .ok()?
        .as_string()
}
