//! Тихий прогон самопроверки: окно не мешает человеку за машиной.
//!
//! Настоящий безоконный браузер нам не годится — самопроверка нужна ради
//! нашего WKWebView и нашего `app.css` (ADR-012). Поэтому окно остаётся
//! настоящим, но прозрачным: щелчки проходят сквозь него, фокус оно не
//! берёт, значка в Dock нет.
//!
//! Включает `ANIX_QUIET=1` (ставит `scripts/smoke.sh`, кроме `--show`),
//! и только в отладочной сборке: релиз такого не умеет вовсе.

/// Просили ли тихий прогон.
pub fn requested() -> bool {
    cfg!(debug_assertions) && std::env::var("ANIX_QUIET").is_ok_and(|value| value == "1")
}

/// Делает окно невидимым и показывает его. Окно в конфиге прогона
/// создаётся скрытым (`visible: false`), прозрачность ставится до показа —
/// на экране оно не появляется ни на кадр.
///
/// Увести окно за край экрана не выходит: macOS при показе возвращает его
/// на экран (замер: просили −30000, вышло 176, 142). Поэтому окно остаётся
/// на месте, но полностью прозрачно и пропускает щелчки насквозь.
pub fn hide<R: tauri::Runtime>(app: &mut tauri::App<R>, window: &tauri::WebviewWindow<R>) {
    // Accessory: ни значка в Dock, ни меню, ни перехвата фокуса у того,
    // кто сейчас работает.
    #[cfg(target_os = "macos")]
    {
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        transparent(window);
        mute(window);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    let _ = window.show();
    log::warn!("ANIX_QUIET: окно прозрачно и пропускает щелчки, без фокуса, Dock и звука");
}

#[cfg(target_os = "macos")]
fn transparent<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;

    let Ok(handle) = window.ns_window() else {
        log::warn!("ANIX_QUIET: NSWindow недоступно, окно останется видимым");
        return;
    };
    let ns_window: *mut AnyObject = handle.cast();
    if ns_window.is_null() {
        return;
    }
    // SAFETY: `ns_window()` отдаёт живое NSWindow, setup идёт на главном
    // потоке; оба селектора — публичный API NSWindow.
    unsafe {
        let _: () = msg_send![ns_window, setAlphaValue: 0.0_f64];
        let _: () = msg_send![ns_window, setIgnoresMouseEvents: true];
    }
}

/// Глушит звук всей страницы. Приглушение вебвью, а не `video.muted`:
/// громкость и «без звука» у плеера остаются настоящими, и их проверки
/// видят то же, что увидел бы человек. Селектор приватный
/// (`-[WKWebView _setPageMuted:]`, `WKMediaMutedState`: 1 — звук), поэтому
/// сначала `respondsToSelector:` — пропадёт он, прогон просто зазвучит.
#[cfg(target_os = "macos")]
fn mute<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    let done = window.with_webview(|webview| {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};

        // SAFETY: `inner()` отдаёт живой WKWebView, селектор проверяется
        // перед вызовом, всё на главном потоке (`with_webview`).
        unsafe {
            let wk: *mut AnyObject = webview.inner().cast();
            if wk.is_null() {
                return;
            }
            let responds: bool = msg_send![wk, respondsToSelector: sel!(_setPageMuted:)];
            if responds {
                let _: () = msg_send![wk, _setPageMuted: 1_usize];
            } else {
                log::warn!("ANIX_QUIET: _setPageMuted: нет, звук останется");
            }
        }
    });
    if let Err(error) = done {
        log::warn!("ANIX_QUIET: вебвью недоступен, звук останется: {error}");
    }
}
