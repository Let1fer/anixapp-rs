//! Полноэкранный API в вебвью.
//!
//! WKWebView по умолчанию отключает Fullscreen API целиком: `document.
//! fullscreenEnabled` там даже не определён (замер в самопроверке). Из-за
//! этого в родных элементах управления видео нет кнопки полного экрана, а
//! пункт «Во весь экран» в контекстном меню ничего не делает.
//!
//! Включается это единственным способом — приватным сеттером
//! `-[WKPreferences _setFullScreenEnabled:]`. Зовём его только после проверки
//! `respondsToSelector:`: если в будущей версии WebKit его не станет, мы
//! просто ничего не сделаем, а не упадём с `NSUnknownKeyException` (что
//! случилось бы при обращении через KVC по имени свойства).
//!
//! Платформенное живёт в `src-tauri/` — ядро остаётся нейтральным.

/// Включает Fullscreen API в вебвью окна. Возвращает `false`, если система
/// такого больше не умеет: это не ошибка, а повод оставить запасной путь
/// (`video.webkitEnterFullscreen`).
#[cfg(target_os = "macos")]
pub fn enable(window: &tauri::WebviewWindow) -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};

    // Ответ приходит из замыкания, которое выполняется на главном потоке.
    let enabled = std::sync::Arc::new(AtomicBool::new(false));
    let result = std::sync::Arc::clone(&enabled);

    let done = window.with_webview(move |webview| {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};

        // SAFETY: `inner()` отдаёт живой WKWebView, а селектор проверяется
        // перед вызовом. Всё это выполняется на главном потоке — так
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
            let selector = sel!(_setFullScreenEnabled:);
            let responds: bool = msg_send![preferences, respondsToSelector: selector];
            if !responds {
                return;
            }
            let _: () = msg_send![preferences, _setFullScreenEnabled: true];
            result.store(true, Ordering::SeqCst);
        }
    });

    if let Err(error) = done {
        log::warn!("вебвью недоступен, полный экран остаётся выключенным: {error}");
        return false;
    }
    enabled.load(Ordering::SeqCst)
}

/// На остальных платформах включать нечего: WebView2 и Android WebView дают
/// Fullscreen API сами.
/// На Android включать нечего, и это не «уже включено».
///
/// Fullscreen API там отдаёт не вебвью, а хост — через
/// `WebChromeClient.onShowCustomView`, которого у нас пока нет. Пока его
/// нет, `document.fullscreenEnabled` равен `false`, и честный ответ здесь —
/// тоже `false`: иначе лог сообщает «включено», а кнопки полного экрана у
/// видео всё равно нет.
#[cfg(target_os = "android")]
pub fn enable(_window: &tauri::WebviewWindow) -> bool {
    false
}

/// На Windows и Linux Fullscreen API в вебвью есть изначально.
#[cfg(not(any(target_os = "macos", target_os = "android")))]
pub fn enable(_window: &tauri::WebviewWindow) -> bool {
    true
}
