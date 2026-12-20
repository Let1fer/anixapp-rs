//! Фронт AnixApp-RS.
//!
//! Оболочка и стек экранов — `shell` и `nav`; у каждого раздела свой модуль.
//! Мост к ядру — `bridge`, единственное место, знающее про `invoke` (ADR-002).

/// Запас предзагрузки: пора подгружать следующую страницу, когда до конца
/// осталось меньше этого числа высот области просмотра.
pub const PREFETCH_SCREENS: f64 = 2.0;

/// Задержка перед поисковым запросом: печатают быстрее, чем отвечает сеть.
pub const SEARCH_DELAY_MS: i32 = 500;

mod account;
mod action_sheet;
mod bridge;
mod catalog;
mod collections;
mod comments;
mod components;
#[cfg(test)]
mod css_tokens;
mod downloads;
mod filters;
mod icon;
// Сгенерирован `scripts/gen-icons.mjs`: форматирование — его, а не rustfmt.
#[rustfmt::skip]
mod icon_paths;
mod lists;
mod nav;
mod overview;
mod overview_blocks;
mod player;
mod popular;
mod profile;
mod profile_blocks;
mod qr_sign_in;
mod register;
mod release;
mod release_blocks;
mod screen;
mod search;
mod settings;
mod shell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

fn main() {
    // Паника внутри WASM иначе видна только как «unreachable executed».
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&JsValue::from_str(&info.to_string()));
        bridge::log("error", &format!("паника фронта: {info}"));
    }));

    leptos::mount::mount_to_body(|| {
        let view = view! { <shell::App /> };
        install_keyboard();
        install_system_back();
        // Клавиши-модификаторы нужны выделению в списках, а событие мыши
        // до карточки доходит без них.
        lists::watch_modifiers();
        // Где плеер живёт только в полном экране — узнать до первой серии.
        player::warm_up();
        // Клавиатура или указатель — от этого зависит, переносить ли фокус
        // вслед за сменой страницы (`nav::follow_focus`).
        nav::install_input_modality();
        view
    });
}

/// Клавиши слушаем на окне: они работают на любом экране.
fn install_keyboard() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let nav = expect_context::<nav::Nav>();
    // Контексты берём здесь, а не в обработчике: обработчик срабатывает вне
    // владельца, и `use_context` там уже пуст.
    let commands = expect_context::<shell::Commands>();
    let handler =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            shell::handle_key(nav, commands, &event);
        });
    let _ = window.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
    handler.forget();
}

/// Системная «назад» на Android.
///
/// Наш стек живёт в состоянии фронта, истории вебвью нет, и без ответа
/// хозяин закрывает приложение: «назад» с экрана релиза стала бы выходом.
/// Спрашивает он событием `anix:back`, а ответ — обычный `preventDefault`:
/// отменили — значит ушли назад сами, не отменили — выходит. Так договор
/// остаётся в разметке, и фронт по-прежнему знает про мост только из
/// `bridge.rs` (ADR-002).
fn install_system_back() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let nav = expect_context::<nav::Nav>();
    let handler = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        // Сначала оверлеи: открытая шторка или меню — это тоже «уровень»,
        // и «назад» закрывает их, а не экран под ними. Иначе одно нажатие
        // срабатывало дважды: вебвью сам закрывал `<dialog>`, а мы заодно
        // снимали экран — и с релиза улетали на вкладку.
        if close_overlay() {
            event.prevent_default();
            return;
        }
        if nav.can_go_back() {
            event.prevent_default();
            nav.go_back();
        }
    });
    let _ =
        document.add_event_listener_with_callback("anix:back", handler.as_ref().unchecked_ref());
    handler.forget();
}

/// Закрывает верхний оверлей — открытый `<dialog>` или показанный popover.
/// Возвращает `true`, если было что закрывать.
fn close_overlay() -> bool {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    if let Ok(Some(dialog)) = document.query_selector("dialog[open]")
        && let Ok(dialog) = dialog.dyn_into::<web_sys::HtmlDialogElement>()
    {
        // Внутри шторки свой уровень — страница формы фильтра.
        if !nav::press_back_step(Some(&dialog)) {
            dialog.close();
        }
        return true;
    }
    // `hidePopover` зовём через отражение: фича web-sys ради одного вызова
    // не стоит зависимости, а метод есть везде, где есть popover.
    if let Ok(Some(popover)) = document.query_selector("[popover]:popover-open")
        && let Ok(hide) = js_sys::Reflect::get(&popover, &JsValue::from_str("hidePopover"))
        && let Ok(hide) = hide.dyn_into::<js_sys::Function>()
    {
        let _ = hide.call0(&popover);
        return true;
    }
    false
}
