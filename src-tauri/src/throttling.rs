//! Торможение скрытого окна — снимается на время самопроверки и на время
//! картинки в картинке.
//!
//! WebKit притормаживает страницу, окно которой не видно: таймеры
//! срабатывают не чаще раза в секунду, а у страницы без звука интервал
//! растёт и дальше. Обычному пользователю это бережёт батарею, но есть два
//! случая, когда скрытое окно обязано работать в полную силу:
//!
//! - **самопроверка** (`ANIX_SMOKE=1`, ставит `scripts/smoke.sh`) гоняет
//!   приложение за терминалом, и каждое `setTimeout(60)` у неё растягивалось
//!   до секунды (замер: «палец держали 1076 мс» при 60) — отсюда «такт
//!   задержался» и разброс времени между прогонами на минуту;
//! - **PiP на macOS** (2026-11-15): окно приложения скрыто, видео — в окне
//!   PiP. На паузе звука нет, и торможение растёт; пуск из окна PiP
//!   доходит, но hls.js подгружает данные по таймерам, и видео стоит, пока
//!   окно приложения не получит фокус. Звука нет, пока видео стоит, — тупик.
//!   Плеер просит снять торможение на время PiP (`player_presentation`,
//!   `background_playback`) и вернуть, когда PiP закрыт.
//!
//! Рычаги: публичный `inactiveSchedulingPolicy` (macOS 14+) — общая
//! политика для неактивного вебвью; приватные
//! `_setHiddenPageDOMTimerThrottlingEnabled:` — таймеры скрытой страницы и
//! `_setPageVisibilityBasedProcessSuppressionEnabled:` — App Nap процесса
//! страницы. Все зовём только после `respondsToSelector:`: нет селектора —
//! ничего не делаем и не падаем, как и в `fullscreen.rs`. Прежние значения
//! запоминаются при первом снятии и возвращаются как были.
//!
//! Кадры (`requestAnimationFrame`) у перекрытого окна это не вернёт: их
//! останавливает отрисовка, а не планировщик (CLAUDE.md).

/// `WKInactiveSchedulingPolicyNone`: не усыплять и не тормозить.
#[cfg(target_os = "macos")]
const POLICY_NONE: isize = 2;

#[cfg(target_os = "macos")]
mod state {
    use std::sync::Mutex;

    /// Значения до снятия: политика и два флага. `None` — не снято.
    #[derive(Clone, Copy)]
    pub struct Saved {
        pub policy: Option<isize>,
        pub timers: Option<bool>,
        pub suppression: Option<bool>,
    }

    pub static SAVED: Mutex<Option<Saved>> = Mutex::new(None);
    /// Сняла самопроверка — тогда до конца процесса не возвращаем.
    pub static SMOKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
}

/// Выключает торможение на всю жизнь процесса — для самопроверки.
/// Возвращает, сколько рычагов сработало.
pub fn disable(window: &tauri::WebviewWindow) -> u8 {
    #[cfg(target_os = "macos")]
    state::SMOKE.store(true, std::sync::atomic::Ordering::Relaxed);
    set(window, true)
}

/// Снять торможение (`off = true`) или вернуть прежнее. Возвращает,
/// сколько рычагов сработало. Под самопроверкой вернуть нельзя.
#[cfg(target_os = "macos")]
pub fn set(window: &tauri::WebviewWindow, off: bool) -> u8 {
    use std::sync::atomic::{AtomicU8, Ordering};

    if !off && state::SMOKE.load(Ordering::Relaxed) {
        return 0;
    }
    let pulled = std::sync::Arc::new(AtomicU8::new(0));
    let result = std::sync::Arc::clone(&pulled);

    let done = window.with_webview(move |webview| {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};

        let mut saved = state::SAVED.lock().unwrap_or_else(|p| p.into_inner());
        // Уже снято или уже возвращено — второй раз не трогаем: иначе
        // «прежним» запомнилось бы наше же значение.
        if off == saved.is_some() {
            return;
        }
        // SAFETY: `inner()` отдаёт живой WKWebView, каждый селектор
        // проверяется перед вызовом, всё идёт на главном потоке — так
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
            let responds = |selector| -> bool { msg_send![preferences, respondsToSelector: selector] };

            if off {
                let mut was = state::Saved {
                    policy: None,
                    timers: None,
                    suppression: None,
                };
                if responds(sel!(setInactiveSchedulingPolicy:))
                    && responds(sel!(inactiveSchedulingPolicy))
                {
                    let policy: isize = msg_send![preferences, inactiveSchedulingPolicy];
                    was.policy = Some(policy);
                    let _: () = msg_send![preferences, setInactiveSchedulingPolicy: POLICY_NONE];
                    result.fetch_add(1, Ordering::SeqCst);
                }
                if responds(sel!(_setHiddenPageDOMTimerThrottlingEnabled:))
                    && responds(sel!(_hiddenPageDOMTimerThrottlingEnabled))
                {
                    let on: bool = msg_send![preferences, _hiddenPageDOMTimerThrottlingEnabled];
                    was.timers = Some(on);
                    let _: () = msg_send![preferences, _setHiddenPageDOMTimerThrottlingEnabled: false];
                    result.fetch_add(1, Ordering::SeqCst);
                }
                if responds(sel!(_setPageVisibilityBasedProcessSuppressionEnabled:))
                    && responds(sel!(_pageVisibilityBasedProcessSuppressionEnabled))
                {
                    let on: bool =
                        msg_send![preferences, _pageVisibilityBasedProcessSuppressionEnabled];
                    was.suppression = Some(on);
                    let _: () =
                        msg_send![preferences, _setPageVisibilityBasedProcessSuppressionEnabled: false];
                    result.fetch_add(1, Ordering::SeqCst);
                }
                *saved = Some(was);
            } else if let Some(was) = saved.take() {
                if let Some(policy) = was.policy {
                    let _: () = msg_send![preferences, setInactiveSchedulingPolicy: policy];
                    result.fetch_add(1, Ordering::SeqCst);
                }
                if let Some(on) = was.timers {
                    let _: () = msg_send![preferences, _setHiddenPageDOMTimerThrottlingEnabled: on];
                    result.fetch_add(1, Ordering::SeqCst);
                }
                if let Some(on) = was.suppression {
                    let _: () =
                        msg_send![preferences, _setPageVisibilityBasedProcessSuppressionEnabled: on];
                    result.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
    });

    if let Err(error) = done {
        log::warn!("вебвью недоступен, торможение скрытого окна не изменено: {error}");
        return 0;
    }
    pulled.load(Ordering::SeqCst)
}

/// На других платформах тормозить нечего снимать: на Android PiP делает
/// активити, а самопроверку там не гоняют за чужим окном.
#[cfg(not(target_os = "macos"))]
pub fn set(_window: &tauri::WebviewWindow, _off: bool) -> u8 {
    0
}
