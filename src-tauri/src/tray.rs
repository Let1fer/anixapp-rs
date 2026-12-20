//! Значок в трее и сворачивание в него.
//!
//! Только для десктопа: на мобильных трея нет.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

use crate::state::App;

/// Показывает главное окно и выводит его на передний план.
fn reveal(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Создаёт значок в трее.
///
/// Трей — удобство, а не условие работы, поэтому неудача здесь не должна
/// мешать запуску: возвращаем `Ok` и пишем в лог.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let Some(icon) = app.default_window_icon().cloned() else {
        log::warn!("у приложения нет значка окна — трея не будет");
        return Ok(());
    };

    let show = MenuItem::with_id(app, "show", "Показать", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выйти", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("AnixApp")
        .menu(&menu)
        // Меню по правой кнопке, показ окна — по левой: так ведут себя
        // остальные приложения в macOS, и переучиваться не нужно.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => reveal(app),
            "quit" => app.exit(0),
            other => log::warn!("неизвестный пункт меню трея: {other}"),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                reveal(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

/// Перехватывает закрытие окна, если пользователь просил сворачивать в трей.
///
/// Настройка читается в момент закрытия, а не на старте: иначе переключатель
/// в интерфейсе действовал бы только после перезапуска.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    let Some(state) = app.try_state::<App>() else {
        return;
    };
    let minimize =
        tauri::async_runtime::block_on(async { state.store().await.settings().minimize_to_tray });
    if minimize {
        api.prevent_close();
        let _ = window.hide();
    }
}
