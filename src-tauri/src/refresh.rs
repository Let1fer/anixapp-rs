//! Частота кадров вебвью на экранах 120 Гц.
//!
//! WKWebView по умолчанию рисует страницу не чаще 60 раз в секунду и на
//! экране ProMotion: в WebKit включён флаг «Prefer Page Rendering Updates
//! near 60fps». Замер 2026-11-23 на встроенном экране 120 Гц:
//! `requestAnimationFrame` — 60,3 кадра/с как есть и 119,9 со снятым
//! флагом; снятие действует и на уже созданный вебвью. Владелец видел это
//! глазами: «анимации как будто 60 fps на 120 Гц экране».
//!
//! Публичного способа нет (WebKit bug 294338). Флаг снимается приватными
//! `+[WKPreferences _features]` и `-[WKPreferences _setEnabled:forFeature:]`
//! — тем же порядком, что `fullscreen.rs`: каждый селектор проверяется
//! `respondsToSelector:`, и если SPI или самого флага не станет, остаётся
//! прежнее поведение (60), а не падение.
//!
//! На экране 60 Гц ничего не меняется. Android WebView и WebView2 идут с
//! частотой экрана сами.

/// Имя флага в списке возможностей WebKit.
#[cfg(target_os = "macos")]
const FEATURE: &std::ffi::CStr = c"PreferPageRenderingUpdatesNear60FPSEnabled";

/// Снимает предел 60 кадров/с у вебвью окна. `false` — система так больше
/// не умеет, вебвью остаётся на 60.
#[cfg(target_os = "macos")]
pub fn unlock(window: &tauri::WebviewWindow) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};

    let unlocked = std::sync::Arc::new(AtomicBool::new(false));
    let result = std::sync::Arc::clone(&unlocked);

    let done = window.with_webview(move |webview| {
        use objc2::runtime::{AnyClass, AnyObject};
        use objc2::{msg_send, sel};

        // SAFETY: `inner()` отдаёт живой WKWebView; каждый приватный
        // селектор проверяется перед вызовом; всё на главном потоке — так
        // устроен `with_webview`.
        unsafe {
            let wk: *mut AnyObject = webview.inner().cast();
            if wk.is_null() {
                return;
            }
            let configuration: *mut AnyObject = msg_send![wk, configuration];
            if configuration.is_null() {
                return;
            }
            let preferences: *mut AnyObject = msg_send![configuration, preferences];
            if preferences.is_null() {
                return;
            }
            let Some(class) = AnyClass::get(c"WKPreferences") else {
                return;
            };
            let lists: bool = msg_send![class, respondsToSelector: sel!(_features)];
            let sets: bool =
                msg_send![preferences, respondsToSelector: sel!(_setEnabled:forFeature:)];
            if !lists || !sets {
                return;
            }
            let features: *mut AnyObject = msg_send![class, _features];
            if features.is_null() {
                return;
            }
            let count: usize = msg_send![features, count];
            for index in 0..count {
                let feature: *mut AnyObject = msg_send![features, objectAtIndex: index];
                if feature.is_null() {
                    continue;
                }
                let named: bool = msg_send![feature, respondsToSelector: sel!(key)];
                if !named {
                    continue;
                }
                let key: *mut AnyObject = msg_send![feature, key];
                if key.is_null() {
                    continue;
                }
                let text: *const std::ffi::c_char = msg_send![key, UTF8String];
                if text.is_null() || std::ffi::CStr::from_ptr(text) != FEATURE {
                    continue;
                }
                let _: () = msg_send![preferences, _setEnabled: false, forFeature: feature];
                result.store(true, Ordering::SeqCst);
                break;
            }
        }
    });

    if let Err(error) = done {
        log::warn!("вебвью недоступен, частота кадров остаётся 60: {error}");
        return false;
    }
    unlocked.load(Ordering::SeqCst)
}

/// На остальных платформах вебвью идёт с частотой экрана сам.
#[cfg(not(target_os = "macos"))]
pub fn unlock(_window: &tauri::WebviewWindow) -> bool {
    true
}
