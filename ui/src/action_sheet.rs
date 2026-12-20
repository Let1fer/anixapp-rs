//! Шторка действий над карточкой релиза.
//!
//! Правило перевода из `docs/UX.md`: наведение → правый клик на десктопе и
//! долгое нажатие под пальцем, и то и другое открывает **одну и ту же**
//! шторку. Наверху — мини-шапка, отвечающая на вопрос «над чем я действую»:
//! так устроен `bottom_sheet_release_info` оригинала — ручка, название в две
//! строки, ряд «12 эп. · 4.5 ★», разделитель, строки действий со значком
//! 24 dp и большая «Закрыть» внизу. Постер в мини-шапку добавлен нами: в
//! сетке из двухсот обложек кадр узнаётся быстрее названия.
//!
//! **Почему её рисует карточка, а не каркас.** Шторка одна на приложение, но
//! места под неё в `shell.rs` нет: каркас о карточках не знает, а контексты
//! (`Toasts`, `Mutations`, `Nav`) живут внутри дерева `App`, и отдельный
//! корень их не увидит. Поэтому `<Show>` внутри `ReleaseCard`: узел
//! появляется только у той карточки, которую позвали, — постоянный `<dialog>`
//! у каждой из сотен карточек стоил бы сотен узлов. Кто сейчас держит
//! шторку, говорит общий сигнал: открытая всегда ровно одна.
//!
//! Пункта «Продолжить N серию» здесь нет намеренно. Локальный прогресс
//! знает ядро (`continue_watching`, `resume_position`), но во фронт он не
//! проброшен, а `resume_position` к тому же требует источник, которого у
//! карточки нет. Запрашивать его на каждое открытие шторки — цена больше
//! пользы; появится команда — появится и пункт.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, ProxyBase, Release};
use crate::components::FadeImage;
use crate::components::{LISTS, Toasts, episodes_line, short_grade};
use crate::icon::{Icon, IconSize};
use crate::nav::Nav;
use crate::shell::Mutations;

/// Нулевое значение переключателя списков. Такой же пункт, как остальные
/// пять, а не удаление — как на экране релиза и в оригинале.
const NOT_WATCHING: (&str, &str) = ("none", "Не смотрю");

/// Сколько держать палец, чтобы нажатие стало долгим.
///
/// 450 мс: у Android по умолчанию 500, но там время уходит ещё и на
/// распознавание жеста, а у нас таймер стартует сразу. Ниже 300 обычное
/// нажатие начинает казаться заеданием.
pub const LONG_PRESS_MS: i32 = 450;

/// Сдвиг, после которого нажатие считается прокруткой и таймер снимается.
pub const SLOP_PX: f64 = 8.0;

/// Чья сейчас шторка и где её позвали.
///
/// Номер экземпляра, а не идентификатор релиза: один и тот же релиз живёт
/// карточкой сразу в нескольких стеках (ADR-011), и по релизу шторка
/// открылась бы у всех его карточек разом.
#[derive(Clone, Copy, PartialEq)]
pub struct Spot {
    pub token: u32,
    pub x: f64,
    pub y: f64,
    /// Открыть сразу на выборе списка — кнопка «В список» на карточке.
    pub pick_list: bool,
}

type Held = ArcRwSignal<Option<Spot>>;

thread_local! {
    /// `ArcRwSignal`, а не `RwSignal`: он не привязан к владельцу и потому
    /// переживает размонтирование карточки, из которой его позвали.
    static HELD: Held = ArcRwSignal::new(None);
    static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Номер экземпляра карточки. По нему шторка узнаёт свою.
pub fn next_token() -> u32 {
    NEXT.with(|next| {
        let value = next.get() + 1;
        next.set(value);
        value
    })
}

/// Сигнал «чья сейчас шторка».
pub fn held() -> Held {
    HELD.with(Clone::clone)
}

/// Открывает шторку карточки `token` у точки вызова.
pub fn open_at(token: u32, x: f64, y: f64) {
    held().set(Some(Spot {
        token,
        x,
        y,
        pick_list: false,
    }));
}

/// Открывает шторку карточки `token` сразу на выборе списка.
pub fn open_list_at(token: u32, x: f64, y: f64) {
    held().set(Some(Spot {
        token,
        x,
        y,
        pick_list: true,
    }));
}

/// Закрывает шторку, если она открыта.
pub fn close() {
    let signal = held();
    if signal.with_untracked(|value| value.is_some()) {
        signal.set(None);
    }
}

/// Действия над одним показанным релизом: его списки, избранное и шторка.
///
/// Один на карточку, строку франшизы, строку «Обсуждают» и строку оценок —
/// везде, где релиз показан постером. Раньше жест жил только в карточке, и
/// правый клик по строке франшизы ничего не делал, хотя выглядит она тем же
/// релизом (`docs/UX.md`: одно и то же действие — одним и тем же жестом).
///
/// Список и избранное — сигналами, общими со шторкой: она меняет их
/// оптимистично, а держатель тем же сигналом рисует пилюлю и звезду. Шину
/// слушаем сами: экраны не размонтируются (ADR-011), и без этого каталог
/// показывал бы то, что было до похода на экран релиза.
#[derive(Clone, Copy)]
pub struct Gesture {
    token: u32,
    pub list: RwSignal<Option<String>>,
    pub favorite: RwSignal<bool>,
    release: StoredValue<Release>,
}

impl Gesture {
    /// `follow_list` — слушать ли перенос между списками. Подписка стоит
    /// времени на каждое изменение (CLAUDE.md, «отклик „в список“»), и там,
    /// где список не показан, её можно не платить.
    pub fn new(release: &Release, follow_list: bool) -> Self {
        let release_id = release.id;
        let list = RwSignal::new(release.profile_list_status.clone());
        let favorite = RwSignal::new(release.is_favorite);
        let mutations = expect_context::<Mutations>();
        if follow_list {
            Effect::new(move |_| {
                let Some((id, next, _)) = mutations.list.get() else {
                    return;
                };
                if id == release_id {
                    list.set(next);
                }
            });
        }
        Effect::new(move |_| {
            let Some((id, on, _)) = mutations.favorite.get() else {
                return;
            };
            if id == release_id {
                favorite.set(on);
            }
        });
        Self {
            token: next_token(),
            list,
            favorite,
            release: StoredValue::new(release.clone()),
        }
    }

    /// Открывает шторку у точки — «Ещё» на карточке.
    pub fn open_menu_at(self, x: f64, y: f64) {
        open_at(self.token, x, y);
    }

    /// Открывает шторку сразу на выборе списка — «В список» на карточке.
    pub fn open_lists_at(self, x: f64, y: f64) {
        open_list_at(self.token, x, y);
    }

    /// Открыта ли сейчас шторка этого держателя.
    pub fn open(self) -> Signal<bool> {
        let held = held();
        let token = self.token;
        Signal::derive(move || held.get().is_some_and(|spot| spot.token == token))
    }

    /// Сама шторка. Ставится **соседом** держателя, а не внутрь: внутри
    /// `<button>` её же клики возвращались бы наверх и открывали релиз
    /// из-под шторки. Закрытая `<dialog>` — `display: none`, поэтому ни
    /// ячейкой сетки, ни строкой списка не становится.
    pub fn sheet(self) -> impl IntoView {
        let open = self.open();
        view! {
            <Show when=move || open.get()>
                <ActionSheet
                    release=self.release.get_value()
                    token=self.token
                    list=self.list
                    favorite=self.favorite
                />
            </Show>
        }
    }
}

/// Директива жеста: `<button use:release_actions=gesture>`.
///
/// Правый клик под мышью, долгое нажатие под пальцем, клавиша меню и
/// Shift+F10 с клавиатуры — всё открывает одну шторку. Пока она открыта,
/// у держателя `data-pressed` (обводка: видно, над чем действуешь), а после
/// закрытия фокус возвращается на него: шторка модальная, и клавиатура
/// обязана оказаться там же, откуда её позвали.
///
/// Слушатели — на самом элементе, а не через `on:` в разметке: так жест
/// описан один раз, а не шестью обработчиками у каждого держателя.
/// Замыкания живут в локальном хранилище владельца строки и уходят вместе
/// с ней — вместе с элементом, на котором висят.
pub fn release_actions(element: web_sys::Element, gesture: Gesture) {
    use wasm_bindgen::closure::Closure;

    let token = gesture.token;
    let target = StoredValue::new_local(element.clone());
    // Замыкание таймера держим рядом с его номером: `once_into_js` отдаёт
    // лишь ручку, и таймер выстрелил бы по освобождённой памяти (CLAUDE.md).
    let timer = StoredValue::new_local(None::<(i32, Closure<dyn FnMut()>)>);
    let origin = StoredValue::new((0.0_f64, 0.0_f64));
    // Долгое нажатие кончается обычным `click`, и без этого поверх шторки
    // тут же открывался бы сам релиз.
    let swallow = StoredValue::new(false);

    let cancel = move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        // Прежний таймер снимаем до того, как уронить его замыкание.
        timer.update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
    };

    // Точка вызова с клавиатуры — середина держателя: у события клавиши
    // координат нет, а у `contextmenu` с клавиатуры они бывают нулевыми.
    let middle = move || {
        let rect = target.with_value(|node| node.get_bounding_client_rect());
        (
            rect.left() + rect.width() / 2.0,
            rect.top() + rect.height() / 2.0,
        )
    };

    let open = gesture.open();
    Effect::new(move |was: Option<bool>| {
        let now = open.get();
        target.with_value(|node| {
            if now {
                let _ = node.set_attribute("data-pressed", "true");
            } else {
                let _ = node.remove_attribute("data-pressed");
            }
            if was == Some(true)
                && !now
                && let Some(node) = node.dyn_ref::<web_sys::HtmlElement>()
            {
                let options = web_sys::FocusOptions::new();
                options.set_prevent_scroll(true);
                let _ = node.focus_with_options(&options);
            }
        });
        now
    });

    let context =
        Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
            event.prevent_default();
            cancel();
            let (x, y) = (event.client_x() as f64, event.client_y() as f64);
            let rect = target.with_value(|node| node.get_bounding_client_rect());
            let inside =
                x >= rect.left() && x <= rect.right() && y >= rect.top() && y <= rect.bottom();
            let (x, y) = if inside { (x, y) } else { middle() };
            open_at(token, x, y);
        });

    let key =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            let menu = event.key() == "ContextMenu" || (event.shift_key() && event.key() == "F10");
            if menu {
                event.prevent_default();
                let (x, y) = middle();
                open_at(token, x, y);
            }
        });

    let down =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |event: web_sys::PointerEvent| {
            // Мышь долгим нажатием не пользуется: у неё есть правая кнопка, а
            // задержка на обычном клике только мешает.
            // Новое нажатие — новый жест: признак «проглотить щелчок» от
            // прежнего долгого нажатия снимаем здесь. Сам он снимается
            // только пришедшим `click`, а после долгого нажатия вебвью его
            // может и не прислать (шторка уже открылась под пальцем) —
            // тогда следующее обычное касание карточки пропадало.
            swallow.set_value(false);
            if event.pointer_type() == "mouse" {
                return;
            }
            cancel();
            let (x, y) = (event.client_x() as f64, event.client_y() as f64);
            origin.set_value((x, y));
            let Some(window) = web_sys::window() else {
                return;
            };
            let fire = Closure::<dyn FnMut()>::new(move || {
                swallow.set_value(true);
                open_at(token, x, y);
            });
            if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                fire.as_ref().unchecked_ref(),
                LONG_PRESS_MS,
            ) {
                timer.set_value(Some((handle, fire)));
            }
        });

    // Уехал палец — это прокрутка, а не нажатие.
    let moved =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |event: web_sys::PointerEvent| {
            let (x, y) = origin.get_value();
            let distance =
                (event.client_x() as f64 - x).abs() + (event.client_y() as f64 - y).abs();
            if distance > SLOP_PX {
                cancel();
            }
        });

    let stop = Closure::<dyn FnMut()>::new(cancel);

    // Клик после долгого нажатия глотаем на перехвате: `on:click` в
    // разметке Leptos слушает у корня документа, и до него событие не дойдёт.
    let click =
        Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
            if swallow.get_value() {
                swallow.set_value(false);
                event.stop_immediate_propagation();
                event.prevent_default();
            }
        });

    let listen = |name: &str, callback: &js_sys::Function, capture: bool| {
        let _ = element.add_event_listener_with_callback_and_bool(name, callback, capture);
    };
    listen("contextmenu", context.as_ref().unchecked_ref(), false);
    listen("keydown", key.as_ref().unchecked_ref(), false);
    listen("pointerdown", down.as_ref().unchecked_ref(), false);
    listen("pointermove", moved.as_ref().unchecked_ref(), false);
    for name in ["pointerup", "pointercancel", "pointerleave"] {
        listen(name, stop.as_ref().unchecked_ref(), false);
    }
    listen("click", click.as_ref().unchecked_ref(), true);

    // Слушателей снимаем сами и до того, как уронить их замыкания: узел,
    // снятый из-под указателя (выдача перезапросилась, пока мышь стояла над
    // карточкой), всё равно получает от WebKit `pointerleave` — и тот
    // стрелял по освобождённому замыканию: «closure invoked recursively or
    // after being dropped», плавающая ошибка рядом с любым обновлением
    // выдачи (CLAUDE.md, «Событие узла может прийти после снятия узла»).
    // Замыкания лежат в локальном хранилище владельца; уборка владельца
    // идёт раньше, чем он освобождает хранилища, — забираем их оттуда.
    let held = StoredValue::new_local(Some((context, key, down, moved, stop, click)));
    on_cleanup(move || {
        let Some(Some((context, key, down, moved, stop, click))) =
            held.try_update_value(Option::take)
        else {
            return;
        };
        let _ = target.try_with_value(|element| {
            let unlisten = |name: &str, callback: &js_sys::Function, capture: bool| {
                let _ =
                    element.remove_event_listener_with_callback_and_bool(name, callback, capture);
            };
            unlisten("contextmenu", context.as_ref().unchecked_ref(), false);
            unlisten("keydown", key.as_ref().unchecked_ref(), false);
            unlisten("pointerdown", down.as_ref().unchecked_ref(), false);
            unlisten("pointermove", moved.as_ref().unchecked_ref(), false);
            for name in ["pointerup", "pointercancel", "pointerleave"] {
                unlisten(name, stop.as_ref().unchecked_ref(), false);
            }
            unlisten("click", click.as_ref().unchecked_ref(), true);
        });
        // Взведённый таймер долгого нажатия — тоже: сначала снять, потом
        // уронить его замыкание.
        if let Some(window) = web_sys::window() {
            let _ = timer.try_update_value(|slot| {
                if let Some((handle, _)) = slot.take() {
                    window.clear_timeout_with_handle(handle);
                }
            });
        }
    });
}

/// Шторка действий. Показывается `<Show>`-ом рядом с держателем жеста,
/// поэтому существует ровно пока открыта.
#[component]
pub fn ActionSheet(
    release: Release,
    /// Номер экземпляра карточки, которая её позвала.
    token: u32,
    /// Список карточки. Общий сигнал, а не копия: шторка меняет его
    /// оптимистично, а карточка тем же сигналом рисует пилюлю.
    list: RwSignal<Option<String>>,
    /// Избранное карточки — по той же причине общим сигналом.
    favorite: RwSignal<bool>,
) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let toasts = expect_context::<Toasts>();
    let mutations = expect_context::<Mutations>();
    let account = expect_context::<crate::shell::Account>();
    let nav = expect_context::<Nav>();

    let id = release.id;
    let title = release.title();
    let letter = release.letter();
    let image = release.image.clone();
    let episodes = episodes_line(release.episodes_released, release.episodes_total);
    let grade = release.grade;
    // Через `StoredValue`: обработчики внутри `Show` обязаны быть `Fn`, а
    // замыкание, забирающее релиз с собой, — только `FnOnce`.
    let card = StoredValue::new(release);

    let node = NodeRef::<leptos::html::Dialog>::new();
    // Второй уровень: выбор списка. Отдельным шагом внутри той же шторки, а
    // не вложенным меню: под пальцем подменю раскрывать некуда.
    let picking = RwSignal::new(false);

    // Показ и место. Точку читаем сигналом: второй правый клик по той же
    // карточке обязан переставить шторку, а `<Show>` её не пересобирает —
    // условие-то не менялось.
    let spot = held();
    Effect::new(move |_| {
        let Some(spot) = spot.get() else { return };
        if spot.token != token {
            return;
        }
        // «В список» на карточке — сразу второй уровень, выбор списка.
        if spot.pick_list {
            picking.set(true);
        }
        let Some(element) = node.get() else { return };
        if !element.open() {
            let _ = element.show_modal();
        }
        place_at(&element, spot.x, spot.y);
    });

    // Закрытие: своё состояние снимаем по событию платформы, а не наоборот.
    // Так Escape, клик мимо и наши собственные вызовы сходятся в одной точке.
    let dismiss = move || match node.get_untracked() {
        Some(element) => element.close(),
        None => close(),
    };

    let open_release = move || {
        // Сначала закрыть, потом уходить: экран под шторкой станет скрытым,
        // и открытый в нём диалог остался бы висеть в верхнем слое.
        dismiss();
        nav.open_release(card.get_value());
    };

    let copy_link = move || {
        dismiss();
        // Веб-адрес оригинала, а не наша схема `anixart://`: скопированное
        // уходит в чужой мессенджер, где своя схема не станет ссылкой и
        // никому не откроется. Правило одно на всё приложение и живёт на
        // экране релиза.
        let link = crate::release::release_link(id);
        leptos::task::spawn_local(async move {
            if copy_to_clipboard(&link).await {
                toasts.show("Ссылка скопирована", None);
            } else {
                toasts.show("Буфер обмена недоступен", None);
            }
        });
    };

    // Оптимистично: показываем сразу, откатываем по ошибке. Шина будит все
    // живые карточки этого релиза — на каждом экране, а не только здесь.
    let toggle_favorite = move || {
        dismiss();
        if account.0.get_untracked().is_none() {
            toasts.need_sign_in("Избранное — после входа в аккаунт");
            return;
        }

        let want = !favorite.get_untracked();
        favorite.set(want);
        mutations.favorited(id, want);
        leptos::task::spawn_local(async move {
            let done = if want {
                bridge::add_favorite(id).await
            } else {
                bridge::remove_favorite(id).await
            };
            if let Err(error) = done {
                // После `await` — только `try_set`: карточка могла уйти
                // вместе со своими сигналами, пока ответ шёл.
                let _ = favorite.try_set(!want);
                mutations.favorited(id, !want);
                toasts.failure("Не получилось", &error);
            }
        });
    };

    let move_to = move |next: Option<String>| {
        dismiss();
        if account.0.get_untracked().is_none() {
            toasts.need_sign_in("Списки — после входа в аккаунт");
            return;
        }

        let before = list.get_untracked();
        if before == next {
            return;
        }
        list.set(next.clone());
        mutations.moved(id, next.clone());
        leptos::task::spawn_local(async move {
            let done = match (&before, &next) {
                (_, Some(next)) => bridge::add_to_list(next, id).await,
                (Some(before), None) => bridge::remove_from_list(before, id).await,
                (None, None) => Ok(()),
            };
            if let Err(error) = done {
                let _ = list.try_set(before.clone());
                mutations.moved(id, before);
                toasts.failure("Не получилось", &error);
            }
        });
    };

    // Подпись текущего списка: она стоит справа в строке «В список», чтобы
    // не открывать её ради вопроса «а где он сейчас».
    let current = move || {
        list.get()
            .and_then(|current| {
                LISTS
                    .iter()
                    .find(|(id, _)| *id == current)
                    .map(|(_, label)| (*label).to_string())
            })
            .unwrap_or_else(|| NOT_WATCHING.1.to_string())
    };

    view! {
        <dialog
            class="action-sheet"
            data-sheet="release"
            aria-label="Действия с релизом"
            node_ref=node
            on:close=move |_| {
                picking.set(false);
                close();
            }
            // Escape закрывает и без нас — «close watcher» платформы, — но
            // только по настоящему нажатию: самопроверка шлёт событие
            // программно, а непроверенным событиям действие по умолчанию не
            // положено. Свой обработчик стоит ради неё и ничего не ломает:
            // закрытое ещё раз не закроется.
            on:keydown=move |event: web_sys::KeyboardEvent| {
                if event.key() == "Escape" {
                    dismiss();
                }
            }
            // Клик мимо. Цель на подложке — сам `<dialog>`, поэтому хватает
            // сравнения целей: у содержимого своя обёртка, и его клики
            // доходят сюда уже с другой целью.
            on:click=move |event: web_sys::MouseEvent| {
                let outside = node
                    .get_untracked()
                    .zip(event.target())
                    .is_some_and(|(element, target)| {
                        let element: &web_sys::EventTarget = element.as_ref();
                        *element == target
                    });
                if outside {
                    dismiss();
                }
            }
        >
            <div class="action-sheet-body">
                <span class="action-sheet-grip" aria-hidden="true"></span>
                <div class="action-sheet-head">
                    <span class="action-sheet-poster">
                        {move || match (proxy.get(), image.clone()) {
                            (Some(base), Some(url)) => {
                                let src = bridge::image(&Some(base), &url, 144);
                                view! { <FadeImage src=src lazy=false /> }.into_any()
                            }
                            _ => {
                                view! { <span class="poster-letter">{letter.clone()}</span> }
                                    .into_any()
                            }
                        }}
                    </span>
                    <span class="action-sheet-text">
                        <span class="action-sheet-title">{title.clone()}</span>
                        <span class="action-sheet-meta">
                            {episodes.clone().map(|text| view! { <span>{text}</span> })}
                            {(episodes.is_some() && grade > 0.0)
                                .then(|| {
                                    view! { <span class="card-dot" aria-hidden="true">"·"</span> }
                                })}
                            {(grade > 0.0)
                                .then(|| {
                                    view! {
                                        <span class="grade">
                                            {short_grade(grade)}
                                            <Icon name="star" filled=true size=IconSize::Xs />
                                        </span>
                                    }
                                })}
                        </span>
                    </span>
                </div>
                <hr class="action-sheet-rule" />

                <Show when=move || !picking.get()>
                    <div class="action-sheet-list" role="menu" aria-label="Действия">
                        <button
                            class="action-sheet-item"
                            type="button"
                            role="menuitem"
                            on:click=move |_| open_release()
                        >
                            <Icon name="caret-right" size=IconSize::Lg />
                            <span class="action-sheet-label">"Открыть"</span>
                        </button>
                        <button
                            class="action-sheet-item"
                            type="button"
                            role="menuitem"
                            aria-haspopup="menu"
                            on:click=move |_| picking.set(true)
                        >
                            <Icon name="bookmark-simple" size=IconSize::Lg />
                            <span class="action-sheet-label">"В список"</span>
                            <span class="action-sheet-note">{current}</span>
                            <Icon name="caret-right" size=IconSize::Sm />
                        </button>
                        <button
                            class="action-sheet-item"
                            type="button"
                            role="menuitem"
                            on:click=move |_| toggle_favorite()
                        >
                            // Избранное — сердце, как на карточке: звезда
                            // означает оценку (DESIGN.md, «Карточка релиза»).
                            <Icon name="heart" filled=favorite size=IconSize::Lg />
                            <span class="action-sheet-label">
                                {move || {
                                    if favorite.get() { "Из избранного" } else { "В избранное" }
                                }}
                            </span>
                        </button>
                        <button
                            class="action-sheet-item"
                            type="button"
                            role="menuitem"
                            on:click=move |_| copy_link()
                        >
                            <Icon name="copy" size=IconSize::Lg />
                            <span class="action-sheet-label">"Скопировать ссылку"</span>
                        </button>
                    </div>
                </Show>

                <Show when=move || picking.get()>
                    <div class="action-sheet-list" role="menu" aria-label="Списки">
                        <button
                            class="action-sheet-item"
                            type="button"
                            role="menuitem"
                            on:click=move |_| picking.set(false)
                        >
                            <Icon name="caret-left" size=IconSize::Lg />
                            <span class="action-sheet-label">"Назад"</span>
                        </button>
                        {std::iter::once(&NOT_WATCHING)
                            .chain(LISTS.iter())
                            .map(|(key, label)| {
                                let key = *key;
                                let chosen = Signal::derive(move || {
                                    list.get().as_deref().unwrap_or(NOT_WATCHING.0) == key
                                });
                                view! {
                                    <button
                                        class="action-sheet-item"
                                        class:action-sheet-item--chosen=move || chosen.get()
                                        type="button"
                                        role="menuitemradio"
                                        aria-checked=move || chosen.get().to_string()
                                        on:click=move |_| {
                                            move_to(
                                                (key != NOT_WATCHING.0).then(|| key.to_string()),
                                            );
                                        }
                                    >
                                        <span class="action-sheet-check" aria-hidden="true">
                                            <Icon name="check" size=IconSize::Md />
                                        </span>
                                        <span class="action-sheet-label">{*label}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                </Show>

                // Большая «Закрыть» внизу — как в оригинале. На десктопе её
                // нет: там закрывают клавишей и кликом мимо, и целая строка
                // под это была бы лишней (`app.css`, зона H).
                <button class="action-sheet-close" type="button" on:click=move |_| dismiss()>
                    "Закрыть"
                </button>
            </div>
        </dialog>
    }
}

/// Ставит шторку у точки вызова, не выпуская за края окна.
///
/// Правило то же, что у меню (`place_under`): вправо-вниз от точки, а где не
/// помещается — к противоположному краю. Значения кладём в переменные, а не
/// прямо в `left`/`top`: на телефоне шторку прижимает к низу `app.css`, и
/// строчный стиль он перебить бы не смог.
fn place_at(sheet: &web_sys::HtmlElement, x: f64, y: f64) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let view_width = window
        .inner_width()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    let view_height = window
        .inner_height()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);

    let box_ = sheet.get_bounding_client_rect();
    const GAP: f64 = 8.0;

    let left = x.min(view_width - box_.width() - GAP).max(GAP);
    let top = if y + box_.height() <= view_height - GAP {
        y
    } else {
        (view_height - box_.height() - GAP).max(GAP)
    };

    let style = sheet.style();
    let _ = style.set_property("--sheet-left", &format!("{left}px"));
    let _ = style.set_property("--sheet-top", &format!("{top}px"));
}

/// Кладёт текст в буфер обмена. `true` — легло.
///
/// Своя копия правила с экрана релиза: там она приватная, а выносить её в
/// общий модуль ради второго вызова значит править чужой файл. Через
/// `Reflect`, а не `web_sys::Clipboard`: в незащищённом контексте
/// `navigator.clipboard` просто нет, и типизированная обёртка это не спасает.
async fn copy_to_clipboard(text: &str) -> bool {
    let key = |name: &str| wasm_bindgen::JsValue::from_str(name);
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(navigator) = js_sys::Reflect::get(&window, &key("navigator")) else {
        return false;
    };
    let Ok(clipboard) = js_sys::Reflect::get(&navigator, &key("clipboard")) else {
        return false;
    };
    let Ok(write) = js_sys::Reflect::get(&clipboard, &key("writeText")) else {
        return false;
    };
    let Ok(write) = write.dyn_into::<js_sys::Function>() else {
        return false;
    };
    let Ok(answer) = write.call1(&clipboard, &key(text)) else {
        return false;
    };
    let Ok(promise) = answer.dyn_into::<js_sys::Promise>() else {
        // Обещания нет — значит и отказа не будет: считаем, что легло.
        return true;
    };
    wasm_bindgen_futures::JsFuture::from(promise).await.is_ok()
}
