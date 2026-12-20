//! Экран «Настройки» на Leptos — спайк для решения по ADR-002.
//!
//! Повторяет наш нынешний `SettingsView.svelte`: читает настройки через мост,
//! меняет тему, качество и сворачивание в трей. Взято именно это, потому что
//! здесь нет ни плеера, ни бесконечной прокрутки, зато есть настоящий обмен
//! с ядром — то, ради чего спайк и делается.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// `window.__TAURI__.core.invoke` — доступен благодаря `withGlobalTauri`.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

#[derive(Debug, Clone, Deserialize)]
struct Settings {
    preferred_quality: u32,
    minimize_to_tray: bool,
    theme: String,
    ui_zoom: u32,
}

#[derive(Serialize)]
struct ThemeArgs<'a> {
    theme: &'a str,
}

#[derive(Serialize)]
struct QualityArgs {
    quality: u32,
}

#[derive(Serialize)]
struct TrayArgs {
    enabled: bool,
}

#[derive(Serialize)]
struct LogArgs<'a> {
    level: &'a str,
    message: &'a str,
}

fn to_args<T: Serialize>(value: &T) -> JsValue {
    serde_wasm_bindgen::to_value(value).unwrap_or(JsValue::NULL)
}

async fn log(level: &str, message: &str) {
    let _ = invoke("ui_log", to_args(&LogArgs { level, message })).await;
}

const THEMES: [(&str, &str); 4] = [
    ("auto", "Системная"),
    ("dark", "Ночная"),
    ("light", "Дневная"),
    ("amoled", "AMOLED"),
];
const QUALITIES: [u32; 4] = [480, 720, 1080, 2160];

#[component]
fn App() -> impl IntoView {
    let settings = RwSignal::new(None::<Settings>);
    let failure = RwSignal::new(String::new());

    // Первое чтение: то же, что делает наш экран при монтировании.
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            match invoke("settings", JsValue::NULL).await {
                Ok(value) => match serde_wasm_bindgen::from_value::<Settings>(value) {
                    Ok(loaded) => {
                        let started = js_sys::Reflect::get(
                            &web_sys::window().unwrap(),
                            &JsValue::from_str("__spikeStart"),
                        )
                        .ok()
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                        let now = web_sys::window().unwrap().performance().unwrap().now();
                        log(
                            "info",
                            &format!("[спайк] настройки прочитаны через мост за {} мс от старта", (now - started) as i64),
                        )
                        .await;
                        settings.set(Some(loaded));
                    }
                    Err(error) => failure.set(format!("разбор ответа: {error}")),
                },
                Err(error) => failure.set(format!("мост не ответил: {error:?}")),
            }
        });
    });

    let set_theme = move |id: &'static str| {
        settings.update(|current| {
            if let Some(settings) = current {
                settings.theme = id.to_owned();
            }
        });
        leptos::task::spawn_local(async move {
            let _ = invoke("set_theme", to_args(&ThemeArgs { theme: id })).await;
        });
    };

    let set_quality = move |quality: u32| {
        settings.update(|current| {
            if let Some(settings) = current {
                settings.preferred_quality = quality;
            }
        });
        leptos::task::spawn_local(async move {
            let _ = invoke("set_preferred_quality", to_args(&QualityArgs { quality })).await;
        });
    };

    let toggle_tray = move |enabled: bool| {
        settings.update(|current| {
            if let Some(settings) = current {
                settings.minimize_to_tray = enabled;
            }
        });
        leptos::task::spawn_local(async move {
            let _ = invoke("set_minimize_to_tray", to_args(&TrayArgs { enabled })).await;
        });
    };

    view! {
        // Те же зацепки, что у Svelte-версии: самопроверка ищет их в DOM.
        <section class="screen" data-active="true" tabindex="-1">
            <div class="inner">
                <h1>"Настройки"</h1>
                {move || {
                    let message = failure.get();
                    (!message.is_empty()).then(|| view! { <p class="error">{message}</p> })
                }}
                {move || settings.get().map(|current| {
                    let theme = current.theme.clone();
                    let quality = current.preferred_quality;
                    let tray = current.minimize_to_tray;
                    view! {
                        <div class="group" data-anchor="theme">
                            <h2>"Оформление"</h2>
                            <div class="row" role="tablist" aria-label="Тема">
                                {THEMES.into_iter().map(|(id, label)| {
                                    let selected = theme == id;
                                    view! {
                                        <button
                                            type="button"
                                            role="tab"
                                            class="btn"
                                            class:btn--selected=selected
                                            aria-current=move || selected.then_some("true")
                                            on:click=move |_| set_theme(id)
                                        >{label}</button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div class="group" data-anchor="quality">
                            <h2>"Качество"</h2>
                            <div class="row">
                                {QUALITIES.into_iter().map(|value| {
                                    let selected = quality == value;
                                    view! {
                                        <button
                                            type="button"
                                            class="btn"
                                            class:btn--selected=selected
                                            aria-current=move || selected.then_some("true")
                                            on:click=move |_| set_quality(value)
                                        >{format!("{value}p")}</button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div class="group" data-anchor="tray">
                            <h2>"Окно"</h2>
                            <label class="check">
                                <input
                                    type="checkbox"
                                    prop:checked=tray
                                    on:change=move |event| toggle_tray(event_target_checked(&event))
                                />
                                <span>"Сворачивать в трей вместо закрытия"</span>
                            </label>
                            <p class="muted">{format!("Масштаб интерфейса: {}%", current.ui_zoom)}</p>
                        </div>
                    }
                })}
            </div>
        </section>
    }
}

fn main() {
    console_error_panic_hook_noop();
    leptos::mount::mount_to_body(App);
}

/// Заглушка вместо крейта с хуком паники: спайку хватает и сообщения в консоль.
fn console_error_panic_hook_noop() {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&JsValue::from_str(&info.to_string()));
    }));
}
