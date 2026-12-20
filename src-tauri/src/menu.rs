//! Меню приложения.
//!
//! На macOS это не украшение: без пункта «Правка» в полях ввода не работают
//! копирование, вставка и выделение — система вешает их на пункты меню, а не
//! на само поле. Плюс это единственное место, где пользователь узнаёт про
//! горячие клавиши.
//!
//! Пункты, которые делает фронт (переходы, «назад», поиск), шлют событие в
//! окно; фронт слушает его и выполняет то же, что по клавише.

use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Событие, которым меню просит фронт что-то сделать.
pub const MENU_EVENT: &str = "menu://command";

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let about = Submenu::with_items(
        app,
        "AnixApp",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("О программе"), Some(AboutMetadata::default()))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "settings", "Настройки…", true, Some("CmdOrCtrl+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some("Скрыть AnixApp"))?,
            &PredefinedMenuItem::hide_others(app, Some("Скрыть остальные"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some("Выйти"))?,
        ],
    )?;

    // Стандартный набор: без него правка в полях ввода на macOS не работает.
    let edit = Submenu::with_items(
        app,
        "Правка",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Отменить"))?,
            &PredefinedMenuItem::redo(app, Some("Повторить"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("Вырезать"))?,
            &PredefinedMenuItem::copy(app, Some("Копировать"))?,
            &PredefinedMenuItem::paste(app, Some("Вставить"))?,
            &PredefinedMenuItem::select_all(app, Some("Выбрать всё"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "search", "Найти…", true, Some("CmdOrCtrl+K"))?,
        ],
    )?;

    let view = Submenu::with_items(
        app,
        "Вид",
        true,
        &[
            &MenuItem::with_id(app, "refresh", "Обновить", true, Some("CmdOrCtrl+R"))?,
            &MenuItem::with_id(
                app,
                "random",
                "Случайный релиз",
                true,
                Some("CmdOrCtrl+Shift+R"),
            )?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, Some("Полный экран"))?,
        ],
    )?;

    let go = Submenu::with_items(
        app,
        "Переход",
        true,
        &[
            &MenuItem::with_id(app, "back", "Назад", true, Some("CmdOrCtrl+["))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "tab:catalog", "Каталог", true, Some("CmdOrCtrl+2"))?,
            &MenuItem::with_id(app, "tab:search", "Поиск", true, Some("CmdOrCtrl+4"))?,
            &MenuItem::with_id(app, "tab:lists", "Списки", true, Some("CmdOrCtrl+6"))?,
            &MenuItem::with_id(app, "tab:downloads", "Загрузки", true, Some("CmdOrCtrl+7"))?,
            &MenuItem::with_id(app, "tab:profile", "Профиль", true, Some("CmdOrCtrl+8"))?,
        ],
    )?;

    let window = Submenu::with_items(
        app,
        "Окно",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("Свернуть"))?,
            &PredefinedMenuItem::close_window(app, Some("Закрыть окно"))?,
        ],
    )?;

    Menu::with_items(app, &[&about, &edit, &view, &go, &window])
}

/// Передаёт нажатие фронту: он уже умеет то же самое по клавишам.
pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit(MENU_EVENT, id.to_string());
    }
}
