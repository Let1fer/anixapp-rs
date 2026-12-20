//! Привязка к прослойке движка `engine.js` (ADR-017, `docs/PLAYER.md` §4.2).
//!
//! Граница узкая намеренно: загрузить источник, поставить позицию,
//! пересобрать буфер, подтолкнуть, отпустить — и события обратно. Про
//! `invoke` здесь ничего нет: это медиабиблиотека, а не мост.
//!
//! Если когда-нибудь hls.js заменит движок на Rust (ADR-017, «рассмотрено
//! и отложено»), меняется этот файл и `engine.js`, а не плеер.

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/player/engine.js")]
extern "C" {
    type Handle;

    #[wasm_bindgen(js_name = createEngine)]
    fn create_engine(video: &web_sys::HtmlVideoElement, emit: &js_sys::Function) -> Handle;

    #[wasm_bindgen(method)]
    fn load(
        this: &Handle,
        url: &str,
        engine: &str,
        start: f64,
        options: JsValue,
        level: JsValue,
    ) -> js_sys::Promise;

    #[wasm_bindgen(method, js_name = setLevel)]
    fn set_level(this: &Handle, quality: u32, auto: bool) -> bool;

    #[wasm_bindgen(method, js_name = recoverMedia)]
    fn recover_media(this: &Handle);

    #[wasm_bindgen(method)]
    fn nudge(this: &Handle, position: f64);

    #[wasm_bindgen(method)]
    fn unload(this: &Handle);

    #[wasm_bindgen(method)]
    fn destroy(this: &Handle);

    /// Сколько экземпляров hls.js живы во всём приложении.
    #[wasm_bindgen(js_name = liveEngines)]
    pub fn live_engines() -> u32;
}

/// Событие движка.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EngineEvent {
    /// `ready`, `level`, `worker`, `resumed` или `error`.
    #[serde(rename = "type")]
    pub kind: String,
    // ── ready ──
    pub engine: String,
    pub version: String,
    pub worker: bool,
    pub media_source: String,
    pub levels: u32,
    // ── level ──
    /// Высота кадра уровня, который играет на деле.
    pub quality: u32,
    pub auto: bool,
    // ── error ──
    pub fatal: bool,
    /// `network`, `media` или `other`.
    #[serde(rename = "kind")]
    pub fault: String,
    pub details: String,
    pub status: u16,
}

/// Уровень мастер-плейлиста при загрузке.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Level {
    /// Высота кадра — так уровень записан в мастер-плейлисте ядра.
    pub quality: u32,
    pub auto: bool,
}

/// Настройки hls.js для VOD (`docs/PLAYER.md` §4.3).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HlsOptions {
    /// ManagedMediaSource там, где он есть (замер M1): WebKit сам решает,
    /// когда качать, и бережёт батарею. Задаётся явно, а не умолчанием.
    prefer_managed_media_source: bool,
    enable_worker: bool,
    low_latency_mode: bool,
    max_buffer_length: f64,
    max_max_buffer_length: f64,
    back_buffer_length: f64,
    /// Первая оценка канала до того, как hls.js измерит его сам.
    abr_ewma_default_estimate: f64,
}

impl Default for HlsOptions {
    fn default() -> Self {
        let phone = cfg!(target_os = "android");
        Self {
            prefer_managed_media_source: true,
            enable_worker: true,
            low_latency_mode: false,
            max_buffer_length: 30.0,
            max_max_buffer_length: 120.0,
            back_buffer_length: if phone { 30.0 } else { 60.0 },
            abr_ewma_default_estimate: 5_000_000.0,
        }
    }
}

/// Движок одного `<video>`.
///
/// Замыкание событий живёт рядом с хендлом и роняется только после
/// `destroy()`: иначе JS позвал бы освобождённую память (CLAUDE.md, про
/// замыкания в `setTimeout`).
pub struct Engine {
    handle: Handle,
    _emit: Closure<dyn FnMut(JsValue)>,
}

impl Engine {
    pub fn new(
        video: &web_sys::HtmlVideoElement,
        on_event: impl Fn(EngineEvent) + 'static,
    ) -> Self {
        let emit = Closure::<dyn FnMut(JsValue)>::new(move |value: JsValue| {
            match serde_wasm_bindgen::from_value::<EngineEvent>(value) {
                Ok(event) => on_event(event),
                Err(error) => crate::bridge::log(
                    "warn",
                    &format!("плеер: событие движка не разобрано: {error}"),
                ),
            }
        });
        let handle = create_engine(video, emit.as_ref().unchecked_ref());
        Self {
            handle,
            _emit: emit,
        }
    }

    /// Загружает источник с секунды `start` выбранным движком (`hls` или `native`).
    ///
    /// `level` — для мастер-плейлиста: с какого качества начать и включено
    /// ли «Авто». Для источника с одним качеством — `None`.
    pub fn load(&self, url: &str, engine: &str, start: f64, level: Option<Level>) {
        let options = serde_wasm_bindgen::to_value(&HlsOptions::default()).unwrap_or(JsValue::NULL);
        let level = level
            .and_then(|level| serde_wasm_bindgen::to_value(&level).ok())
            .unwrap_or(JsValue::NULL);
        // Промис не отклоняется никогда: ошибки загрузки приходят событием
        // `error`, поэтому ждать его незачем.
        let _ = self.handle.load(url, engine, start, options, level);
    }

    /// Сменить уровень мастер-плейлиста без перезагрузки. `false` — такого
    /// уровня нет или движок не hls.js.
    pub fn set_level(&self, quality: u32, auto: bool) -> bool {
        self.handle.set_level(quality, auto)
    }

    pub fn recover_media(&self) {
        self.handle.recover_media();
    }

    pub fn nudge(&self, position: f64) {
        self.handle.nudge(position);
    }

    /// Отпускает движок и источник, оставаясь готовым к новой загрузке.
    pub fn unload(&self) {
        self.handle.unload();
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.handle.destroy();
    }
}
