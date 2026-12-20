//! Что плеер просит у хозяина вебвью (`docs/PLAYER.md` §5, правка ADR-015).
//!
//! Фронт → хозяин идёт только командой моста `player_presentation`.
//! Сейчас в ней одно поле — не гасить экран, пока идёт воспроизведение;
//! полный экран Android, иммерсивный режим и PiP добавятся на своих этапах.
//!
//! macOS: держит ли WebKit сон сам, не выясняем (замер M7 не снят), а
//! держим явно — активностью `NSProcessInfo` с запретом сна дисплея.

use serde::Deserialize;

/// Заказ фронта. Все поля необязательны: не названное не меняется.
#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PresentationOrder {
    /// Не гасить экран: идёт воспроизведение.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_awake: Option<bool>,
    /// Иммерсивный режим театра: системные полосы спрятаны, ориентация
    /// альбомная. Только Android — на десктопе театр разворачивает окно.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub immersive: Option<bool>,
    /// Войти в картинку в картинке силами хозяина (этап 4b). Только
    /// Android: на десктопе PiP — `requestPictureInPicture` самого вебвью.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pip: Option<bool>,
    /// Соотношение сторон окна PiP — размер кадра.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pip_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pip_height: Option<u32>,
    /// Что играет — для медиасессии хозяина (Android, этап 4d).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaOrder>,
    /// Отпустить медиасессию хозяина.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_release: Option<bool>,
    /// Закрепить ориентацию — блокировка 🔒 плеера (Android, №31).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation_lock: Option<bool>,
    /// Видео играет вне окна приложения — в PiP вебвью (macOS): скрытое
    /// окно не тормозить, пока так (`throttling.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_playback: Option<bool>,
}

/// Состояние плеера для медиасессии хозяина.
#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaOrder {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub rate: f64,
}

/// Ответ хозяина.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationAnswer {
    /// Держится ли запрет сна.
    pub keep_awake: bool,
    /// Вошли ли в PiP по этому заказу.
    pub pip: bool,
}

/// Держит ли медиасессию хозяин, а не вебвью: в Android WebView Media
/// Session нет (замер S0).
pub fn host_session() -> bool {
    cfg!(target_os = "android")
}

/// Умеет ли хозяин PiP сам — тогда своя кнопка зовёт его, а не
/// `requestPictureInPicture` (в Android WebView его нет, замер S0).
pub fn host_pip() -> bool {
    cfg!(target_os = "android")
}

/// Только полный экран и PiP, без плеера внутри страницы: на телефоне
/// встроенный плеер шириной в колонку неюзабелен (решение пользователя,
/// 2026-11-08). Касание серии сразу открывает полный экран, выход из
/// него ставит паузу.
pub fn fullscreen_only() -> bool {
    cfg!(target_os = "android")
}

/// Плагин хозяина: на Android он и исполняет заказы (`PlayerPlugin.kt`).
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("anix-player")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = _api.register_android_plugin("com.anixapp.rs", "PlayerPlugin")?;
                _app.manage(android::Host(handle));
            }
            Ok(())
        })
        .build()
}

/// Применяет заказ.
#[cfg(not(target_os = "android"))]
pub fn apply(handle: &tauri::AppHandle, order: PresentationOrder) -> PresentationAnswer {
    if let Some(on) = order.background_playback {
        use tauri::Manager;
        if let Some(window) = handle.get_webview_window("main") {
            let pulled = crate::throttling::set(&window, on);
            log::info!(
                "PiP: торможение скрытого окна {}, рычагов {pulled}",
                if on {
                    "снято"
                } else {
                    "возвращено"
                }
            );
        }
    }
    PresentationAnswer {
        keep_awake: match order.keep_awake {
            Some(on) => awake::set(handle, on),
            None => awake::held(),
        },
        pip: false,
    }
}

#[cfg(target_os = "android")]
pub fn apply(handle: &tauri::AppHandle, order: PresentationOrder) -> PresentationAnswer {
    android::apply(handle, order)
}

#[cfg(target_os = "android")]
mod android {
    use tauri::Manager;

    pub struct Host(pub tauri::plugin::PluginHandle<tauri::Wry>);

    /// Заказ уходит в `PlayerPlugin.presentation`: `FLAG_KEEP_SCREEN_ON`,
    /// иммерсивный режим и PiP.
    pub fn apply(
        handle: &tauri::AppHandle,
        order: super::PresentationOrder,
    ) -> super::PresentationAnswer {
        let Some(host) = handle.try_state::<Host>() else {
            log::warn!("плагин плеера не загружен — заказ {order:?} не исполнен");
            return super::PresentationAnswer::default();
        };
        match host
            .0
            .run_mobile_plugin::<serde_json::Value>("presentation", order)
        {
            Ok(answer) => {
                let flag = |name: &str| {
                    answer
                        .get(name)
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false)
                };
                super::PresentationAnswer {
                    keep_awake: flag("keepAwake"),
                    pip: flag("pip"),
                }
            }
            Err(error) => {
                log::warn!("плагин плеера отказал: {error}");
                super::PresentationAnswer::default()
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod awake {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    /// `NSActivityIdleDisplaySleepDisabled | NSActivityUserInitiated`.
    const OPTIONS: u64 = (1 << 40) | 0x00FF_FFFF;

    /// Указатель на объект активности. `Send` вручную: трогаем его только
    /// на главном потоке, а здесь он лишь лежит.
    struct Token(*mut AnyObject);
    // SAFETY: объект создаётся, удерживается и освобождается только в
    // замыканиях `run_on_main_thread`; в статике он просто хранится.
    unsafe impl Send for Token {}

    static ACTIVITY: Mutex<Option<Token>> = Mutex::new(None);
    static HELD: AtomicBool = AtomicBool::new(false);

    pub fn held() -> bool {
        HELD.load(Ordering::Relaxed)
    }

    pub fn set(handle: &tauri::AppHandle, on: bool) -> bool {
        if held() == on {
            return on;
        }
        HELD.store(on, Ordering::Relaxed);
        let done = handle.run_on_main_thread(move || {
            let mut slot = ACTIVITY.lock().unwrap_or_else(|p| p.into_inner());
            // SAFETY: обычные сообщения Foundation на главном потоке;
            // результат `beginActivity…` удерживается `retain` и отпускается
            // `release` после `endActivity:`.
            unsafe {
                let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
                if info.is_null() {
                    return;
                }
                if on && slot.is_none() {
                    let reason: *mut AnyObject = msg_send![
                        class!(NSString),
                        stringWithUTF8String: c"Воспроизведение видео".as_ptr()
                    ];
                    let activity: *mut AnyObject =
                        msg_send![info, beginActivityWithOptions: OPTIONS, reason: reason];
                    if !activity.is_null() {
                        let _: *mut AnyObject = msg_send![activity, retain];
                        *slot = Some(Token(activity));
                    }
                } else if !on && let Some(Token(activity)) = slot.take() {
                    let _: () = msg_send![info, endActivity: activity];
                    let _: () = msg_send![activity, release];
                }
            }
        });
        if let Err(error) = done {
            log::warn!("запрет сна не изменён: {error}");
        }
        log::info!("запрет сна экрана: {}", if on { "держим" } else { "снят" });
        on
    }
}

/// На остальных платформах запрет сна приезжает на своих этапах:
/// Android — `FLAG_KEEP_SCREEN_ON` (этап 3), Windows —
/// `SetThreadExecutionState` (этап W).
#[cfg(not(any(target_os = "macos", target_os = "android")))]
mod awake {
    pub fn held() -> bool {
        false
    }

    pub fn set(_handle: &tauri::AppHandle, _on: bool) -> bool {
        false
    }
}
