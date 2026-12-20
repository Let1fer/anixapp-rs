//! Примитивы интерфейса.
//!
//! Поведение берётся из WAI-ARIA APG, а трудное делает сам вебвью: замер
//! показал, что `popover`, `dialog.showModal()` и `anchor-name` поддержаны
//! (см. `DESIGN.md`). Поэтому компоненты тонкие: платформа держит верхний
//! слой, закрытие по клику мимо, ловушку фокуса и Escape, а мы добавляем
//! роли, клавиши и оформление.

#![allow(
    dead_code,
    reason = "примитивы приезжают раньше экранов, которые их зовут: каталог — шаг 5, релиз — шаг 6"
)]

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::action_sheet::release_actions;
use crate::icon::{Icon, IconSize};

/// Списки профиля: идентификатор из ядра (`anix_api::BookmarkList`) и подпись.
///
/// Таблица одна на весь фронт: подписи попадают и в меню на экране релиза,
/// и в пилюлю на карточке, и разъезжаться им нельзя.
pub const LISTS: [(&str, &str); 5] = [
    ("watching", "Смотрю"),
    ("planned", "В планах"),
    ("completed", "Просмотрено"),
    ("on_hold", "Отложено"),
    ("dropped", "Брошено"),
];

/// Число со склонением: «1 оценка», «2 оценки», «5 оценок».
///
/// Правило то же, что у CLDR для русского: единственное — на 1, кроме 11;
/// малое множественное — на 2-4, кроме 12-14; остальное — множественное.
/// Само число разделяется на разряды неразрывным пробелом, как в оригинале
/// (`DigitsKt`, `DecimalFormat("#,###.##")` с пробелом-разделителем).
pub fn counted(count: i64, one: &str, few: &str, many: &str) -> String {
    format!("{} {}", grouped(count), plural(count, one, few, many))
}

/// Нижняя граница выдачи, которая продолжается: «Более 25 релизов».
///
/// Общего числа API не отдаёт (`docs/API.md`), а «Показано 25, есть ещё»
/// говорило языком устройства списка (ревью фазы 9, `docs/ux/`). После
/// «более» слово стоит в родительном: «более 21 релиза», «более 25
/// релизов» — то есть формы `few` и `many`, а не `one`.
pub fn more_than(count: i64, one: &str, few: &str, many: &str) -> String {
    // Форма `one` после «более» не встречается: «более 21 релиза».
    let _ = one;
    format!(
        "Более {} {}",
        grouped(count),
        plural(count, few, many, many)
    )
}

/// Только слово к числу: «комментарий», «комментария», «комментариев».
///
/// Для мест, где число и подпись — разные элементы (счётчик и подпись в
/// пилюле), а правило склонения должно остаться одним на всё приложение.
pub fn plural<'a>(count: i64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let tail = count.unsigned_abs() % 100;
    match (tail / 10, tail % 10) {
        (1, _) => many,
        (_, 1) => one,
        (_, 2..=4) => few,
        _ => many,
    }
}

/// Слово после «N из M» — в родительном падеже и по числу M: «из 21
/// серии», «из 22 серий», «из 11 серий». Счётная форма (`plural`) здесь
/// врёт: «9 из 21 серия», «12 из 24 серии».
pub fn genitive<'a>(count: i64, singular: &'a str, many: &'a str) -> &'a str {
    plural(count, singular, many, many)
}

/// Число с разрядами через неразрывный пробел: 101 557.
pub fn grouped(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\u{a0}');
        }
        out.push(digit);
    }
    out
}

/// Сколько серий у релиза — строкой для ряда метаданных карточки.
///
/// Главный факт при выборе «смотреть ли»: двенадцать серий и пятьсот — разные
/// обязательства, и в оригинале он стоит первым в том же ряду
/// (`item_release_card`). Три случая, и все три — про данные, а не про статус:
/// вышло меньше, чем всего, — «7 из 12 эп.»; всё вышло — «12 эп.»; про общее
/// число ничего не известно — «7 эп.» по вышедшим. Нет ни того, ни другого —
/// строки нет вовсе: пустое место честнее выдуманного нуля.
///
/// Сокращение «эп.», а не «эпизодов»: ряд живёт в карточке шириной 168 px
/// рядом с оценкой, и полное слово вытесняет её за край.
pub fn episodes_line(released: Option<i32>, total: Option<i32>) -> Option<String> {
    let released = released.filter(|count| *count > 0);
    let total = total.filter(|count| *count > 0);
    match (released, total) {
        (Some(released), Some(total)) if released < total => {
            Some(format!("{released} из {total}\u{a0}эп."))
        }
        (_, Some(total)) => Some(format!("{total}\u{a0}эп.")),
        (Some(released), None) => Some(format!("{released}\u{a0}эп.")),
        (None, None) => None,
    }
}

/// Оценка на карточке: один знак после запятой, целое — без хвоста.
/// Так же считает оригинал (`DigitsKt.l1l11l11II`).
pub fn short_grade(grade: f64) -> String {
    let rounded = (grade * 10.0).round() / 10.0;
    let text = format!("{rounded:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_string()
}

// ── кнопки ────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Главное действие: сплошная заливка акцентом.
    Primary,
    Secondary,
    Ghost,
    /// Опасное: контур, а не заливка — акцент и опасность у нас один красный,
    /// и различает их форма (см. `DESIGN.md`).
    Danger,
    /// Кнопка меню в виде чипа (DESIGN.md версии 2, «Чип»): порядок выдачи
    /// в комментариях и коллекциях — «Сначала популярные ▾».
    Chip,
}

impl ButtonKind {
    fn class(self) -> &'static str {
        match self {
            ButtonKind::Primary => "btn btn--primary",
            ButtonKind::Secondary => "btn btn--secondary",
            ButtonKind::Ghost => "btn btn--ghost",
            ButtonKind::Danger => "btn btn--danger",
            ButtonKind::Chip => "chip chip--button chip--menu",
        }
    }
}

/// Кольцо в системе координат 42×42. Размеры — из оригинала
/// (`PieChartData`): дырка ровно в половину радиуса, а кольцо занимает круг
/// целиком. Отсюда внешний радиус 21, внутренний 10.5, толщина 10.5,
/// осевой радиус — середина между ними.
const RADIUS: f64 = 15.75;

/// Длина осевой окружности: в ней считаются длины дуг и их начала.
const CIRCUMFERENCE: f64 = std::f64::consts::TAU * RADIUS;

/// Промежуток между секторами. В оригинале `slicesSpacing = 2` при круге
/// в 138 dp — те же 2 dp в нашей сетке 42 единицы на 138.
const GAP: f64 = 2.0 * 42.0 / 138.0;

/// Дуги кольца: номер списка, длина и начало в сотых долях окружности.
///
/// Нулевые доли пропускаются, как в оригинале: сектор нулевой длины всё
/// равно виден из-за промежутка и врёт. Единственная доля рисуется сплошным
/// кольцом — промежуток сам с собой выглядит надрезом неизвестно зачем.
fn arcs(values: [i64; 5]) -> Vec<(usize, f64, f64)> {
    let total: i64 = values.iter().sum();
    if total <= 0 {
        return Vec::new();
    }
    let shares: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter(|(_, value)| **value > 0)
        .map(|(index, value)| (index, *value as f64 * CIRCUMFERENCE / total as f64))
        .collect();
    let gap = if shares.len() > 1 { GAP } else { 0.0 };

    let mut offset = 0.0;
    shares
        .into_iter()
        .map(|(index, share)| {
            let length = (share - gap).max(0.5);
            // Ноль `stroke-dashoffset` у SVG — три часа, а доли принято
            // отсчитывать с двенадцати: отсюда сдвиг на четверть круга.
            let start = CIRCUMFERENCE / 4.0 - offset;
            offset += share;
            (index, length, start)
        })
        .collect()
}

/// Кольцевая диаграмма долей: по одному сектору на список, нулевые
/// пропускаются. Тот же виджет, что на вкладке статистики оригинала
/// (`item_profile_content_tab_statistics.xml`): кольцо с дыркой в половину
/// радиуса и промежутками между секторами.
///
/// Радиус подобран так, что длина окружности равна ровно 100 — тогда
/// `stroke-dasharray` считается прямо в процентах, без тригонометрии.
#[component]
pub fn Donut(values: [i64; 5], #[prop(default = 168)] size: u32) -> impl IntoView {
    let arcs = arcs(values);
    // Сводка для озвучивания: «Смотрю — 12, В планах — 5…»
    let summary: String = LISTS
        .iter()
        .enumerate()
        .filter(|(i, _)| values[*i] > 0)
        .map(|(i, (_, label))| {
            format!(
                "{}: {}",
                label,
                counted(values[i], "релиз", "релиза", "релизов")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let label = if summary.is_empty() {
        "Нет релизов в списках".to_string()
    } else {
        summary
    };

    view! {
        <svg
            class="donut"
            width=size
            height=size
            viewBox="0 0 42 42"
            role="img"
            aria-label=label
        >
            <circle class="donut-track" cx="21" cy="21" r=RADIUS fill="none" />
            {arcs
                .into_iter()
                .map(|(index, length, start)| {
                    let (id, _) = LISTS[index];
                    view! {
                        <circle
                            class=format!("donut-slice donut-slice--{}", id.replace('_', "-"))
                            cx="21"
                            cy="21"
                            r=RADIUS
                            fill="none"
                            // Контур окружности начинается на «трёх часах», и
                            // штрих, проходящий через это место, WebKit
                            // рисует двумя кусками со стыком — тонкой линией
                            // поперёк сектора. Поворачиваем окружность на
                            // четверть: начало контура встаёт на двенадцать,
                            // на границу первого сектора, и четверть из
                            // смещения (`arcs`) уходит.
                            transform="rotate(-90 21 21)"
                            stroke-dasharray=format!("{length} {}", CIRCUMFERENCE - length)
                            stroke-dashoffset=format!("{}", start - CIRCUMFERENCE / 4.0)
                        />
                    }
                })
                .collect_view()}
        </svg>
    }
}

// ── чипы, бейджи, аватары ─────────────────────────────────────────────────

#[component]
pub fn Chip(
    #[prop(into)] label: String,
    /// Крестик снятия: чип условия можно убрать, чип-метку — нет.
    #[prop(optional)]
    on_remove: Option<Callback<()>>,
    #[prop(default = false)] selected: bool,
) -> impl IntoView {
    view! {
        <span class="chip" class:chip--selected=selected>
            {label}
            {on_remove
                .map(|callback| {
                    view! {
                        <button
                            class="chip-remove"
                            type="button"
                            aria-label="Убрать условие"
                            on:click=move |_| callback.run(())
                        >
                            <Icon name="x" size=IconSize::Xs />
                        </button>
                    }
                })}
        </span>
    }
}

#[component]
pub fn Badge(
    #[prop(into)] label: String,
    #[prop(default = "")] tone: &'static str,
) -> impl IntoView {
    view! { <span class="badge" class:badge--success=move || tone == "success">{label}</span> }
}

/// Аватар: картинка, пока её нет — первая буква имени.
///
/// Картинка идёт через прокси: прямые ссылки на CDN наружу не отдаются
/// (ADR-005), а мимо ресайза аватар весил бы как постер. Размер коробки
/// задаёт место применения — компонент отвечает только за содержимое.
#[component]
pub fn Avatar(
    #[prop(into)] name: String,
    /// Ссылка из профиля. `None` или пусто — рисуем букву.
    #[prop(default = None)]
    src: Option<String>,
    /// Ширина для ресайза на прокси. Вдвое больше коробки: экраны плотные.
    #[prop(default = 72)]
    width: u32,
) -> impl IntoView {
    let proxy = expect_context::<crate::bridge::ProxyBase>().0;
    let letter = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let picture = src.filter(|url| !url.trim().is_empty());

    view! {
        <span class="avatar" aria-hidden="true">
            {move || match (proxy.get(), picture.clone()) {
                (Some(base), Some(url)) => {
                    let source = crate::bridge::image(&Some(base), &url, width);
                    view! { <FadeImage src=source /> }.into_any()
                }
                _ => view! { {letter.clone()} }.into_any(),
            }}
        </span>
    }
}

// ── вкладки и переключатель значений ──────────────────────────────────────

/// Переключает содержимое: `role="tablist"`, стрелки, `aria-selected`.
///
/// Это не то же самое, что `Segmented`: тот выбирает значение. Выглядят
/// одинаково, а озвучиваются по-разному — путать их нельзя.
#[component]
pub fn Tabs(
    items: Vec<(String, String)>,
    #[prop(into)] active: Signal<String>,
    on_select: Callback<String>,
    #[prop(into)] label: String,
) -> impl IntoView {
    // Полоса — `TabStrip`: подводка выбранной вкладки в кадр, градиент у
    // края, куда ещё можно прокрутить, стрелки, Home и End. Своей полосой
    // без подводки выбранная пятая вкладка профиля оставалась за краем
    // телефона, и подчёркнуто не было ничего (ревью 2026-12-05).
    let count = items.len();
    view! {
        <TabStrip label=label active=active count=Signal::derive(move || count)>
            {items
                .into_iter()
                .map(|(id, title)| {
                    let selected = {
                        let id = id.clone();
                        Signal::derive(move || active.get() == id)
                    };
                    view! {
                        <button
                            class="tab"
                            role="tab"
                            type="button"
                            aria-selected=move || selected.get().to_string()
                            tabindex=move || if selected.get() { "0" } else { "-1" }
                            on:click=move |_| on_select.run(id.clone())
                        >
                            {title}
                        </button>
                    }
                })
                .collect_view()}
        </TabStrip>
    }
}

/// Выбирает значение: `role="radiogroup"`. Внешне то же, что вкладки, и
/// бегунок так же переезжает к выбранному (`tab_indicator`).
#[component]
pub fn Segmented(
    #[prop(into)] items: Signal<Vec<(String, String)>>,
    #[prop(into)] active: Signal<String>,
    on_select: Callback<String>,
    #[prop(into)] label: String,
) -> impl IntoView {
    let strip = NodeRef::<leptos::html::Div>::new();
    tab_indicator(strip, active, Signal::derive(move || items.with(Vec::len)));
    view! {
        <div class="tabs" role="radiogroup" aria-label=label node_ref=strip>
            <span class="tabs-indicator" aria-hidden="true"></span>
            {move || items
                .get()
                .into_iter()
                .map(|(id, title)| {
                    let selected = {
                        let id = id.clone();
                        Signal::derive(move || active.get() == id)
                    };
                    let choose = id.clone();
                    view! {
                        <button
                            class="tab"
                            role="radio"
                            type="button"
                            aria-checked=move || selected.get().to_string()
                            on:click=move |_| on_select.run(choose.clone())
                        >
                            {title}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

// ── меню на popover ───────────────────────────────────────────────────────

/// Пункт меню: подпись, необязательная клавиша и признак опасности.
#[derive(Clone)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub hint: Option<String>,
    pub danger: bool,
    /// Свой признак выбора — для второй группы в том же меню (направление
    /// сортировки рядом с полем): общий `selected` у меню один. Сигналом,
    /// а не `bool`: `For` не пересоздаёт пункт с прежним ключом.
    pub checked: Option<Signal<bool>>,
    /// Линия над пунктом: с него начинается следующая группа.
    pub divided: bool,
}

impl MenuItem {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            danger: false,
            checked: None,
            divided: false,
        }
    }

    pub fn checked(mut self, checked: Signal<bool>) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn divided(mut self) -> Self {
        self.divided = true;
        self
    }

    pub fn hint(mut self, hint: &str) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// Кнопка с меню.
///
/// Верхний слой, закрытие по клику мимо и привязку к кнопке даёт платформа
/// (`popover` + `anchor-name`). Наше — роли, перемещение стрелками и то,
/// что выбор закрывает меню.
#[component]
pub fn MenuButton(
    /// Сигналом, а не строкой: у кнопки сортировки подпись меняется вместе
    /// с выбранным значением.
    #[prop(into)]
    label: Signal<String>,
    #[prop(into)] items: Signal<Vec<MenuItem>>,
    on_pick: Callback<String>,
    #[prop(default = ButtonKind::Secondary)] kind: ButtonKind,
    /// Имя якоря. Служит и приметой в разметке (`data-menu`), поэтому
    /// осмысленное: `release-list`, `catalog-sort`. Уникальность
    /// обеспечивается сама, номером экземпляра.
    #[prop(into)]
    anchor: String,
    /// Идентификатор выбранного пункта. Меню с выбором озвучивается как
    /// `menuitemradio` и подсвечивает выбранное; без этого свойства меню
    /// остаётся списком действий.
    ///
    /// Отдельным сигналом, а не полем `MenuItem`, потому что `For` внутри
    /// ключуется по `id`: при неизменных ключах он не пересоздаёт детей,
    /// и признак, вшитый в пункт при сборке списка, потом уже не менялся —
    /// подпись «сейчас здесь» так и оставалась на прежнем пункте.
    #[prop(optional, into)]
    selected: Option<Signal<Option<String>>>,
    /// Значок перед подписью — у сортировки он показывает направление.
    #[prop(optional, into)]
    icon: Option<Signal<String>>,
    /// Имя кнопки словами, когда подпись говорит не всё: «Сортировка:
    /// по году, по убыванию» при видимом «По году» со значком.
    #[prop(optional, into)]
    aria_label: Option<Signal<String>>,
) -> impl IntoView {
    // Номер экземпляра в `id` и в имени якоря обязателен: экраны не
    // размонтируются (ADR-011), и два экрана релиза в разных вкладках живут
    // одновременно. С общим `id` кнопка второго экрана открывала popover
    // первого — а тот лежит в скрытом `display: none` поддереве и не
    // показывается вовсе. Меню просто переставало открываться.
    let unique = next_menu_id();
    let popover_id = format!("menu-{anchor}-{unique}");
    let anchor_name = format!("{anchor}-{unique}");
    let anchor_style = format!("anchor-name: --{anchor_name}");
    let menu_style = format!("position-anchor: --{anchor_name}");
    let close_id = popover_id.clone();
    let marker = anchor.clone();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let sheet = NodeRef::<leptos::html::Div>::new();

    view! {
        <button
            class=kind.class()
            type="button"
            node_ref=trigger
            style=anchor_style
            popovertarget=popover_id.clone()
            aria-haspopup="menu"
            aria-label=move || aria_label.map(|label| label.get())
            title=move || aria_label.map(|label| label.get())
        >
            {icon.map(|name| view! { <Icon name=name size=IconSize::Sm /> })}
            // Подпись отдельным элементом: в кнопке фиксированной ширины
            // длинное название озвучки должно обрезаться многоточием, а
            // голый текстовый узел внутри flex так не умеет.
            <span class="btn-label">{label}</span>
            <Icon name="caret-down" size=IconSize::Xs />
        </button>
        <div
            class="menu"
            role="menu"
            popover="auto"
            id=popover_id
            data-menu=marker
            node_ref=sheet
            style=menu_style
            // Где нет CSS anchor positioning — в Android WebView 124 его
            // нет, — `position-area` не работает, и popover остаётся там,
            // куда его поставил браузер: в углу экрана, далеко от кнопки.
            // Тогда ставим руками при открытии.
            on:toggle=move |_| {
                if anchored() {
                    return;
                }
                let (Some(menu), Some(button)) = (sheet.get_untracked(), trigger.get_untracked())
                else {
                    return;
                };
                // Микрозадачей: в момент `toggle` у меню ещё нет раскладки
                // (`display` ему даёт только `:popover-open`), размеры
                // нулевые, и по ним не прижать к краю окна. Не `rAF`:
                // у перекрытого окна кадры не идут (CLAUDE.md).
                queue_microtask(move || place_under(&menu, &button));
            }
        >
            <For
                each=move || items.get()
                key=|item| item.id.clone()
                children=move |item| {
                    let id = item.id.clone();
                    let close = close_id.clone();
                    let own = item.checked;
                    let radio = selected.is_some() || own.is_some();
                    let chosen = {
                        let id = item.id.clone();
                        Signal::derive(move || match own {
                            Some(checked) => checked.get(),
                            None => selected
                                .is_some_and(|value| value.get().as_deref() == Some(id.as_str())),
                        })
                    };
                    view! {
                        <button
                            class="menu-item"
                            class:menu-item--danger=item.danger
                            class:menu-item--chosen=move || chosen.get()
                            class:menu-item--divided=item.divided
                            role=if radio { "menuitemradio" } else { "menuitem" }
                            aria-checked=move || {
                                radio.then(|| if chosen.get() { "true" } else { "false" })
                            }
                            type="button"
                            on:click=move |_| {
                                on_pick.run(id.clone());
                                hide_popover(&close);
                            }
                        >
                            // Колонка под галочкой одна на все пункты — тогда
                            // подписи стоят в столбик, а не пляшут на ширину
                            // отметки. У меню без выбора её нет вовсе.
                            {radio.then(|| {
                                view! {
                                    <span class="menu-check" aria-hidden="true">
                                        <Icon name="check" size=IconSize::Md />
                                    </span>
                                }
                            })}
                            <span class="menu-label">{item.label}</span>
                            {item.hint.map(|hint| view! { <span class="menu-key">{hint}</span> })}
                        </button>
                    }
                }
            />
        </div>
    }
}

/// Номер экземпляра меню. `id` и `anchor-name` обязаны быть уникальны
/// в документе, а одинаковых меню у нас может быть несколько сразу.
fn next_menu_id() -> u32 {
    thread_local! {
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    NEXT.with(|next| {
        let value = next.get() + 1;
        next.set(value);
        value
    })
}

/// `CSS.supports` своей привязкой: в `web-sys` пространство имён `CSS`
/// под фичей не отдаётся, а через `Reflect` выходит длиннее и без типов.
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = CSS, js_name = supports)]
    fn css_supports(property: &str, value: &str) -> bool;
}

/// Умеет ли платформа привязывать popover к кнопке средствами CSS.
///
/// Считается один раз: ответ в пределах запуска не меняется, а
/// `CSS.supports` на каждое открытие меню — лишняя работа.
fn anchored() -> bool {
    thread_local! {
        static SUPPORTED: std::cell::OnceCell<bool> = const { std::cell::OnceCell::new() };
    }
    SUPPORTED.with(|cell| {
        *cell.get_or_init(|| {
            // Привязка нужна целиком: без `anchor-name` бесполезна и
            // `position-area`. Спрашиваем про обе.
            css_supports("anchor-name", "--x") && css_supports("position-area", "bottom")
        })
    })
}

/// Ставит меню под кнопкой, не выпуская за края окна.
///
/// Координаты экранные: у открытого popover браузер ставит `position:
/// fixed`, так что `getBoundingClientRect` кнопки годится как есть.
fn place_under(menu: &web_sys::HtmlElement, button: &web_sys::HtmlElement) {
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

    let near = button.get_bounding_client_rect();
    let box_ = menu.get_bounding_client_rect();
    const GAP: f64 = 4.0;

    // Вправо от левого края кнопки, но не за правый край окна.
    let left = near.left().min(view_width - box_.width() - GAP).max(GAP);
    // Под кнопкой, а если снизу не помещается — над ней.
    let below = near.bottom() + GAP;
    let top = if below + box_.height() <= view_height - GAP {
        below
    } else {
        (near.top() - box_.height() - GAP).max(GAP)
    };

    let style = menu.style();
    let _ = style.set_property("inset", "auto");
    let _ = style.set_property("left", &format!("{left}px"));
    let _ = style.set_property("top", &format!("{top}px"));
}

/// Закрывает поповер после выбора: платформа закрывает его по клику мимо,
/// но не по выбору пункта.
fn hide_popover(id: &str) {
    let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id))
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let _ = element.hide_popover();
}

// ── диалог ────────────────────────────────────────────────────────────────

/// Модальный диалог на `<dialog>`: ловушка фокуса, Escape и подложка — от
/// платформы. Применяется только к необратимому; обратимое отменяется тостом.
#[component]
pub fn Dialog(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] title: String,
    #[prop(into)] body: String,
    #[prop(into)] confirm: String,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Dialog>::new();

    Effect::new(move |_| {
        let Some(element) = node.get() else { return };
        if open.get() {
            let _ = element.show_modal();
        } else {
            element.close();
        }
    });

    view! {
        <dialog
            class="dialog"
            node_ref=node
            on:cancel=move |event: web_sys::Event| {
                event.prevent_default();
                on_cancel.run(());
            }
        >
            <h2 class="dialog-title">{title}</h2>
            <p class="dialog-body">{body}</p>
            <div class="dialog-actions">
                <button class="btn btn--ghost btn--text" type="button" on:click=move |_| on_cancel.run(())>
                    "Отмена"
                </button>
                <button class="btn btn--danger" type="button" on:click=move |_| on_confirm.run(())>
                    {confirm}
                </button>
            </div>
        </dialog>
    }
}

// ── тосты ─────────────────────────────────────────────────────────────────

/// Сообщение снизу справа. У обратимого действия здесь же «Отменить» —
/// подтверждать заранее незачем.
#[derive(Clone)]
pub struct Toast {
    pub id: u32,
    pub text: String,
    /// Кнопка тоста: подпись и действие («Отменить», «Войти»).
    pub action: Option<(&'static str, Callback<()>)>,
    /// Под курсором или в фокусе — не гаснет, пока там (WCAG 2.2.1).
    pub held: bool,
    /// Номер срока: повтор того же тоста продлевает срок, и таймер
    /// прежнего срока, сверив номер, тост не снимает.
    pub term: u32,
}

/// Очередь тостов, одна на приложение.
#[derive(Clone, Copy)]
pub struct Toasts {
    items: RwSignal<Vec<Toast>>,
    /// Уходящие: узел ещё на месте, пока идёт уход (A1, `docs/ux/`).
    leaving: RwSignal<Vec<u32>>,
    next: RwSignal<u32>,
    /// Открыть вход — для отказа «нужен вход» (`Toasts::failure`).
    sign_in: Callback<()>,
}

/// Сколько живёт тост: прочесть и передумать. С кнопкой — дольше: её ещё
/// надо найти и нажать, в том числе с клавиатуры.
const TOAST_SECONDS: u64 = 6;
const TOAST_ACTION_SECONDS: u64 = 10;
/// Уход тоста — `--dur-exit-fade` (DESIGN.md, «Движение»): узел снимается,
/// когда переход прозрачности кончился.
const TOAST_EXIT_MS: u64 = 140;

impl Toasts {
    pub fn new(sign_in: Callback<()>) -> Self {
        Self {
            items: RwSignal::new(Vec::new()),
            leaving: RwSignal::new(Vec::new()),
            next: RwSignal::new(0),
            sign_in,
        }
    }

    pub fn show(&self, text: impl Into<String>, undo: Option<Callback<()>>) {
        self.push(text.into(), undo.map(|undo| ("Отменить", undo)));
    }

    /// Тост с кнопкой: подпись — глагол того, что она сделает.
    pub fn show_action(&self, text: impl Into<String>, label: &'static str, action: Callback<()>) {
        self.push(text.into(), Some((label, action)));
    }

    /// Действие только для вошедших: вместо оптимистичного шага с откатом —
    /// сразу объяснение и «Войти». Иначе звезда загоралась и гасла через
    /// секунду с тостом без выхода на вход.
    pub fn need_sign_in(&self, text: impl Into<String>) {
        self.show_action(text, "Войти", self.sign_in);
    }

    /// Отказ ядра: человеческой фразой, а «нужен вход» — с кнопкой «Войти»,
    /// а не тупиком. `prefix` — что не вышло («Оценка не поставилась»).
    pub fn failure(&self, prefix: &str, error: &crate::bridge::Failure) {
        crate::bridge::log(
            "warn",
            &format!("{prefix}: {} ({})", error.message, error.kind),
        );
        if error.kind == "not_signed_in" {
            self.show_action(
                format!("{prefix}: нужен вход в аккаунт"),
                "Войти",
                self.sign_in,
            );
        } else {
            self.show(format!("{prefix}. {}", error.human()), None);
        }
    }

    fn push(&self, text: String, action: Option<(&'static str, Callback<()>)>) {
        let seconds = if action.is_some() {
            TOAST_ACTION_SECONDS
        } else {
            TOAST_SECONDS
        };
        // Тот же текст с той же кнопкой уже показан — стопкой не кладём,
        // а продлеваем показанный: «Соединение восстановлено» выходило
        // трижды подряд (`docs/archive/UX-PASS-2.md`, 1.3).
        let label = action.as_ref().map(|(label, _)| *label);
        // Уходящий тост не продлеваем: он уже гаснет, новый встанет рядом.
        let gone = self.leaving.get_untracked();
        let shown = self.items.try_update(|items| {
            items
                .iter_mut()
                .find(|toast| {
                    toast.text == text
                        && toast.action.as_ref().map(|(label, _)| *label) == label
                        && !gone.contains(&toast.id)
                })
                .map(|toast| {
                    toast.term += 1;
                    (toast.id, toast.term)
                })
        });
        if let Some(Some((id, term))) = shown {
            self.expire(id, term, std::time::Duration::from_secs(seconds));
            return;
        }
        let id = self.next.get_untracked() + 1;
        self.next.set(id);
        self.items.update(|items| {
            items.push(Toast {
                id,
                text,
                action,
                held: false,
                term: 0,
            })
        });
        self.expire(id, 0, std::time::Duration::from_secs(seconds));
    }

    /// По сроку тост уходит (`dismiss`): вход снизу с прозрачностью, уход —
    /// прозрачностью вниз на 4 px (DESIGN.md, «Тост и тултип»). Пока тост
    /// под курсором или в фокусе, срок откладывается.
    fn expire(&self, id: u32, term: u32, after: std::time::Duration) {
        let toasts = *self;
        set_timeout(
            move || {
                // Срок продлён повтором — этот таймер уже не его.
                let (current, held) = toasts.items.with_untracked(|list| {
                    list.iter()
                        .find(|toast| toast.id == id)
                        .map_or((false, false), |toast| (toast.term == term, toast.held))
                });
                if !current {
                    return;
                }
                if held {
                    toasts.expire(id, term, std::time::Duration::from_secs(2));
                    return;
                }
                toasts.dismiss(id);
            },
            after,
        );
    }

    fn hold(&self, id: u32, held: bool) {
        self.items.update(|list| {
            if let Some(toast) = list.iter_mut().find(|toast| toast.id == id) {
                toast.held = held;
            }
        });
    }

    /// Снять тост: сначала метка ухода — каскад ведёт переход, — потом узел.
    /// Раньше узел снимался сразу, и тост пропадал скачком (A1, `docs/ux/`).
    pub fn dismiss(&self, id: u32) {
        if self.leaving.with_untracked(|gone| gone.contains(&id)) {
            return;
        }
        self.leaving.update(|gone| gone.push(id));
        let toasts = *self;
        set_timeout(
            move || {
                let _ = toasts
                    .items
                    .try_update(|items| items.retain(|toast| toast.id != id));
                let _ = toasts
                    .leaving
                    .try_update(|gone| gone.retain(|left| *left != id));
            },
            std::time::Duration::from_millis(TOAST_EXIT_MS),
        );
    }
}

#[component]
pub fn ToastHost() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    view! {
        <div class="toast-host" role="status" aria-live="polite">
            <For
                each=move || toasts.items.get()
                key=|toast| toast.id
                children=move |toast| {
                    let id = toast.id;
                    view! {
                        <div
                            class="toast"
                            data-leaving=move || toasts.leaving.get().contains(&id).then_some("")
                            on:pointerenter=move |_| toasts.hold(id, true)
                            on:pointerleave=move |_| toasts.hold(id, false)
                            on:focusin=move |_| toasts.hold(id, true)
                            on:focusout=move |_| toasts.hold(id, false)
                        >
                            <span>{toast.text}</span>
                            {toast
                                .action
                                .map(|(label, action)| {
                                    view! {
                                        <button
                                            class="btn btn--ghost btn--text"
                                            type="button"
                                            on:click=move |_| {
                                                action.run(());
                                                toasts.dismiss(id);
                                            }
                                        >
                                            {label}
                                        </button>
                                    }
                                })}
                        </div>
                    }
                }
            />
        </div>
    }
}

// ── шапка блока ───────────────────────────────────────────────────────────

/// Шапка блока: заголовок, необязательный подзаголовок и переход к полному
/// списку.
///
/// Один компонент на все блоки, как `item_common_section_header` в
/// оригинале: там у каждой полки есть «Показать все», и без него полка —
/// тупик, в котором видно пять карточек, а дальше некуда.
///
/// Линии между блоками нет (DESIGN.md, «Layout»): блоки разделяет
/// расстояние `space-6`.
#[component]
pub fn SectionHeader(
    #[prop(into)] title: String,
    /// Подзаголовок вторичным цветом: «На основе ваших оценок».
    #[prop(optional, into)]
    subtitle: Option<String>,
    /// Подпись перехода. Без `on_action` не показывается: кнопка, которая
    /// никуда не ведёт, хуже её отсутствия.
    #[prop(optional, into)]
    action: Option<String>,
    #[prop(optional)] on_action: Option<Callback<()>>,
    /// Свой класс рядом с `section-head` — когда шапке нужна своя правка
    /// каскадом. Обёрткой нельзя: шапка обязана оставаться прямым ребёнком
    /// блока.
    #[prop(optional)]
    class: &'static str,
    /// Действие словами — текстовой кнопкой. Для того, что раскрывает блок
    /// на месте («Показать все» ↔ «Свернуть»): стрелка «›» обещает переход,
    /// а состояние раскрытия без слова не видно.
    #[prop(optional)]
    text_action: bool,
) -> impl IntoView {
    view! {
        <div class=format!("section-head {class}").trim_end().to_string()>
            <div class="section-head-text">
                <h2 class="section-title">{title}</h2>
                {subtitle
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| view! { <p class="section-subtitle">{text}</p> })}
            </div>
            {action
                .zip(on_action)
                .map(|(label, callback)| {
                    if text_action {
                        return view! {
                            <button
                                class="section-action section-action--text"
                                type="button"
                                on:click=move |_| callback.run(())
                            >
                                {label}
                            </button>
                        }
                            .into_any();
                    }
                    // Раздел открывается целиком — кнопка-значок со
                    // стрелкой, а не слова (DESIGN.md, «Заголовок раздела»).
                    // Слова остаются именем кнопки (скрытый текст) и
                    // подсказкой.
                    view! {
                        <button
                            class="section-action"
                            type="button"
                            title=label.clone()
                            on:click=move |_| callback.run(())
                        >
                            <span class="sr-only">{label.clone()}</span>
                            <Icon name="caret-right" size=IconSize::Lg />
                        </button>
                    }
                        .into_any()
                })}
        </div>
    }
}

// ── значки-бейджи ───────────────────────────────────────────────────────────

/// Микро-бейдж: 10 px, для компактной метки качества или типа.
///
/// Нейтральный по умолчанию. Тоны: `invert`, `new`, `mute`, `quality`.
/// Универсальный компонент — используется и на карточке, и на странице релиза.
#[component]
pub fn Micro(
    #[prop(into)] label: String,
    /// `invert`, `new`, `mute`, `quality`. Пусто — спокойный вариант.
    #[prop(default = "")]
    tone: &'static str,
) -> impl IntoView {
    let class = if tone.is_empty() {
        "microbadge".to_string()
    } else {
        format!("microbadge microbadge--{tone}")
    };
    view! { <span class=class>{label}</span> }
}

// ── подсказки ─────────────────────────────────────────────────────────────

/// Сворачиваемый текст: четыре строки и «Подробнее».
///
/// Четыре строки, последняя затухает маской, раскрытие — высотой за
/// `--dur-size` (DESIGN.md, «Движение»): длинный синопсис иначе уводит
/// серии на два экрана вниз. Кнопка появляется, только если текст
/// действительно обрезан: сравниваем `scrollHeight` с `clientHeight` уже
/// отрисованного абзаца. Высоту раскрытого абзаца каскад берёт из
/// `--description-full` — переход высоты нужен числом, а не `none`.
///
/// Замер откладываем микрозадачей, а не `requestAnimationFrame`: у перекрытого
/// окна кадры не идут, а самопроверка гоняет приложение именно так (CLAUDE.md).
///
/// Состояние раскрытия живёт с экраном: экраны не размонтируются (ADR-011).
///
/// `prefix` — префикс CSS-классов: `"release"` даст `.release-about`,
/// `.release-description`, `.release-unfold`; `"collection"` — свои.
#[component]
pub fn CollapsibleText(
    text: Signal<String>,
    /// Префикс для CSS-классов: `"release"` или `"collection"`.
    #[prop(into)]
    prefix: String,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::P>::new();
    let open = RwSignal::new(false);
    let clipped = RwSignal::new(false);

    // Полная высота абзаца — цель перехода при раскрытии. Обновляется и у
    // раскрытого: ширина окна меняет число строк, и прежняя высота резала бы
    // текст снизу.
    let remember_height = move || {
        if let Some(Some(paragraph)) = node.try_get_untracked() {
            let _ = web_sys::HtmlElement::style(&paragraph).set_property(
                "--description-full",
                &format!("{}px", paragraph.scroll_height()),
            );
        }
    };

    // Мерить обрезку имеет смысл только у свёрнутого: у раскрытого
    // `scrollHeight` равен `clientHeight`, и замер погасил бы саму кнопку
    // «Свернуть».
    let measure = move || {
        remember_height();
        if open.try_get_untracked() != Some(false) {
            return;
        }
        let Some(Some(paragraph)) = node.try_get_untracked() else {
            return;
        };
        // Предел — четыре строки из `line-height`, а не `clientHeight`:
        // `max-height` идёт переходом, и при смене кегля (граница телефонной
        // шкалы) `clientHeight` в этот момент — промежуточное значение. Так
        // «Подробнее» появлялась у текста, который помещается целиком.
        let line = web_sys::window()
            .and_then(|window| window.get_computed_style(&paragraph).ok().flatten())
            .and_then(|style| style.get_property_value("line-height").ok())
            .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok());
        let limit = match line {
            Some(line) => (line * 4.0).round() as i32,
            None => paragraph.client_height(),
        };
        let _ = clipped.try_set(paragraph.scroll_height() > limit + 1);
    };

    // Текст приезжает ответом сети, и до него мерить нечего.
    Effect::new(move |_| {
        text.track();
        queue_microtask(measure);
    });

    // Ширина решает, сколько строк занимает текст, а значит и то, обрезан ли
    // он вовсе. Следим за самим абзацем, а не за окном: последнее `resize`
    // окна приходит раньше, чем абзац получает окончательную ширину (и кегль
    // телефонной шкалы), и замер по нему оставлял текст обрезанным без
    // «Подробнее». Снимаем при уходе.
    Effect::new(move |_| {
        let Some(paragraph) = node.get() else {
            return;
        };
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            if node.try_get_untracked().flatten().is_none() {
                observer.disconnect();
                return;
            }
            measure();
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&paragraph);
            on_cleanup(move || observer.disconnect());
        }
        callback.forget();
    });

    let about_class = format!("{prefix}-about");
    let text_class = format!("{prefix}-description");
    let open_class = format!("{prefix}-description--open");
    // Обрезан и свёрнут — последняя строка затухает маской. У текста, что
    // помещается целиком, маски нет: иначе гасла бы его настоящая
    // последняя строка.
    let clipped_class = format!("{prefix}-description--clipped");
    let unfold_class = format!("{prefix}-unfold");

    view! {
        <div class=about_class>
            <p
                class=move || {
                    if open.get() {
                        format!("{text_class} {open_class}")
                    } else if clipped.get() {
                        format!("{text_class} {clipped_class}")
                    } else {
                        text_class.clone()
                    }
                }
                node_ref=node
            >
                {move || text.get()}
            </p>
            <Show when=move || clipped.get()>
                <button
                    class=["btn btn--ghost", unfold_class.as_str()].join(" ")
                    type="button"
                    aria-expanded=move || if open.get() { "true" } else { "false" }
                    on:click=move |_| {
                        // Обрезку здесь не перемеряем: кнопка есть, только
                        // когда текст обрезан, а при сворачивании абзац ещё
                        // `--dur-size` высокий, и замер погасил бы кнопку.
                        remember_height();
                        open.update(|value| *value = !*value);
                    }
                >
                    {move || if open.get() { "Свернуть" } else { "Подробнее" }}
                </button>
            </Show>
        </div>
    }
}

// ── подсказки (закрываемые) ────────────────────────────────────────────────

/// Закрываемая подсказка про предметную область.
///
/// Отвечает на вопрос, который задают в первую неделю: почему в расписании
/// стоит серия, которой нет в переводе; что такое «Моя вкладка». В оригинале
/// это `item_*_hint` — карточка на своей подложке, третичным цветом, с
/// крестиком. Закрытие запоминается в настройках ядра: прочитавшему
/// объяснение оно больше не нужно ни сегодня, ни после перезапуска.
///
/// До ответа ядра подсказка не показывается вовсе: мелькнуть и исчезнуть
/// хуже, чем появиться на полсекунды позже.
#[component]
pub fn Hint(
    /// Короткий ключ, под которым ядро помнит закрытие: `schedule`, `my-tab`.
    #[prop(into)]
    id: String,
    #[prop(into)] text: String,
) -> impl IntoView {
    let shown = RwSignal::new(false);
    let key = StoredValue::new(id);

    Effect::new(move |previous: Option<()>| {
        if previous.is_some() {
            return;
        }
        leptos::task::spawn_local(async move {
            let Ok(settings) = crate::bridge::settings().await else {
                return;
            };
            let Some(closed) =
                key.try_with_value(|key| settings.dismissed_hints.iter().any(|k| k == key))
            else {
                return;
            };
            // После `await` — только `try_set`: экран мог уйти вместе со
            // своими сигналами, пока ответ шёл (CLAUDE.md).
            let _ = shown.try_set(!closed);
        });
    });

    let close = move |_| {
        shown.set(false);
        let key = key.get_value();
        leptos::task::spawn_local(async move {
            let _ = crate::bridge::set_hint_dismissed(&key, true).await;
        });
    };

    view! {
        <Show when=move || shown.get()>
            // DESIGN.md, «Состояния списка»: `surface-card`, значок `info`
            // 20 `text-muted`, текст `meta` `text-secondary`, «✕» —
            // кнопка-значок.
            <aside class="hint-card" data-hint=key.get_value()>
                <Icon name="info" size=IconSize::Lg />
                <p class="hint-text">{text.clone()}</p>
                <button
                    class="hint-close"
                    type="button"
                    aria-label="Закрыть подсказку"
                    on:click=close
                >
                    <Icon name="x" size=IconSize::Lg />
                </button>
            </aside>
        </Show>
    }
}

// ── просьбы между экранами ────────────────────────────────────────────────

/// Просьба открыть другой раздел в заданном состоянии.
///
/// «Показать все» в профиле ведёт в «Списки» на вкладку «История», а
/// «Искать во всём каталоге» — в «Поиск» с тем же запросом. Экраны не
/// размонтируются (ADR-011) и друг о друге не знают, поэтому просьба идёт
/// шиной — той же природы, что `shell::Mutations`.
///
/// Номер просьбы обязателен: одна и та же вкладка, попрошенная дважды,
/// обязана сработать дважды.
type Request = ArcRwSignal<Option<(String, u32)>>;

thread_local! {
    static LISTS_TAB: Request = ArcRwSignal::new(None);
    static SEARCH_QUERY: Request = ArcRwSignal::new(None);
    static LIST_SEARCH: Request = ArcRwSignal::new(None);
    static COLLECTION_SEARCH: Request = ArcRwSignal::new(None);
    static PEOPLE_SEARCH: Request = ArcRwSignal::new(None);
}

fn ask(signal: &Request, value: &str) {
    let ticket = signal.get_untracked().map_or(0, |(_, n)| n) + 1;
    signal.set(Some((value.to_string(), ticket)));
}

/// Просит раздел «Списки» открыться на вкладке `tab`.
pub fn ask_lists_tab(tab: &str) {
    LISTS_TAB.with(|signal| ask(signal, tab));
}

/// Сигнал просьбы для раздела «Списки».
pub fn lists_tab_request() -> Request {
    LISTS_TAB.with(Clone::clone)
}

/// Просит раздел «Поиск» искать `query`.
pub fn ask_search(query: &str) {
    SEARCH_QUERY.with(|signal| ask(signal, query));
}

/// Сигнал просьбы для раздела «Поиск».
pub fn search_request() -> Request {
    SEARCH_QUERY.with(Clone::clone)
}

thread_local! {
    static SEARCH_TYPED: Request = ArcRwSignal::new(None);
    static SEARCH_ENTERED: Request = ArcRwSignal::new(None);
    static SEARCH_TEXT: ArcRwSignal<String> = ArcRwSignal::new(String::new());
}

/// Набранное в поле поиска верхней строки (десктоп): на экране «Поиск»
/// запрос набирают в пилюле шапки (DESIGN.md версии 2, «Поиск»), а запрос,
/// задержку и выдачу держит сам экран — отсюда шина. Запрос уходит с
/// задержкой, как из поля самого экрана.
pub fn type_search(query: &str) {
    SEARCH_TYPED.with(|signal| ask(signal, query));
}

/// Сигнал набранного в шапке для раздела «Поиск».
pub fn search_typed_request() -> Request {
    SEARCH_TYPED.with(Clone::clone)
}

/// Enter в поле шапки: искать сразу и запомнить запрос.
pub fn enter_search(query: &str) {
    SEARCH_ENTERED.with(|signal| ask(signal, query));
}

/// Сигнал Enter из шапки для раздела «Поиск».
pub fn search_entered_request() -> Request {
    SEARCH_ENTERED.with(Clone::clone)
}

/// Текущий запрос экрана «Поиск» — его показывает поле шапки: запрос
/// меняет не только оно (история, «Искать во всём каталоге»).
pub fn search_text() -> ArcRwSignal<String> {
    SEARCH_TEXT.with(Clone::clone)
}

/// Просит раздел «Списки» отобрать показанный список по `query`.
///
/// Пилюля в шапке ищет там, где стоишь (так устроен оригинал,
/// `fragment_tabs`), а раздел про шапку ничего не знает — отсюда шина.
/// Пустая строка снимает отбор.
pub fn ask_list_search(query: &str) {
    LIST_SEARCH.with(|signal| ask(signal, query));
}

/// Сигнал поиска по показанному списку.
pub fn list_search_request() -> Request {
    LIST_SEARCH.with(Clone::clone)
}

/// Вид выдачи «Списков»: `grid` — сетка постеров, `list` — строки
/// с описанием.
///
/// Подписи для переключателя в настройках. В самой выдаче они не видны:
/// там вид один на все вкладки, и называть его нечем.
pub const LISTS_VIEWS: [(&str, &str); 2] = [("grid", "Сетка"), ("list", "Строки")];

thread_local! {
    static LISTS_VIEW: ArcRwSignal<String> = ArcRwSignal::new(String::from("grid"));
}

/// Общий сигнал вида выдачи «Списков».
///
/// Переключатель живёт в ряду управления «Списков» (решение 2026-11-10;
/// раньше — в настройках). Сигнал общий на фронт: экраны не размонтируются
/// (ADR-011), и раздел перерисовывается сразу. Перезапуск переживает не он,
/// а настройки ядра (`ListsSettings::view`).
pub fn lists_view() -> ArcRwSignal<String> {
    LISTS_VIEW.with(Clone::clone)
}

/// Просит раздел «Коллекции» показать найденное по `query`.
pub fn ask_collection_search(query: &str) {
    COLLECTION_SEARCH.with(|signal| ask(signal, query));
}

/// Сигнал поиска коллекций.
pub fn collection_search_request() -> Request {
    COLLECTION_SEARCH.with(Clone::clone)
}

/// Просит раздел «Профиль» показать найденных людей по `query`.
///
/// Та же шина, что у списков и коллекций: пилюля в шапке ищет там, где
/// стоишь, а раздел про шапку ничего не знает. Пустая строка возвращает
/// свой профиль.
pub fn ask_people_search(query: &str) {
    PEOPLE_SEARCH.with(|signal| ask(signal, query));
}

/// Сигнал поиска людей.
pub fn people_search_request() -> Request {
    PEOPLE_SEARCH.with(Clone::clone)
}

// ── состояния ─────────────────────────────────────────────────────────────

/// Пустота объясняется, а не показывается: значок, фраза и одно действие,
/// ведущее туда, где не пусто.
///
/// Действие здесь всегда одно, и оно главное на экране — поэтому кнопка
/// `primary`, а не `secondary` (`primary-action`, ревью Н11): «Войти» или
/// «В каталог» под пустотой — единственное, что с ней можно сделать.
#[component]
pub fn EmptyState(
    #[prop(into)] title: String,
    #[prop(into)] hint: String,
    #[prop(optional, into)] action: Option<String>,
    #[prop(optional)] on_action: Option<Callback<()>>,
    /// Значок того, что здесь будет (раздел, список); по умолчанию ⓘ.
    #[prop(optional, into)]
    icon: Option<String>,
    /// Пустота внутри блока (комментарии, вкладка, полка), а не на месте
    /// экрана: та же форма на ступень мельче и без отступа сверху.
    #[prop(optional)]
    compact: bool,
) -> impl IntoView {
    // DESIGN.md, «Состояния списка»: той же семьи, что приглашение войти —
    // по центру места, значок в круге, заголовок, одна фраза, одно
    // действие. Круг нейтральный: пустота — не призыв, акцент у кнопки.
    let icon = icon.unwrap_or_else(|| "info".to_string());
    view! {
        <div class="state state--empty" class:state--compact=compact use:arrive_on_mount>
            <span class="state-badge" aria-hidden="true">
                <Icon name=icon size=IconSize::Lg />
            </span>
            <h3 class="state-title">{title}</h3>
            <p class="muted state-hint">{hint}</p>
            {action
                .zip(on_action)
                .map(|(label, callback)| {
                    view! {
                        <button
                            class="btn btn--primary"
                            type="button"
                            data-empty-action=""
                            on:click=move |_| callback.run(())
                        >
                            {label}
                        </button>
                    }
                })}
        </div>
    }
}

/// Приглашение войти — на месте личного раздела без входа.
///
/// Это не пустота и не ошибка, а первый кадр раздела у нового человека
/// (ревью фазы 9, `docs/ux/`): серая плашка «Нужен вход» в углу пустого
/// экрана говорила «здесь ничего нет». Поэтому — по центру, значок
/// раздела в круге, заголовок о том, что здесь будет, одна фраза зачем, и
/// два пути: войти или завести аккаунт.
#[component]
pub fn SignInInvite(
    /// Значок раздела — тот же, что в навигации.
    #[prop(into)]
    icon: String,
    #[prop(into)] title: String,
    #[prop(into)] hint: String,
) -> impl IntoView {
    let nav = expect_context::<crate::nav::Nav>();
    view! {
        <div class="invite" data-sign-in-invite="" use:arrive_on_mount>
            <span class="invite-badge" aria-hidden="true">
                <Icon name=icon size=IconSize::Lg />
            </span>
            <h3 class="state-title invite-title">{title}</h3>
            <p class="invite-hint">{hint}</p>
            <div class="invite-actions">
                // «Войти» — главная кнопка экрана (56, `btn--lg`), «Создать
                // аккаунт» — текстовая под ней (макет `all.html`, ряд 5).
                <button
                    class="btn btn--primary btn--lg"
                    type="button"
                    data-empty-action=""
                    on:click=move |_| crate::settings::open_sign_in(nav)
                >
                    "Войти"
                </button>
                <button
                    class="btn btn--ghost btn--text"
                    type="button"
                    on:click=move |_| crate::settings::open_sign_up(nav)
                >
                    "Создать аккаунт"
                </button>
            </div>
        </div>
    }
}

/// Ошибка не бывает тупиком: рядом всегда «Повторить».
///
/// Плашка по DESIGN.md («Состояния списка»): значок и заголовок, под ними
/// фраза от `Failure::human` — что случилось и выход, без технического
/// текста. Значок рисуется размером `lg` правилом `.state--error`.
///
/// **Ошибка заменяет пустоту, а не стоит рядом:** экран, показавший эту
/// плашку, не рисует `EmptyState` того же списка — пустой список при
/// отказе значит «не знаем», а не «ничего нет».
#[component]
pub fn ErrorState(
    /// Фраза `Failure::human`: сигналом — экран меняет её, не пересоздавая
    /// плашку.
    #[prop(into)]
    message: Signal<String>,
    /// Заголовок плашки; по умолчанию — общий «Не удалось загрузить».
    #[prop(optional, into)]
    title: Option<Signal<String>>,
    on_retry: Callback<()>,
) -> impl IntoView {
    let title = title.unwrap_or_else(|| Signal::stored("Не удалось загрузить".to_string()));
    view! {
        <div class="state state--error" role="alert" use:arrive_on_mount>
            <div class="row state-head">
                <Icon name="warning" size=IconSize::Lg />
                <h3 class="state-title">{title}</h3>
            </div>
            <p class="state-text">{message}</p>
            // Primary, а не danger и не secondary: на красной подложке
            // приглушённая кнопка теряет форму (DESIGN.md, «Состояния
            // списка»).
            <button class="btn btn--primary" type="button" on:click=move |_| on_retry.run(())>
                "Повторить"
            </button>
        </div>
    }
}

/// Заглушки на время загрузки: той же формы, что содержимое, иначе оно
/// прыгает при появлении.
/// Карточка релиза в сетке.
///
/// Одна на каталог, списки и коллекции: иначе постер, оценка и якорь
/// прокрутки разъедутся между экранами, а самопроверка ищет их по классам.
#[component]
pub fn ReleaseCard(
    release: crate::bridge::Release,
    on_open: Callback<crate::bridge::Release>,
    /// Выделена ли карточка в режиме выделения. `None` — режима нет.
    #[prop(optional, into)]
    selected: Option<Signal<bool>>,
    /// Показывать ли пилюлю списка поверх постера. В разделе «Списки» она
    /// выключена: там список задаёт сама вкладка, и подпись на каждой
    /// карточке повторяла бы её.
    #[prop(default = true)]
    show_status: bool,
    /// Комментариев за сутки — для полки «Обсуждают»: строка сведений тогда
    /// говорит, почему релиз в блоке («151 за день» со значком), а не число
    /// серий и оценку. Нуля не показываем — остаются обычные сведения.
    #[prop(optional)]
    discussed: Option<i64>,
) -> impl IntoView {
    let proxy = expect_context::<crate::bridge::ProxyBase>().0;
    let discussed = discussed.filter(|count| *count > 0);
    let card = release.clone();
    let title = release.title();
    let letter = release.letter();
    let image = release.image.clone();
    let episodes = episodes_line(release.episodes_released, release.episodes_total);
    let grade = release.grade;

    // Список и избранное карточка держит сигналами жеста: их же меняет
    // шторка, их же будит шина (`action_sheet::Gesture`). Пилюлю списка
    // в «Списках» не рисуем — там и шину переноса слушать незачем.
    let gesture = crate::action_sheet::Gesture::new(&release, show_status);
    let list = gesture.list;
    let favorite = gesture.favorite;
    // Доля недосмотренной серии — из общего снимка (`shell::Watching`).
    // Контекста нет только в изолированных местах — тогда и полоски нет.
    let watching = use_context::<crate::shell::Watching>();
    let release_id = release.id;
    let watched = Memo::new(move |_| {
        watching.and_then(|watching| watching.0.with(|map| map.get(&release_id).copied()))
    });

    // Действия по наведению (DESIGN.md, «Карточка релиза»): «В список» и
    // «Ещё» в левом верхнем углу постера. Карточка — `<button>`, и кнопку в
    // кнопку не вложить: они стоят соседями в обёртке `.card-wrap`. С
    // клавиатуры меню по-прежнему открывает клавиша контекстного меню, отсюда
    // `tabindex="-1"`. В режиме выделения их нет.
    let hover_actions = selected.is_none();
    let corner = |event: &web_sys::MouseEvent| -> (f64, f64) {
        event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .map(|button| {
                let box_ = button.get_bounding_client_rect();
                (box_.left(), box_.bottom())
            })
            .unwrap_or((f64::from(event.client_x()), f64::from(event.client_y())))
    };
    let in_list = Signal::derive(move || list.with(|value| value.is_some()));

    view! {
        <span class="card-wrap">
        <button
            class="card"
            class:card--selected=move || selected.is_some_and(|selected| selected.get())
            type="button"
            data-anchor=release.id.to_string()
            aria-pressed=move || {
                selected.map(|selected| if selected.get() { "true" } else { "false" })
            }
            on:click=move |_| on_open.run(card.clone())
            use:release_actions=gesture
        >
            <span class="poster">
                // Пока адрес прокси не приехал, постер не запрашиваем вовсе:
                // прямая ссылка на CDN наружу уходить не должна (ADR-005),
                // да и мимо ресайза она весит вчетверо больше.
                {move || match (proxy.get(), image.clone()) {
                    (Some(base), Some(url)) => {
                        let base = Some(base);
                        let src = crate::bridge::image(&base, &url, 240);
                        // Ширину выбирает браузер по плотности экрана:
                        // карточка — около 184 логических на десктопе и треть
                        // ширины на телефоне.
                        let set = crate::bridge::image_set(&base, &url, &[240, 320, 480]);
                        view! {
                            <FadeImage src=src srcset=set sizes="(max-width: 719px) 36vw, 190px" />
                        }
                            .into_any()
                    }
                    _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                }}
                // Избранное — сердце в кружке на постере, а не вторая звезда в
                // строке (DESIGN.md, «Карточка релиза»): звезда там уже
                // означает оценку.
                <Show when=move || favorite.get()>
                    <span class="card-fav">
                        <Icon name="heart" filled=true size=IconSize::Xs />
                        <span class="sr-only">"В избранном"</span>
                    </span>
                </Show>
                // Полоса по нижнему краю постера, цветом кодирующая список.
                // Оттенки и место — из оригинала (`item_release_card.xml`),
                // форма и подпись наши: почему именно так, написано в
                // DESIGN.md рядом с замерами контраста.
                {move || {
                    if !show_status {
                        return None;
                    }
                    let current = list.get()?;
                    let (_, label) = LISTS.iter().find(|(id, _)| *id == current)?;
                    let class = format!("card-status card-status--{}", current.replace('_', "-"));
                    Some(view! { <span class=class>{*label}</span> })
                }}
                // Недосмотренное — полоса 2 px `accent-solid` по нижнему краю
                // постера, а при полосе списка — по её верхней кромке
                // (DESIGN.md, «Карточка релиза», `card-progress`).
                {move || {
                    watched
                        .get()
                        .map(|share| {
                            view! {
                                <span
                                    class="card-progress"
                                    class:card-progress--over-status=move || {
                                        show_status && list.with(|value| value.is_some())
                                    }
                                    aria-hidden="true"
                                    style=format!("--progress: {share:.1}%")
                                ></span>
                            }
                        })
                }}
            </span>
            <span class="card-title">{title}</span>
            // Строка метаданных — не больше двух фактов: число серий и
            // оценка (DESIGN.md, «Карточка релиза»). Категорию говорит
            // вкладка или фильтр, года нет — он не помогает решить, смотреть
            // ли. Строка одна: не влезло — второй факт (точка и оценка одним
            // блоком) уходит на скрытую вторую строку целиком, а не режется
            // многоточием посреди числа (`app.css`, зона DS7).
            <span class="card-meta">
                {match discussed {
                    Some(count) => view! {
                        <span class="card-facts">
                            <span class="card-discussed">
                                <Icon name="chat-circle" size=IconSize::Xs />
                                {format!("{} за день", grouped(count))}
                            </span>
                        </span>
                    }
                        .into_any(),
                    None => view! {
                        <span class="card-facts">
                    {episodes
                        .clone()
                        .map(|text| view! { <span class="card-episodes">{text}</span> })}
                    {(grade > 0.0)
                        .then(|| {
                            view! {
                                <span class="card-fact">
                                    {episodes
                                        .is_some()
                                        .then(|| {
                                            view! {
                                                <span class="card-dot" aria-hidden="true">
                                                    "·"
                                                </span>
                                            }
                                        })}
                                    <span class="grade">
                                        {short_grade(grade)}
                                        <Icon name="star" filled=true size=IconSize::Xs />
                                    </span>
                                </span>
                            }
                        })}
                </span>
                    }
                        .into_any(),
                }}
            </span>
        </button>
        {hover_actions.then(|| view! {
            <span class="card-actions">
                <button
                    class="card-action"
                    type="button"
                    tabindex="-1"
                    aria-label="В список"
                    title="В список"
                    on:click=move |event| {
                        event.stop_propagation();
                        let (x, y) = corner(&event);
                        gesture.open_lists_at(x, y);
                    }
                >
                    <Icon name="bookmark-simple" filled=in_list size=IconSize::Sm />
                </button>
                <button
                    class="card-action"
                    type="button"
                    tabindex="-1"
                    aria-label="Ещё"
                    title="Ещё"
                    on:click=move |event| {
                        event.stop_propagation();
                        let (x, y) = corner(&event);
                        gesture.open_menu_at(x, y);
                    }
                >
                    <Icon name="dots-three" size=IconSize::Sm />
                </button>
            </span>
        })}
        {gesture.sheet()}
        </span>
    }
}

// ── полка со стрелками ──────────────────────────────────────────────────

/// Горизонтальная полка со стрелками «‹ ›» (`docs/archive/UX-PASS-2.md`, этап 7).
///
/// Без тачпада полку листать нечем: колесо мыши ведёт вертикально. Стрелки
/// стоят **после** ряда соседями, у краёв по центру высоты медиа
/// (`--rail-media` по виду полки), видны только под мышью при наведении.
/// Стрелки у края, где листать некуда, нет в разметке вовсе. Состояние
/// краёв пересчитывается на прокрутке, на смене размера ряда и при
/// наведении — к этому моменту дети уже на месте.
#[component]
pub fn Rail(
    /// Имя для восстановления прокрутки (`data-keep-scroll`).
    #[prop(into)]
    keep: String,
    /// Вид полки: от него высота медиа, по центру которой стоят стрелки.
    #[prop(default = "cards")]
    kind: &'static str,
    children: Children,
) -> impl IntoView {
    let rail = NodeRef::<leptos::html::Div>::new();
    let back = RwSignal::new(false);
    let forward = RwSignal::new(false);
    let measure = move || {
        if let Some(Some(element)) = rail.try_get_untracked() {
            let left = element.scroll_left();
            let _ = back.try_set(left > 0);
            let _ = forward.try_set(left + element.client_width() < element.scroll_width() - 1);
        }
    };
    Effect::new(move |_| {
        let Some(element) = rail.get() else {
            return;
        };
        measure();
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            if rail.try_get_untracked().flatten().is_none() {
                observer.disconnect();
                return;
            }
            measure();
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&element);
            on_cleanup(move || observer.disconnect());
        }
        callback.forget();
    });
    // Шаг — ширина ряда без одной карточки: последняя видимая становится
    // первой, и глаз не теряет места.
    let step = move |direction: f64| {
        let Some(Some(element)) = rail.try_get_untracked() else {
            return;
        };
        let card = element
            .first_element_child()
            .map_or(0.0, |child| child.get_bounding_client_rect().width());
        let distance = (f64::from(element.client_width()) - card).max(card);
        let reduced = web_sys::window()
            .and_then(|window| {
                window
                    .match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|list| list.matches());
        let options = web_sys::ScrollToOptions::new();
        options.set_left(direction * distance);
        options.set_behavior(if reduced {
            web_sys::ScrollBehavior::Instant
        } else {
            web_sys::ScrollBehavior::Smooth
        });
        element.scroll_by_with_scroll_to_options(&options);
    };
    view! {
        <div class=format!("rail-wrap rail-wrap--{kind}") on:pointerenter=move |_| measure()>
            <div class="rail" data-keep-scroll=keep node_ref=rail on:scroll=move |_| measure()>
                {children()}
            </div>
            <Show when=move || back.get()>
                <button
                    class="rail-arrow rail-arrow--back"
                    type="button"
                    tabindex="-1"
                    aria-label="Листать назад"
                    title="Листать назад"
                    on:click=move |_| step(-1.0)
                >
                    <Icon name="caret-left" size=IconSize::Sm />
                </button>
            </Show>
            <Show when=move || forward.get()>
                <button
                    class="rail-arrow rail-arrow--forward"
                    type="button"
                    tabindex="-1"
                    aria-label="Листать вперёд"
                    title="Листать вперёд"
                    on:click=move |_| step(1.0)
                >
                    <Icon name="caret-right" size=IconSize::Sm />
                </button>
            </Show>
        </div>
    }
}

// ── сетка выдачи с окном ────────────────────────────────────────────────

/// С какого числа карточек сетка держит в разметке не всё, а окно.
///
/// Двенадцать страниц: в обычной работе окно не включается вовсе, а длинная
/// сессия перестаёт копить разметку. Рисование невидимых карточек и так
/// ничего не стоит (`content-visibility: auto`); копились узлы, постеры и
/// подписки на шину — каждая карточка будит себя на любое «в список», и
/// отклик линеен по их числу (CLAUDE.md).
const WINDOW_FROM: usize = 300;

/// Рядов в блоке — единице окна. Блок кратен числу колонок, поэтому ряды не
/// рвутся.
const BLOCK_ROWS: usize = 6;

/// Запас окна над и под видимым — в высотах экрана. Быстрая прокрутка не
/// успевает упереться в распорку раньше, чем окно сдвинется.
const WINDOW_MARGIN: f64 = 2.0;

/// Что сетка знает о своей раскладке.
#[derive(Default)]
struct GridLayout {
    columns: usize,
    /// Высота блока: от верха его первой карточки до верха первой карточки
    /// следующего, то есть вместе с зазором после последнего ряда.
    heights: Vec<f64>,
    /// Первая карточка выдачи: сменилась — выдача новая, мерки старые.
    first: Option<i64>,
    gap: f64,
}

/// Сетка карточек выдачи с догрузкой: каталог, списки, поиск, коллекция,
/// «Популярное», полка.
///
/// На длинной выдаче держит в разметке окно блоков вокруг видимого, а
/// ушедшие блоки заменяет распоркой во всю ширину ровно их высоты. Высоту
/// блок оставляет, пока он в разметке; вернулся — встаёт на то же место,
/// потому что ширина та же и раскладка та же. Прокрутка, догрузка и якорь
/// возврата (`data-anchor`) видят прежнюю геометрию. Число колонок сменилось
/// — мерки недействительны: окно сбрасывается, сетка мерит себя заново.
#[component]
pub fn ReleaseGrid<F, V>(
    /// Передавать сам сигнал выдачи (`items=releases`), а не
    /// `Signal::derive(move || releases.get())`: у производного сигнала и
    /// `track`, и `with_untracked` выполняют замыкание, то есть клонируют всю
    /// выдачу — на каждое событие прокрутки, у каждой смонтированной сетки.
    #[prop(into)]
    items: Signal<Vec<crate::bridge::Release>>,
    card: F,
) -> impl IntoView
where
    F: Fn(crate::bridge::Release) -> V + Clone + Send + Sync + 'static,
    V: IntoView + 'static,
{
    let grid = NodeRef::<leptos::html::Div>::new();
    // Окно в блоках: `[первый, последний)`. `None` — в разметке всё.
    let window = RwSignal::new(None::<(usize, usize)>);
    // Выдача длиннее порога: окно работает. Включается раньше первых
    // мерок — каскад снимает с карточек `content-visibility`, и меряется
    // настоящая высота, а не запасные 320 px карточки, которую браузер
    // ещё не рисовал. В окне `content-visibility` и не нужен: карточек
    // в разметке и так немного.
    let windowing = RwSignal::new(false);
    let layout = StoredValue::new(GridLayout::default());
    let metrics = use_context::<crate::screen::ScrollMetrics>();

    let block_len = move || layout.with_value(|layout| layout.columns.max(1) * BLOCK_ROWS);

    // Мерки: число колонок, зазор и высоты блоков, у которых в разметке есть
    // первая карточка. `false` — мерить нечего (экран скрыт) или мерки
    // сброшены, и окно надо снять.
    let measure = move || -> bool {
        let Some(node) = grid.get_untracked() else {
            return false;
        };
        let Some(style) =
            web_sys::window().and_then(|window| window.get_computed_style(&node).ok().flatten())
        else {
            return false;
        };
        let columns = style
            .get_property_value("grid-template-columns")
            .unwrap_or_default()
            .split_whitespace()
            .count();
        // Скрытый экран — `display: none`, колонок у него нет.
        if columns == 0 {
            return false;
        }
        let gap = style
            .get_property_value("row-gap")
            .ok()
            .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(0.0);
        let first = items.with_untracked(|items| items.first().map(|release| release.id));
        let fresh = layout.with_value(|layout| layout.columns != columns || layout.first != first);
        if fresh {
            layout.set_value(GridLayout {
                columns,
                heights: Vec::new(),
                first,
                gap,
            });
            if window.with_untracked(|value| value.is_some()) {
                window.set(None);
                return false;
            }
        }

        // Ячейка сетки — обёртка карточки (`.card-wrap`), у списков — ещё и
        // внутри `.card-slot` (`display: contents`). Меряем обёртку, а не
        // саму `.card`: обёртка позиционирована, и `offsetTop` карточки
        // считался бы от неё — всегда ноль. Распорки и шторка, открытая
        // рядом с карточкой, ячейками выдачи не считаются.
        let Ok(cells) = node.query_selector_all(":scope > :not(.grid-spacer):not(dialog)") else {
            return false;
        };
        let tops: Vec<(f64, f64)> = (0..cells.length())
            .filter_map(|index| cells.item(index))
            .filter_map(|cell| cell.dyn_into::<web_sys::Element>().ok())
            .filter_map(|cell| {
                if cell.class_list().contains("card-wrap") || cell.class_list().contains("card") {
                    Some(cell)
                } else {
                    cell.query_selector(".card-wrap, .card").ok().flatten()
                }
            })
            .filter_map(|card| card.dyn_into::<web_sys::HtmlElement>().ok())
            .map(|card| {
                let top = card.offset_top() as f64;
                (top, top + card.offset_height() as f64)
            })
            .collect();
        let size = columns * BLOCK_ROWS;
        let start = window.get_untracked().map_or(0, |(first, _)| first);
        let total = items.with_untracked(Vec::len);
        let blocks = total.div_ceil(size);
        layout.update_value(|layout| {
            layout.gap = gap;
            if layout.heights.len() < blocks {
                layout.heights.resize(blocks, 0.0);
            }
            layout.heights.truncate(blocks);
            for (block, slot) in layout
                .heights
                .iter_mut()
                .enumerate()
                .take(blocks)
                .skip(start)
            {
                let at = (block - start) * size;
                let Some(&(top, _)) = tops.get(at) else {
                    break;
                };
                let height = match tops.get(at + size) {
                    Some(&(next, _)) => next - top,
                    // Последний блок в разметке: до низа его последнего ряда
                    // и зазор — так же, как у остальных.
                    None => {
                        let last = (at + size).min(tops.len()) - 1;
                        let bottom = tops[at..=last]
                            .iter()
                            .map(|&(_, bottom)| bottom)
                            .fold(top, f64::max);
                        bottom - top + gap
                    }
                };
                if height > 0.0 {
                    *slot = height;
                }
            }
        });
        true
    };

    // Какое окно нужно сейчас: блоки, задевающие видимое с запасом.
    let place = move || {
        let total = items.with_untracked(Vec::len);
        if total < WINDOW_FROM {
            if window.with_untracked(|value| value.is_some()) {
                window.set(None);
            }
            if windowing.get_untracked() {
                windowing.set(false);
            }
            return;
        }
        if !windowing.get_untracked() {
            // Сначала каскад снимает `content-visibility`, мерки — потом:
            // атрибут встаёт в этом же обновлении, а место считаем в
            // следующей микрозадаче, когда он уже применён.
            windowing.set(true);
            return;
        }
        if !measure() {
            return;
        }
        let (Some(node), Some(crate::screen::ScrollMetrics(metrics))) =
            (grid.get_untracked(), metrics)
        else {
            return;
        };
        let (top, height, _) = metrics.get_untracked();
        let Some(screen) = node
            .closest(".screen")
            .ok()
            .flatten()
            .and_then(|screen| screen.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        // Верх сетки в координатах содержимого экрана.
        let origin = node.get_bounding_client_rect().top()
            - screen.get_bounding_client_rect().top()
            + screen.scroll_top() as f64;
        let from = top - origin - height * WINDOW_MARGIN;
        let to = top - origin + height * (1.0 + WINDOW_MARGIN);

        let wanted = layout.with_value(|layout| {
            let mut first = None;
            let mut last = layout.heights.len();
            let mut at = 0.0;
            for (block, &size) in layout.heights.iter().enumerate() {
                // Неизмеренный блок — свежая догрузка внизу: рисуем его и всё
                // после него, мерки появятся с первым же кадром.
                if size <= 0.0 {
                    first.get_or_insert(block);
                    break;
                }
                if at + size >= from && first.is_none() {
                    first = Some(block);
                }
                if at > to {
                    last = block;
                    break;
                }
                at += size;
            }
            let first = first.unwrap_or(0);
            (first, last.max(first + 1))
        });
        if window.get_untracked() != Some(wanted) {
            window.set(Some(wanted));
        }
    };

    // Прокрутка и догрузка двигают окно; новое окно — новые мерки.
    Effect::new(move |_| {
        if let Some(crate::screen::ScrollMetrics(metrics)) = metrics {
            metrics.track();
        }
        items.track();
        // Микрозадачей: раскладка новых карточек появляется после эффектов
        // того же обновления, а `rAF` у перекрытого окна не идёт (CLAUDE.md).
        queue_microtask(place);
    });
    Effect::new(move |_| {
        window.track();
        queue_microtask(move || {
            measure();
        });
    });
    // Окно включилось — место считаем уже без `content-visibility`.
    Effect::new(move |_| {
        if windowing.get() {
            queue_microtask(place);
        }
    });
    // Ширина окна меняет число колонок — мерки недействительны.
    let resized = window_event_listener(leptos::ev::resize, move |_| place());
    on_cleanup(move || resized.remove());

    let spacer = move |above: bool| {
        move || {
            let Some((first, last)) = window.get() else {
                return 0.0;
            };
            layout.with_value(|layout| {
                let blocks = if above {
                    &layout.heights[..first.min(layout.heights.len())]
                } else {
                    &layout.heights[last.min(layout.heights.len())..]
                };
                let sum: f64 = blocks.iter().sum();
                (sum - layout.gap).max(0.0)
            })
        }
    };
    let above = spacer(true);
    let below = spacer(false);
    let shown = move || {
        let window = window.get();
        // При окне клонируется только срез, а не вся выдача.
        items.with(|all| match window {
            None => all.clone(),
            Some((first, last)) => {
                let size = block_len();
                let start = (first * size).min(all.len());
                let end = (last * size).min(all.len());
                all[start..end].to_vec()
            }
        })
    };

    view! {
        <div
            class="grid"
            node_ref=grid
            data-window=move || windowing.get().then_some("on")
            use:arrive=Signal::derive(move || items.with(|items| !items.is_empty()))
        >
            <Show when=move || { above() > 0.0 }>
                <div class="grid-spacer" aria-hidden="true" style:height=move || format!("{:.1}px", above())></div>
            </Show>
            <For each=shown key=|release| release.id children=card.clone() />
            <Show when=move || { below() > 0.0 }>
                <div class="grid-spacer" aria-hidden="true" style:height=move || format!("{:.1}px", below())></div>
            </Show>
        </div>
    }
}

/// Догрузка списка — одна на всё приложение: «Показать ещё» по центру под
/// списком, кнопкой secondary по ширине подписи; пока страница едет — на
/// том же месте «Загрузка…» (высота блока не меняется, список не прыгает).
///
/// До 2026-11-22 каждая выдача рисовала догрузку сама: где-то кнопка
/// стояла слева в ряду, где-то тянулась во всю колонку, где-то под ней
/// был отступ кнопки «Сохранить». «Показать ещё» догружает на месте;
/// переход к полному списку — другое действие, «Показать все» в шапке
/// блока (`SectionHeader`, `.section-action`).
#[component]
pub fn LoadMore(
    /// Есть ли что догружать (и есть ли уже что-то в списке).
    #[prop(into)]
    more: Signal<bool>,
    #[prop(into)] loading: Signal<bool>,
    on_more: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move || loading.get() || more.get()>
            <div class="load-more">
                <Show
                    when=move || !loading.get()
                    fallback=|| view! { <p class="muted" role="status">"Загрузка…"</p> }
                >
                    <button class="btn btn--secondary" type="button" on:click=move |_| on_more.run(())>
                        "Показать ещё"
                    </button>
                </Show>
            </div>
        </Show>
    }
}

/// Картинка, которая проявляется, когда загрузилась (`--dur-image`), а не
/// выскакивает: на медленном CDN постеры возникали вразнобой.
///
/// Миг загрузки ловим `decode()` задачей, а не `on:load`: узел, снятый до
/// загрузки, уносит обработчик, а `load` всё равно приходил и стрелял в
/// освобождённое замыкание. Запись — `try_set`. Картинка, уже загруженная к
/// монтированию (кэш, возврат на экран), получает метку сразу — до первого
/// расчёта стиля, так что проявления у неё нет и она не мигает. Отказ
/// тоже снимает прозрачность: держать пустое место невидимым незачем.
/// Прозрачность до загрузки живёт только под `prefers-reduced-motion:
/// no-preference` — без движения картинка видна сразу и без скрипта.
#[component]
pub fn FadeImage(
    #[prop(into)] src: String,
    /// Набор ширин для `srcset`; `sizes` — вместе с ним.
    #[prop(optional, into)]
    srcset: Option<String>,
    #[prop(optional)] sizes: Option<&'static str>,
    /// `loading="lazy"`: всё, что может оказаться ниже края окна.
    #[prop(default = true)]
    lazy: bool,
    /// `fetchpriority="high"`: главная картинка экрана.
    #[prop(optional)]
    priority: bool,
) -> impl IntoView {
    let loaded = RwSignal::new(false);
    let node = NodeRef::<leptos::html::Img>::new();
    node.on_load(move |img| {
        if img.complete() && img.natural_width() > 0 {
            loaded.set(true);
            return;
        }
        let promise = img.decode();
        leptos::task::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
            let _ = loaded.try_set(true);
        });
    });
    view! {
        <img
            class="fade-image"
            node_ref=node
            src=src
            srcset=srcset
            sizes=sizes
            alt=""
            loading=lazy.then_some("lazy")
            decoding="async"
            fetchpriority=priority.then_some("high")
            data-loaded=move || loaded.get().then_some("")
        />
    }
}

thread_local! {
    /// Когда последний раз сняли заготовку (`performance.now()`).
    static SKELETON_GONE: std::cell::Cell<f64> = const { std::cell::Cell::new(f64::NEG_INFINITY) };
}

fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

/// Заготовку сняли — содержимое, пришедшее в тот же миг, проявится
/// (`arrive`). Ставится в каждую заготовку: `on_cleanup(skeleton_gone)`.
pub fn skeleton_gone() {
    SKELETON_GONE.with(|gone| gone.set(now_ms()));
}

/// Директива заготовки: снятая, она не исчезает, а растворяется на своём
/// месте, пока под ней проявляется то, что её сменило (кроссфейд). Копия
/// встаёт абсолютно в тот же экран — место уже занимает новое, и ждать
/// конца ухода, чтобы показать его, не нужно (choreograph, «уходящее сразу
/// перестаёт занимать место»).
pub fn skeleton(element: web_sys::Element, _: ()) {
    let element = StoredValue::new_local(element);
    on_cleanup(move || {
        skeleton_gone();
        if let Some(element) = element.try_get_value() {
            ghost(&element);
        }
    });
}

/// Копия снятой заготовки, растворяющаяся за `--dur-exit-fade`.
fn ghost(element: &web_sys::Element) {
    if crate::nav::reduced_motion() || !element.is_connected() {
        return;
    }
    let Ok(Some(screen)) = element.closest(".screen") else {
        return;
    };
    let Some(screen) = screen.dyn_ref::<web_sys::HtmlElement>().cloned() else {
        return;
    };
    let rect = element.get_bounding_client_rect();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let frame = screen.get_bounding_client_rect();
    let Ok(copy) = element.clone_node_with_deep(true) else {
        return;
    };
    let Ok(copy) = copy.dyn_into::<web_sys::HtmlElement>() else {
        return;
    };
    let _ = copy.class_list().add_1("skeleton-ghost");
    let style = copy.style();
    let _ = style.set_property(
        "left",
        &format!(
            "{}px",
            rect.left() - frame.left() + f64::from(screen.scroll_left())
        ),
    );
    let _ = style.set_property(
        "top",
        &format!(
            "{}px",
            rect.top() - frame.top() + f64::from(screen.scroll_top())
        ),
    );
    let _ = style.set_property("width", &format!("{}px", rect.width()));
    let _ = style.set_property("height", &format!("{}px", rect.height()));
    if screen.append_child(&copy).is_err() {
        return;
    }
    let frames = js_sys::Array::new();
    for opacity in [1.0, 0.0] {
        let frame = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&frame, &"opacity".into(), &opacity.into());
        frames.push(&frame);
    }
    let options = js_sys::Object::new();
    let duration = token_ms("--dur-exit-fade", 140.0);
    let _ = js_sys::Reflect::set(&options, &"duration".into(), &duration.into());
    let _ = js_sys::Reflect::set(
        &options,
        &"easing".into(),
        &token("--ease-exit")
            .unwrap_or_else(|| "ease-in".into())
            .into(),
    );
    let _ = js_sys::Reflect::set(&options, &"fill".into(), &"forwards".into());
    let animation = js_sys::Reflect::get(&copy, &"animate".into())
        .ok()
        .and_then(|animate| animate.dyn_into::<js_sys::Function>().ok())
        .and_then(|animate| animate.call2(&copy, &frames, &options).ok());
    let finished = animation
        .and_then(|animation| js_sys::Reflect::get(&animation, &"finished".into()).ok())
        .and_then(|finished| finished.dyn_into::<js_sys::Promise>().ok());
    // Убираем по концу анимации или по таймеру, что раньше: в перекрытом
    // окне WebKit не крутит кадры, `finished` не приходит, и копия
    // оставалась бы в экране навсегда — невидимой, но с `.skeleton` внутри
    // (так каталог «завис на скелетонах» в прогоне). Таймер зовёт `resolve`
    // самого обещания — замыкания Rust у него нет, и ронять нечего
    // (CLAUDE.md, «Замыкание, отданное в setTimeout»).
    let Some(finished) = finished else {
        copy.remove();
        return;
    };
    let deadline = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                &resolve,
                (duration + 200.0) as i32,
            );
        }
    });
    let either = js_sys::Promise::race(&js_sys::Array::of2(&finished, &deadline));
    leptos::task::spawn_local(async move {
        let _ = wasm_bindgen_futures::JsFuture::from(either).await;
        copy.remove();
    });
}

/// Окно, в котором появление содержимого считается сменой заготовки: оба
/// случаются в одном обновлении, а эффект директивы — следующей задачей.
const ARRIVAL_WINDOW_MS: f64 = 120.0;

/// Длительность из токена `app.css` (`200ms`) — одна правда с CSS.
fn token_ms(name: &str, fallback: f64) -> f64 {
    token(name)
        .and_then(|value| value.trim().trim_end_matches("ms").parse::<f64>().ok())
        .unwrap_or(fallback)
}

fn token(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let root = window.document()?.document_element()?;
    let value = window
        .get_computed_style(&root)
        .ok()??
        .get_property_value(name)
        .ok()?;
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

/// Проявить блок: `opacity` 0 → 1 за `--dur-fade` с кривой `--ease`, без
/// задержки — вместе с растворением заготовки (`ghost`), а не после него
/// (DESIGN.md, «Движение», «появление содержимого»).
/// Анимацией из скрипта, а не правилом CSS: правило перезапускалось бы
/// всякий раз, когда экран выходит из `display: none` (ADR-011), а эта
/// проигрывается один раз.
fn play_arrival(element: &web_sys::Element) {
    if crate::nav::reduced_motion() {
        return;
    }
    let frames = js_sys::Array::new();
    for opacity in [0.0, 1.0] {
        let frame = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&frame, &"opacity".into(), &opacity.into());
        frames.push(&frame);
    }
    let options = js_sys::Object::new();
    let set = |key: &str, value: wasm_bindgen::JsValue| {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value);
    };
    set("duration", token_ms("--dur-fade", 200.0).into());
    set(
        "easing",
        token("--ease").unwrap_or_else(|| "ease-out".into()).into(),
    );
    set("fill", "backwards".into());
    let Ok(animate) = js_sys::Reflect::get(element, &"animate".into()) else {
        return;
    };
    if let Some(animate) = animate.dyn_ref::<js_sys::Function>() {
        let _ = animate.call2(element, &frames, &options);
    }
}

/// Директива: блок проявляется, когда сменил заготовку — `shown` стал
/// истинным (или блок смонтирован с ним) в тот же миг, когда заготовку
/// сняли. Данные, бывшие под рукой (кэш, возврат на экран, догрузка
/// страницы), появляются сразу: заготовки перед ними не было.
pub fn arrive(element: web_sys::Element, shown: Signal<bool>) {
    let element = StoredValue::new_local(element);
    Effect::new(move |before: Option<bool>| {
        let now = shown.get();
        if now && before != Some(true) {
            queue_microtask(move || {
                let fresh = now_ms() - SKELETON_GONE.with(std::cell::Cell::get) < ARRIVAL_WINDOW_MS;
                if fresh && let Some(element) = element.try_get_value() {
                    play_arrival(&element);
                }
            });
        }
        now
    });
}

/// Блок проявляется, если смонтирован сразу после заготовки.
pub fn arrive_on_mount(element: web_sys::Element, _: ()) {
    arrive(element, Signal::stored(true));
}

/// Сколько колонок у сетки сейчас: число дорожек в вычисленном
/// `grid-template-columns`. Заготовка стоит в том же классе, что настоящая
/// сетка, и колонки ей раскладывает тот же каскад — пересчитывать их по
/// переменным не нужно, и разойтись с настоящими они не могут.
fn grid_columns(el: &web_sys::Element) -> Option<usize> {
    let style = web_sys::window()?.get_computed_style(el).ok()??;
    let tracks = style.get_property_value("grid-template-columns").ok()?;
    let n = tracks
        .split_whitespace()
        .filter(|track| track.ends_with("px"))
        .count();
    (n > 0).then_some(n)
}

/// Заготовка сетки: `rows` полных рядов в контейнере с классом настоящей
/// сетки. Колонки меряются по раскладке после монтирования; до замера —
/// `fallback` ячеек.
#[component]
fn SkeletonCells<F, V>(
    class: &'static str,
    #[prop(default = 2)] rows: usize,
    #[prop(default = 6)] fallback: usize,
    cell: F,
) -> impl IntoView
where
    F: Fn() -> V + Send + Sync + 'static,
    V: IntoView + 'static,
{
    let grid = NodeRef::<leptos::html::Div>::new();
    let ruler = NodeRef::<leptos::html::Div>::new();
    let count = RwSignal::new(fallback);
    // Колонки меняются вместе с шириной, а при монтировании раскладки может
    // ещё не быть (экран в `display: none`): одного замера мало — на 1100
    // выходило пять карточек в ряду и шестая одна во втором. Следим не за
    // сеткой, а за линейкой нулевой высоты над ней: высота сетки меняется
    // от числа ячеек, и наблюдатель за ней сам себя будил («ResizeObserver
    // loop completed»). Снимаем наблюдение при уходе.
    Effect::new(move |_| {
        let Some(ruler_el) = ruler.get() else {
            return;
        };
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            let Some(el) = grid.try_get_untracked().flatten() else {
                observer.disconnect();
                return;
            };
            if let Some(cols) = grid_columns(&el)
                && count.try_get_untracked() != Some(cols * rows)
            {
                let _ = count.try_set(cols * rows);
            }
        });
        // Замыкание живёт ровно столько, сколько наблюдатель: `forget()`
        // оставлял его в памяти wasm на каждый показ заготовки — а она
        // монтируется на каждый запрос поиска и смену вкладки. Сначала
        // отключаем наблюдателя, потом роняем замыкание (CLAUDE.md).
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&ruler_el);
            // `Closure` не `Send`, а `on_cleanup` его требует — держим в
            // локальном хранилище владельца и роняем после отключения.
            let kept = StoredValue::new_local(Some(callback));
            on_cleanup(move || {
                observer.disconnect();
                let _ = kept.try_update_value(|slot| slot.take());
            });
        }
    });
    view! {
        // Заготовка для глаз скрыта от читалки, а о загрузке ей говорит
        // соседняя строка состояния: иначе первая загрузка молчит.
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="skeleton-cells" aria-hidden="true" use:skeleton>
            <div class="skeleton-ruler" node_ref=ruler></div>
            <div class=class node_ref=grid>
                {move || (0..count.get()).map(|_| cell()).collect_view()}
            </div>
        </div>
    }
}

/// Ячейка-карточка: постер 2:3 и две строки подписи.
fn skeleton_card() -> impl IntoView {
    view! {
        <div class="skeleton-cell">
            <div class="skeleton skeleton-poster"></div>
            <div class="skeleton skeleton-line skeleton-card-title"></div>
            <div class="skeleton skeleton-line skeleton-card-meta"></div>
        </div>
    }
}

/// Сетка карточек релизов: два ряда той же `.grid`, что у выдачи.
#[component]
pub fn SkeletonGrid() -> impl IntoView {
    view! { <SkeletonCells class="grid skeleton-grid" cell=skeleton_card /> }
}

/// Полка карточек: та же ширина `.rail-card`, ряд обрезан краем.
#[component]
pub fn SkeletonRail() -> impl IntoView {
    view! {
        <div class="rail skeleton-rail" aria-hidden="true" use:skeleton>
            {(0..8).map(|_| view! { <span class="rail-card">{skeleton_card()}</span> }).collect_view()}
        </div>
    }
}

/// Коллекции: обложка 16:9 и строка автора — в той же
/// `.collection-grid` (2 колонки на телефоне, 3–4 на десктопе).
#[component]
pub fn SkeletonCollections() -> impl IntoView {
    view! {
        <SkeletonCells
            class="collection-grid"
            fallback=4
            cell=|| view! {
                <div class="collection-card">
                    <span class="collection-folder">
                        <span class="cover skeleton"></span>
                    </span>
                    <span class="skeleton skeleton-line skeleton-card-meta" style="width: 45%"></span>
                </div>
            }
        />
    }
}

/// Скелетон-баннер «Интересного»: та же `.banner` (320, от 720 — 440),
/// кадр 16:9 со скруглением `lg`, подпись внутри кадра.
#[component]
pub fn SkeletonBanners(#[prop(default = 4)] count: usize) -> impl IntoView {
    view! {
        <div class="rail" aria-hidden="true" use:skeleton>
            {(0..count)
                .map(|_| view! { <div class="banner"><div class="cover skeleton"></div></div> })
                .collect_view()}
        </div>
    }
}

/// Список строками: миниатюра и текст в карточке-строке.
#[component]
pub fn SkeletonListRows() -> impl IntoView {
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="lists-rows" aria-hidden="true" use:skeleton>
            {(0..4)
                .map(|_| view! {
                    <div class="lists-row-wrap">
                        <div class="lists-row">
                            <span class="lists-row-poster skeleton"></span>
                            <span class="lists-row-text skeleton-text">
                                <span class="skeleton skeleton-line skeleton-row-title"></span>
                                <span class="skeleton skeleton-line skeleton-row-facts"></span>
                                <span class="skeleton skeleton-line skeleton-row-about"></span>
                            </span>
                        </div>
                    </div>
                })
                .collect_view()}
        </div>
    }
}

/// Комментарии, пока едет первая страница: аватар 40, строка имени, две
/// строки текста и ряд голоса — по форме `CommentCard` (DESIGN-v1,
/// «Состояния списка»: на первую страницу — заготовки, строка состояния —
/// только для догрузки). Своими классами, а не `.comment`: проверки и
/// счётчики ищут настоящие комментарии по этому имени.
#[component]
pub fn SkeletonComments(#[prop(default = 3)] count: usize) -> impl IntoView {
    const TEXT: [(&str, &str); 3] = [("92%", "64%"), ("78%", "40%"), ("85%", "55%")];
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="comment-list comment-list--skeleton" aria-hidden="true" use:skeleton>
            {(0..count)
                .map(|index| {
                    let (first, second) = TEXT[index % TEXT.len()];
                    view! {
                        <div class="comment-skeleton">
                            <span class="skeleton comment-skeleton-avatar"></span>
                            <span class="skeleton skeleton-line comment-skeleton-head"></span>
                            <span
                                class="skeleton skeleton-line comment-skeleton-text"
                                style=format!("width: {first}")
                            ></span>
                            <span
                                class="skeleton skeleton-line comment-skeleton-text"
                                style=format!("width: {second}")
                            ></span>
                            <span class="comment-skeleton-foot">
                                <span class="skeleton skeleton-line"></span>
                            </span>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// Люди в поиске: аватар-пилюля и логин строкой.
#[component]
pub fn SkeletonPeople() -> impl IntoView {
    view! {
        <ul class="people-list" aria-hidden="true" use:skeleton>
            {(0..5)
                .map(|_| view! {
                    <li>
                        <div class="person">
                            <span class="avatar skeleton"></span>
                            <span class="skeleton skeleton-line" style="height: 15px; width: 30%"></span>
                        </div>
                    </li>
                })
                .collect_view()}
        </ul>
    }
}

/// Расписание: на широком окне — семь колонок дней по две карточки, на
/// узком — лента: заголовок дня и сетка.
#[component]
pub fn SkeletonSchedule(#[prop(into)] wide: Signal<bool>) -> impl IntoView {
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <Show
            when=move || wide.get()
            fallback=|| view! {
                <div class="schedule-feed" aria-hidden="true" use:skeleton>
                    <section class="schedule-feed-day">
                        // Высоту и поля заголовка даёт его же класс: полоска
                        // сама по себе была ниже, и сетка прыгала.
                        <div class="schedule-feed-title">
                            <span class="skeleton skeleton-line" style="height: 22px; width: 30%"></span>
                        </div>
                        <SkeletonGrid />
                    </section>
                </div>
            }
        >
            <div class="schedule-week" aria-hidden="true" use:skeleton>
                {(0..7)
                    .map(|_| view! {
                        <section class="schedule-day">
                            <div class="schedule-day-title">
                                <span class="skeleton skeleton-line skeleton-day-title"></span>
                            </div>
                            <div class="schedule-day-cards">{skeleton_card()}{skeleton_card()}</div>
                        </section>
                    })
                    .collect_view()}
            </div>
        </Show>
    }
}

/// Скелетон профиля — в тех же классах, что настоящий, и тем же прямым
/// потомком корня экрана: раскладка `.profile-layout` (от 1100 — левая
/// панель человека с плитками и «Списками», справа вкладки и содержимое;
/// уже — столбиком, сводка внутри «Статистики»), шапка (аватар, логин и
/// строка фактов), полоса из пяти вкладок, пять плиток показателей,
/// «Списки», «Вкусы» и динамика по дням. Высоты строк — как у настоящих
/// (плитка 20 + 28, заголовок раздела — его же класс), иначе содержимое
/// прыгало по приходе ответа. Обложки нет: есть ли она у профиля, до
/// ответа неизвестно, а шапка без неё короче — лишнее место схлопнулось
/// бы прыжком.
#[component]
pub fn SkeletonProfile(
    /// Две панели (от 1100): сводка стоит в левой, а не в «Статистике».
    #[prop(into)]
    wide: Signal<bool>,
) -> impl IntoView {
    // Ширины подписей вкладок: «Статистика», «Оценки», «Коллекции»,
    // «Комментарии», «Друзья».
    const TABS: [u32; 5] = [76, 52, 76, 96, 52];
    const LEGEND: [&str; 5] = ["64%", "56%", "72%", "60%", "52%"];
    let summary = || {
        view! {
            <div class="stat-tiles">
                {(0..5)
                    .map(|_| view! {
                        <div class="stat-tile">
                            <div class="skeleton-slot" style="height: 20px">
                                <span class="skeleton skeleton-line" style="height: 14px; width: 75%"></span>
                            </div>
                            <div class="skeleton-slot" style="height: 28px">
                                <span class="skeleton skeleton-line" style="height: 20px; width: 50%"></span>
                            </div>
                        </div>
                    })
                    .collect_view()}
            </div>
            <div class="profile-card profile-lists">
                <div class="profile-card-title">
                    <span class="skeleton skeleton-line" style="height: 20px; width: 72px"></span>
                </div>
                <div class="profile-ring">
                    <div class="legend skeleton-legend">
                        {LEGEND
                            .iter()
                            .map(|width| view! {
                                <div class="legend-row skeleton-legend-row">
                                    <span class="skeleton skeleton-dot"></span>
                                    <span class="skeleton skeleton-line" style=format!("height: 14px; width: {width}")></span>
                                </div>
                            })
                            .collect_view()}
                    </div>
                    <div class="skeleton skeleton-donut"></div>
                </div>
            </div>
        }
    };
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="profile-layout" aria-hidden="true" use:skeleton>
            <div class="profile-banner">
                <div class="profile-head">
                    <span class="profile-portrait">
                        <span class="avatar skeleton"></span>
                    </span>
                    <div class="stack profile-identity skeleton-text">
                        <div class="skeleton skeleton-line" style="height: 28px; width: min(220px, 70%)"></div>
                        <div class="skeleton skeleton-line" style="height: 14px; width: min(340px, 90%)"></div>
                    </div>
                </div>
            </div>
            <Show when=move || wide.get()>
                <div class="profile-aside">{summary()}</div>
            </Show>
            <div class="profile-main">
                <div class="skeleton-tabs">
                    {TABS
                        .iter()
                        .map(|width| view! {
                            <div class="skeleton skeleton-tab" style=format!("width: {width}px")></div>
                        })
                        .collect_view()}
                </div>
                <div class="profile-overview">
                    <Show when=move || !wide.get()>{summary()}</Show>
                    <div class="profile-card profile-tastes">
                        <div class="profile-card-title">
                            <span class="skeleton skeleton-line" style="height: 20px; width: 64px"></span>
                        </div>
                        <div class="stack">
                            <div class="skeleton skeleton-line" style="height: 16px; width: 85%"></div>
                            <div class="skeleton skeleton-line" style="height: 16px; width: 70%"></div>
                        </div>
                    </div>
                    <div class="profile-card profile-dynamics">
                        <div class="profile-card-title">
                            <span class="skeleton skeleton-line" style="height: 20px; width: 200px"></span>
                        </div>
                        <div class="skeleton skeleton-dynamics"></div>
                    </div>
                </div>
            </div>
        </div>
    }
}

/// Тело релиза, пока он едет, — по форме страницы (DESIGN.md версии 2,
/// «Релиз»): описание в четыре строки, жанры чипами, под ними «Оценки»
/// (число и пять полос) и «В списках у людей» (полоса и подписи) — на
/// десктопе колонками (`.release-figures`), на телефоне друг под другом.
#[component]
pub fn SkeletonReleaseBody() -> impl IntoView {
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="stack skeleton-text skeleton-release" aria-hidden="true" use:skeleton>
            // Описание — четыре строки по 24 и ряд «Подробнее» под ними:
            // описания почти всегда длиннее четырёх строк, и без этого ряда
            // чипы и «Оценки» съезжали по приходе ответа на его высоту.
            <div class="skeleton-release-about">
                <div class="stack skeleton-release-lines">
                    <div class="skeleton skeleton-line" style="width: 100%"></div>
                    <div class="skeleton skeleton-line" style="width: 95%"></div>
                    <div class="skeleton skeleton-line" style="width: 88%"></div>
                    <div class="skeleton skeleton-line" style="width: 60%"></div>
                </div>
                <div class="skeleton-release-unfold">
                    <span class="skeleton skeleton-line" style="width: 88px"></span>
                </div>
            </div>
            <div class="skeleton-row-bars">
                <div class="skeleton skeleton-chip" style="width: 96px"></div>
                <div class="skeleton skeleton-chip" style="width: 72px"></div>
                <div class="skeleton skeleton-chip" style="width: 120px"></div>
            </div>
            <div class="release-figures">
                <div class="stack skeleton-release-figure">
                    <div class="skeleton skeleton-line skeleton-release-title" style="width: 96px"></div>
                    <div class="skeleton-release-rating">
                        <div class="skeleton skeleton-release-grade"></div>
                        <div class="stack skeleton-release-bars">
                            {(0..5)
                                .map(|_| view! { <div class="skeleton skeleton-bar"></div> })
                                .collect_view()}
                        </div>
                    </div>
                </div>
                <div class="stack skeleton-release-figure">
                    <div class="skeleton skeleton-line skeleton-release-title" style="width: 200px"></div>
                    <div class="skeleton skeleton-bar skeleton-release-share"></div>
                    <div class="skeleton skeleton-line" style="width: 70%"></div>
                    <div class="skeleton skeleton-line" style="width: 55%"></div>
                </div>
            </div>
        </div>
    }
}

// ── полоса вкладок ────────────────────────────────────────────────────────

/// Ставит индикатор выбранной вкладки — `.tabs-indicator` — под неё.
///
/// Индикатор один на полосу и переезжает от вкладки к вкладке, а не гаснет
/// в одной и загорается в другой (DESIGN.md, «Движение», «Вкладки и
/// переключатель значений»): под мышью это пилюля `active`, под пальцем у
/// `role="tablist"` — подчёркивание 3 px. Форму рисует каскад, здесь —
/// только место и ширина: `--tab-x`/`--tab-y`/`--tab-w`/`--tab-h` в
/// координатах содержимого полосы, поэтому прокрутка его не сбивает.
///
/// Пока места нет (ничего не выбрано), атрибута `data-indicator` нет, и
/// выбранная вкладка подсвечена сама — как до индикатора.
fn place_tab_indicator(strip: &web_sys::HtmlElement) {
    let Some(mark) = strip
        .query_selector(":scope > .tabs-indicator")
        .ok()
        .flatten()
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let chosen = strip
        .query_selector("[aria-selected=\"true\"], [aria-checked=\"true\"]")
        .ok()
        .flatten();
    let Some(chosen) = chosen else {
        let _ = strip.remove_attribute("data-indicator");
        return;
    };
    let strip_box = strip.get_bounding_client_rect();
    let tab_box = chosen.get_bounding_client_rect();
    // Экран скрыт — раскладки нет, мерить нечего: место останется прежним
    // и поправится, когда экран покажут.
    if strip_box.width() == 0.0 || tab_box.width() == 0.0 {
        return;
    }
    let x = tab_box.left() - strip_box.left() - f64::from(strip.client_left())
        + f64::from(strip.scroll_left());
    let y = tab_box.top() - strip_box.top() - f64::from(strip.client_top())
        + f64::from(strip.scroll_top());
    // Явно через `HtmlElement`: у элементов Leptos свой `style(...)`.
    let style = web_sys::HtmlElement::style(&mark);
    let _ = style.set_property("--tab-x", &format!("{x:.2}px"));
    let _ = style.set_property("--tab-y", &format!("{y:.2}px"));
    let _ = style.set_property("--tab-w", &format!("{:.2}px", tab_box.width()));
    let _ = style.set_property("--tab-h", &format!("{:.2}px", tab_box.height()));
    if strip.get_attribute("data-indicator").is_none() {
        // Первое место — без переезда: иначе индикатор выехал бы из угла
        // полосы. Чтение раскладки фиксирует стиль до того, как атрибут
        // включит переход.
        let _ = mark.offset_width();
        let _ = strip.set_attribute("data-indicator", "on");
    }
}

/// Держит индикатор полосы на выбранной вкладке: при смене выбора, при
/// показе экрана, при появлении вкладок и при смене размера полосы (ширина
/// окна меняет шкалу текста, а с ней и ширину вкладок).
///
/// Микрозадачей, а не `requestAnimationFrame`: `aria-selected` ставит свой
/// эффект того же обновления, а у перекрытого окна кадры не идут
/// (CLAUDE.md). Наблюдатель снимается вместе с полосой — см. `TabStrip`.
fn tab_indicator(strip: NodeRef<leptos::html::Div>, active: Signal<String>, count: Signal<usize>) {
    let place = move || {
        if let Some(Some(element)) = strip.try_get_untracked() {
            place_tab_indicator(&element);
        }
    };
    let showing = crate::screen::is_active();
    Effect::new(move |_| {
        active.track();
        count.track();
        if showing.get() {
            queue_microtask(place);
        }
    });
    // Шрифт догружается после первой раскладки и меняет ширину вкладок, а
    // размер самой полосы при этом может не измениться — наблюдатель ниже
    // промолчит, и бегунок останется смещённым. Выбор после первого замера
    // рисует только он, поэтому перемеряем, когда шрифты готовы. Через
    // `Reflect`: привязки `FontFaceSet` в web-sys нестабильны.
    let fonts_ready = js_sys::Reflect::get(&document(), &"fonts".into())
        .and_then(|fonts| js_sys::Reflect::get(&fonts, &"ready".into()))
        .ok()
        .and_then(|ready| ready.dyn_into::<js_sys::Promise>().ok());
    if let Some(ready) = fonts_ready {
        leptos::task::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
            place();
        });
    }
    Effect::new(move |_| {
        let Some(element) = strip.get() else {
            return;
        };
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            if strip.try_get_untracked().is_none() {
                observer.disconnect();
                return;
            }
            place();
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&element);
            on_cleanup(move || observer.disconnect());
        }
        callback.forget();
    });
}

/// Ширина градиента у края полосы вкладок. Та же, что `--space-5` в `app.css`.
const TAB_FADE: f64 = 24.0;

/// Подводит выбранную вкладку под край полосы — то же, что `inline: nearest`.
///
/// Руками, а не `scrollIntoView`: тот прокручивает **все** прокручиваемые
/// предки, а ближайший из них — сам экран, которому позицию только что
/// восстановили (`nav::restore`). Полоса вкладок не имеет права утащить
/// выдачу наверх, поэтому двигаем только её собственный `scrollLeft`.
fn reveal(strip: NodeRef<leptos::html::Div>) {
    // `try_`, а не обычное чтение: полоса живёт и на вложенных экранах, а
    // те при «назад» уничтожаются вместе со своими сигналами.
    let Some(Some(element)) = strip.try_get_untracked() else {
        return;
    };
    let Ok(Some(chosen)) = element.query_selector("[aria-selected=\"true\"]") else {
        return;
    };
    let strip_box = element.get_bounding_client_rect();
    let tab_box = chosen.get_bounding_client_rect();
    let left = f64::from(element.scroll_left());
    // Запас с каждой стороны: под градиентом вкладка формально видна, а
    // прочесть её нельзя, и «видимая» она только по координатам.
    if tab_box.left() < strip_box.left() + TAB_FADE {
        element.set_scroll_left(
            (left - (strip_box.left() + TAB_FADE - tab_box.left())).round() as i32,
        );
    } else if tab_box.right() > strip_box.right() - TAB_FADE {
        element.set_scroll_left(
            (left + (tab_box.right() - strip_box.right() + TAB_FADE)).round() as i32,
        );
    }
}

/// Полоса вкладок: прокрутка с намёком на края и подводка выбранной.
///
/// Один механизм на все полосы — каталог, списки, коллекции, дни расписания,
/// загрузки. Раньше он был только у каталога, и в «Списках» три вкладки из
/// семи лежали за краем без единого намёка (замер на телефоне: полоса 413 px
/// при содержимом 648), а выбранная «История» оставалась в 576 px от левого
/// края — то есть подчёркивания не было видно вовсе.
///
/// Что полоса делает и чего не делает. Она отвечает за прокрутку: градиент у
/// того края, куда ещё можно прокрутить, и подводку выбранной вкладки в кадр
/// при возврате на экран. Сами вкладки рисует тот, кто её зовёт: у каталога
/// это кнопка с контекстным меню («Моя вкладка»), у остальных — обычная
/// кнопка, и сводить их к одному списку значит потерять разницу.
///
/// Градиент виден только с той стороны, куда есть куда прокручивать: вечный
/// градиент — такая же ложь, как его отсутствие. В оригинале об этом говорит
/// `tabFadeEdge` у `TabLayout`.
#[component]
pub fn TabStrip(
    /// Чем полоса подписана для озвучки: «Разделы каталога», «Дни недели».
    #[prop(into)]
    label: String,
    /// Выбранная вкладка. Её смена подводит полосу так, чтобы вкладку было
    /// видно целиком; пустая строка значит «ещё ничего не выбрано».
    #[prop(into)]
    active: Signal<String>,
    /// Сколько вкладок в полосе. Нужно там, где они приезжают не сразу
    /// (каталог получает их из ядра): до их появления мерить нечего, а
    /// `ResizeObserver` об этом молчит — на телефоне полоса и так во всю
    /// ширину, и её собственная рамка от новых вкладок не меняется.
    #[prop(default = Signal::derive(|| 0))]
    count: Signal<usize>,
    children: Children,
) -> impl IntoView {
    let strip = NodeRef::<leptos::html::Div>::new();
    // Куда ещё можно прокрутить: влево, вправо.
    let edges = RwSignal::new((false, false));
    tab_indicator(strip, active, count);

    let measure = move || {
        // `try_`, а не обычное чтение: см. `reveal` — на вложенном экране
        // `NodeRef` уничтожается вместе с экраном, а звать `measure` может
        // и наблюдатель, и обработчик прокрутки.
        let Some(Some(element)) = strip.try_get_untracked() else {
            return;
        };
        let left = element.scroll_left();
        let hidden = element.scroll_width() - element.client_width();
        // Допуск в пиксель: прокрутка дробная, точного равенства в конце
        // не бывает — без допуска правый градиент не гаснет никогда.
        let _ = edges.try_set((left > 1, hidden - left > 1));
    };

    // Ширина полосы меняется не только вместе с окном: боковая панель
    // сворачивается на своём пороге, и вкладкам достаётся другое место.
    // Слушать `resize` окна недостаточно: событие приходит до раскладки,
    // и микрозадача мерила ещё прежнюю ширину — в прогоне после сужения
    // до телефона градиент не появлялся. `ResizeObserver` срабатывает уже
    // по новой раскладке самой полосы.
    //
    // Наблюдатель обязан сниматься вместе с полосой. Раньше его не снимали
    // — «экраны не размонтируются» (ADR-011), — но это верно только для
    // корней вкладок. Вложенный экран при «назад» уничтожается вместе со
    // своими сигналами, удаление его узла из документа меняет размер
    // полосы на нулевой, наблюдатель срабатывает и зовёт `measure` по
    // мёртвому `NodeRef` — фронт падает «Unreachable». Поймано
    // самопроверкой на «Популярном», первом вложенном экране с полосой.
    // Снимается двумя путями: `on_cleanup` экрана и сам наблюдатель, когда
    // застаёт `NodeRef` пустым — он приходит вторым доводом в своё замыкание.
    Effect::new(move |_| {
        let Some(element) = strip.get() else {
            return;
        };
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            if strip.try_get_untracked().is_none() {
                observer.disconnect();
                return;
            }
            measure();
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&element);
            on_cleanup(move || observer.disconnect());
        }
        callback.forget();
    });

    // Вкладки приезжают из ядра — до их появления мерить нечего.
    Effect::new(move |_| {
        count.track();
        queue_microtask(measure);
    });

    // Выбранная вкладка обязана быть видна, когда на экран вернулись: иначе
    // человек попадает в раздел, где выбрано что-то за краем полосы.
    // Микрозадачей, а не `requestAnimationFrame`: кадры не идут, пока окно
    // перекрыто, — а самопроверка гоняет приложение именно так.
    let showing = crate::screen::is_active();
    Effect::new(move |_| {
        let chosen = active.get();
        if chosen.is_empty() || !showing.get() {
            return;
        }
        queue_microtask(move || {
            reveal(strip);
            measure();
        });
    });

    view! {
        <div
            node_ref=strip
            class=move || {
                let (left, right) = edges.get();
                let mut names = String::from("tabs");
                if left {
                    names.push_str(" tabs--more-left");
                }
                if right {
                    names.push_str(" tabs--more-right");
                }
                names
            }
            role="tablist"
            aria-label=label
            on:scroll=move |_| measure()
            // Стрелки, Home и End — между вкладками (DESIGN.md «Вкладки»):
            // невыбранные вкладки вне порядка Tab (`tabindex=-1`), и без
            // стрелок до них с клавиатуры было не дойти.
            on:keydown=move |event: web_sys::KeyboardEvent| {
                let key = event.key();
                if !matches!(key.as_str(), "ArrowLeft" | "ArrowRight" | "Home" | "End") {
                    return;
                }
                let Some(Some(container)) = strip.try_get_untracked() else {
                    return;
                };
                let Ok(found) = container.query_selector_all("[role=tab]") else {
                    return;
                };
                let tabs: Vec<web_sys::HtmlElement> = (0..found.length())
                    .filter_map(|index| found.item(index))
                    .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
                    .collect();
                if tabs.is_empty() {
                    return;
                }
                let focused = document().active_element();
                let current = tabs
                    .iter()
                    .position(|tab| focused.as_ref().is_some_and(|el| el == tab.as_ref() as &web_sys::Element))
                    .unwrap_or(0);
                let last = tabs.len() - 1;
                let next = match key.as_str() {
                    "ArrowRight" => if current == last { 0 } else { current + 1 },
                    "ArrowLeft" => if current == 0 { last } else { current - 1 },
                    "Home" => 0,
                    _ => last,
                };
                event.prevent_default();
                let _ = tabs[next].focus();
                tabs[next].click();
            }
        >
            <span class="tabs-indicator" aria-hidden="true"></span>
            {children()}
        </div>
    }
}

// ── поле пароля ───────────────────────────────────────────────────────────

/// Поле пароля с кнопкой «показать пароль» (`password-toggle`).
///
/// Кнопка — переключатель: подпись постоянная («Показать пароль»), а
/// состояние сообщает `aria-pressed`. Менять подпись вместе с состоянием
/// нельзя: читалка тогда объявляет «Скрыть пароль, нажата», и человек
/// не понимает, скрыт пароль или нет. Значок рисует состояние: закрытый
/// глаз — пароль скрыт, открытый — показан.
///
/// Кнопка лежит внутри поля и `type="button"`: иначе Enter в поле
/// отправлял бы форму её нажатием, а не самой формой. Тип поля меняется на
/// `text` только на время показа — менеджер паролей узнаёт поле по
/// `autocomplete="current-password"`, а не по типу.
#[component]
pub fn PasswordField(
    /// `id` поля: на него указывает `<label for>`. Уникален по документу.
    #[prop(into)]
    id: String,
    value: RwSignal<String>,
    /// Ссылка на само поле: форма переводит в него фокус после ошибки.
    node_ref: NodeRef<leptos::html::Input>,
    /// Поле с ошибкой: `aria-invalid` и красная граница.
    #[prop(into)]
    invalid: Signal<bool>,
    /// `id` текста ошибки для `aria-describedby`; `None` — ошибки нет.
    #[prop(into)]
    described_by: Signal<Option<String>>,
    /// Показан ли пароль. Снаружи — чтобы форма прятала его обратно после
    /// входа: показанный пароль не должен пережить отправку.
    shown: RwSignal<bool>,
    /// `new-password` у регистрации и нового пароля: менеджер паролей
    /// тогда предложит сгенерировать, а не подставит старый.
    #[prop(default = "current-password")]
    autocomplete: &'static str,
) -> impl IntoView {
    view! {
        <div class="password-field">
            <input
                class="input password-input"
                class:input--invalid=move || invalid.get()
                id=id
                node_ref=node_ref
                type=move || if shown.get() { "text" } else { "password" }
                autocomplete=autocomplete
                autocapitalize="off"
                spellcheck="false"
                // Пробел-заглушка: по `:placeholder-shown` каскад узнаёт
                // пустое поле и держит подпись на месте текста.
                placeholder=" "
                aria-invalid=move || if invalid.get() { "true" } else { "false" }
                aria-describedby=move || described_by.get()
                prop:value=move || value.get()
                on:input=move |event| {
                    let text = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                        .map(|input| input.value())
                        .unwrap_or_default();
                    value.set(text);
                }
            />
            <button
                class="password-toggle"
                type="button"
                aria-label="Показать пароль"
                aria-pressed=move || if shown.get() { "true" } else { "false" }
                on:click=move |_| shown.update(|on| *on = !*on)
            >
                <Icon
                    name=Signal::derive(move || {
                        if shown.get() { "eye" } else { "eye-slash" }.to_string()
                    })
                    size=IconSize::Lg
                />
            </button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn genitive_follows_the_total() {
        // «из 21 серии», но «из 22 серий», «из 11 серий», «из 111 серий».
        assert_eq!(genitive(1, "серии", "серий"), "серии");
        assert_eq!(genitive(21, "серии", "серий"), "серии");
        assert_eq!(genitive(101, "серии", "серий"), "серии");
        for many in [2, 4, 5, 11, 12, 22, 24, 25, 111] {
            assert_eq!(genitive(many, "серии", "серий"), "серий", "{many}");
        }
    }

    #[test]
    fn more_than_takes_genitive() {
        use super::more_than;
        assert_eq!(
            more_than(25, "релиз", "релиза", "релизов"),
            "Более 25 релизов"
        );
        assert_eq!(
            more_than(21, "релиз", "релиза", "релизов"),
            "Более 21 релиза"
        );
        assert_eq!(
            more_than(11, "коллекция", "коллекции", "коллекций"),
            "Более 11 коллекций"
        );
        assert_eq!(
            more_than(1, "коллекция", "коллекции", "коллекций"),
            "Более 1 коллекции"
        );
    }

    use super::{
        CIRCUMFERENCE, GAP, arcs, counted, episodes_line, genitive, grouped, plural, short_grade,
    };

    #[test]
    fn arcs_skip_empty_lists() {
        assert!(arcs([0, 0, 0, 0, 0]).is_empty());
        assert_eq!(arcs([10, 0, 0, 0, 0]).len(), 1);
        assert_eq!(arcs([10, 0, 5, 0, 5]).len(), 3);
    }

    #[test]
    fn single_arc_has_no_gap() {
        let (index, length, start) = arcs([7, 0, 0, 0, 0])[0];
        assert_eq!(index, 0);
        assert!((length - CIRCUMFERENCE).abs() < 1e-9, "длина {length}");
        assert!((start - CIRCUMFERENCE / 4.0).abs() < 1e-9, "начало {start}");
    }

    #[test]
    fn arcs_follow_one_another() {
        // Три равные доли: каждая на треть окружности, каждая следующая
        // начинается там, где кончилась предыдущая.
        let third = CIRCUMFERENCE / 3.0;
        let drawn = arcs([1, 1, 1, 0, 0]);
        assert_eq!(drawn.len(), 3);
        for (_, length, _) in &drawn {
            assert!((length - (third - GAP)).abs() < 1e-9, "длина {length}");
        }
        let starts: Vec<f64> = drawn.iter().map(|(_, _, start)| *start).collect();
        assert!((starts[0] - CIRCUMFERENCE / 4.0).abs() < 1e-9);
        assert!((starts[0] - starts[1] - third).abs() < 1e-9);
        assert!((starts[1] - starts[2] - third).abs() < 1e-9);
    }

    #[test]
    fn counted_agrees_with_the_number() {
        assert_eq!(counted(1, "голос", "голоса", "голосов"), "1 голос");
        assert_eq!(counted(2, "голос", "голоса", "голосов"), "2 голоса");
        assert_eq!(counted(5, "голос", "голоса", "голосов"), "5 голосов");
        // Второй десяток — исключение: 11-14 всегда множественное.
        assert_eq!(counted(11, "голос", "голоса", "голосов"), "11 голосов");
        assert_eq!(counted(14, "голос", "голоса", "голосов"), "14 голосов");
        assert_eq!(counted(21, "голос", "голоса", "голосов"), "21 голос");
        assert_eq!(counted(102, "голос", "голоса", "голосов"), "102 голоса");
        assert_eq!(counted(0, "голос", "голоса", "голосов"), "0 голосов");
    }

    #[test]
    fn plural_is_the_word_of_counted() {
        let word = |count| plural(count, "комментарий", "комментария", "комментариев");
        assert_eq!(word(1), "комментарий");
        assert_eq!(word(3), "комментария");
        assert_eq!(word(12), "комментариев");
        assert_eq!(word(101), "комментарий");
    }

    #[test]
    fn grouped_splits_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1000), "1\u{a0}000");
        assert_eq!(grouped(94112), "94\u{a0}112");
        assert_eq!(grouped(1234567), "1\u{a0}234\u{a0}567");
        assert_eq!(grouped(-1500), "-1\u{a0}500");
    }

    #[test]
    fn episodes_line_speaks_only_about_known_numbers() {
        // Онгоинг: вышло меньше, чем всего.
        assert_eq!(
            episodes_line(Some(7), Some(12)).as_deref(),
            Some("7 из 12\u{a0}эп.")
        );
        // Вышло всё — «из» незачем.
        assert_eq!(
            episodes_line(Some(12), Some(12)).as_deref(),
            Some("12\u{a0}эп.")
        );
        // Серий больше, чем обещали: врать «13 из 12» нельзя.
        assert_eq!(
            episodes_line(Some(13), Some(12)).as_deref(),
            Some("12\u{a0}эп.")
        );
        // Общее число неизвестно — говорим про вышедшие.
        assert_eq!(episodes_line(Some(7), None).as_deref(), Some("7\u{a0}эп."));
        assert_eq!(
            episodes_line(None, Some(12)).as_deref(),
            Some("12\u{a0}эп.")
        );
        // Нули в ответе — то же, что отсутствие: строки нет.
        assert_eq!(episodes_line(None, None), None);
        assert_eq!(episodes_line(Some(0), Some(0)), None);
        assert_eq!(
            episodes_line(Some(0), Some(12)).as_deref(),
            Some("12\u{a0}эп.")
        );
    }

    #[test]
    fn short_grade_keeps_one_decimal() {
        assert_eq!(short_grade(4.662912274), "4.7");
        assert_eq!(short_grade(4.5), "4.5");
        // Целая — без хвоста: «4.0» на карточке лишний знак.
        assert_eq!(short_grade(4.0), "4");
        assert_eq!(short_grade(0.0), "0");
    }
}

// ── «назад» и строка по прокрутке (ревью 2026-10-28, п. 1, 2, 6) ──────────

/// Кнопка «назад». Одна на всё приложение — и в строке, и поверх героя.
///
/// На телефоне это значок-стрелка без подписи (`navigation-consistency`:
/// раньше на одних экранах была круглая кнопка, на других — «← Назад»
/// словом); подпись прячет каскад, а доступное имя остаётся. Под мышью
/// подпись видна, как и прежде. Стрелка — значок набора, а не символ
/// шрифта: «←» на каждой платформе рисовался своим шрифтом.
///
/// Примета для самопроверки — `data-back`: `bar` в строке, `float` поверх
/// героя.
#[component]
pub fn BackButton(
    /// Круглая кнопка поверх героя, а не пункт строки.
    #[prop(default = false)]
    floating: bool,
) -> impl IntoView {
    let nav = expect_context::<crate::nav::Nav>();
    view! {
        <button
            class=if floating { "back-float" } else { "btn btn--ghost back-btn" }
            type="button"
            data-back=if floating { "float" } else { "bar" }
            aria-label="Назад"
            title="Назад"
            on:click=move |_| {
                // В корне раздела без истории (раздел открыт ссылкой или
                // после перезапуска) возвращаться по стеку некуда — тогда
                // «назад» ведёт на «Обзор», первый пункт нижней панели:
                // кнопка, которая ничего не делает, хуже её отсутствия.
                if !nav.go_back() {
                    nav.select(crate::nav::Tab::Overview);
                }
            }
        >
            // Размер значка — в разметке, а не растяжкой каскадом: под мышью
            // стрелка 16 рядом со словом, на телефоне — 24 в цели 44
            // (DESIGN.md, «Иконки»). Ширина окна разметке неизвестна, поэтому
            // значков два и показывает один из них каскад (`.icon-wide` /
            // `.icon-narrow`). Плавающая кнопка — всегда пальцевая, 24.
            {if floating {
                view! { <Icon name="arrow-left" size=IconSize::Lg /> }.into_any()
            } else {
                view! {
                    <span class="icon-wide">
                        <Icon name="arrow-left" size=IconSize::Sm />
                    </span>
                    <span class="icon-narrow">
                        <Icon name="arrow-left" size=IconSize::Lg />
                    </span>
                    <span class="back-btn-label">"Назад"</span>
                }
                    .into_any()
            }}
        </button>
    }
}

/// Герой экрана со своей шапкой: что наблюдать и как назвать экран в строке.
///
/// Контекст ставит каркас на каждый такой экран, а сам герой отмечается
/// директивой `use:hero=название` — одним атрибутом в разметке экрана.
/// Элемент — сигналом: герой рисуется после ответа сети и пересоздаётся
/// вместе со своим `Show`.
#[derive(Clone, Copy)]
pub struct Hero {
    element: RwSignal<Option<web_sys::Element>, LocalStorage>,
    title: RwSignal<String>,
}

impl Hero {
    pub fn provide() {
        provide_context(Self {
            element: RwSignal::new_local(None),
            title: RwSignal::new(String::new()),
        });
    }
}

/// Директива героя: `<span use:hero=title>`.
pub fn hero(element: web_sys::Element, title: String) {
    if let Some(slot) = use_context::<Hero>() {
        let _ = slot.title.try_set(title);
        let _ = slot.element.try_set(Some(element));
    }
}

/// Где кончается плавающая кнопка: отступ сверху 12 и сама она 44 —
/// `.back-float` в `app.css`. Пока низ героя ниже этой черты, под кнопкой
/// лежит герой; выше — строка.
const FLOAT_BOTTOM: f64 = 12.0 + 44.0;

/// Выступ строки состояния в пикселях: переменная от хозяина вебвью.
fn safe_top() -> f64 {
    web_sys::window()
        .and_then(|window| {
            let root = window.document()?.document_element()?;
            window.get_computed_style(&root).ok().flatten()
        })
        .and_then(|style| style.get_property_value("--safe-top").ok())
        .and_then(|value| value.trim().trim_end_matches("px").parse::<f64>().ok())
        .unwrap_or(0.0)
}

/// Скрим, плавающая «назад» и строка, сменяющая её, когда герой ушёл.
///
/// Как `CollapsingToolbarLayout` в `fragment_release` оригинала: пока
/// постер виден — круглая кнопка поверх него и градиент под строкой
/// состояния; ушёл за верх — строка во всю ширину с «назад» и названием на
/// фоне экрана. Плавающая кнопка поверх содержимого закрывала текст
/// (`focus-not-obscured`, ревью п. 1), а без скрима заголовки уходили
/// под часы (`system bar clearance`, п. 2).
///
/// Переключает `IntersectionObserver` на герое, а не `scroll`: обработчик
/// прокрутки работал бы на каждый кадр, а нужен ровно один переход.
/// Только телефон — под мышью есть строка приложения, и весь блок прячет
/// каскад.
#[component]
pub fn HeroBar(
    /// Название, пока герой себя не назвал.
    fallback: String,
) -> impl IntoView {
    let hero = expect_context::<Hero>();
    let collapsed = RwSignal::new(false);
    // Сколько ответов наблюдателя пришло: самопроверке надо отличать
    // «строки нет» от «кадров не было» (перекрытое окно их не рисует).
    let seen = RwSignal::new(0_u32);

    Effect::new(move |_| {
        let Some(target) = hero.element.get() else {
            let _ = collapsed.try_set(false);
            return;
        };
        let root = target.closest(".screen").ok().flatten();
        // Название героя релиза и коллекции лежит поверх обложки, а она
        // тянется под ним до главной кнопки (`docs/ux/V11.md`, № 4): по
        // низу обложки строка сворачивалась поздно, и название проезжало
        // под плавающей «назад». Где название стоит на обложке, черту
        // пересекает его верх; у профиля названия на шапке нет — там
        // по-прежнему низ героя.
        let title = target
            .closest(".release-hero")
            .ok()
            .flatten()
            .and_then(|hero| hero.query_selector(".release-title").ok().flatten());
        let line = safe_top() + FLOAT_BOTTOM;
        let callback = {
            let target = target.clone();
            let title = title.clone();
            let root = root.clone();
            wasm_bindgen::prelude::Closure::<dyn FnMut(js_sys::Array)>::new(
                move |_entries: js_sys::Array| {
                    // Скрытый экран (`display: none`) отвечает нулевой рамкой:
                    // это не «герой ушёл», а «экран не показан».
                    let rect = target.get_bounding_client_rect();
                    if rect.width() == 0.0 && rect.height() == 0.0 {
                        return;
                    }
                    // Край считаем по живой раскладке: ответы приходят и от
                    // обложки, и от названия, и порядок их не обещан.
                    let top = root
                        .as_ref()
                        .map_or(0.0, |root| root.get_bounding_client_rect().top());
                    let edge = title
                        .as_ref()
                        .map(|title| title.get_bounding_client_rect())
                        .filter(|name| name.height() > 0.0 && name.top() < rect.bottom())
                        .map_or(rect.bottom(), |name| name.top());
                    let _ = collapsed.try_set(edge < top + line);
                    let _ = seen.try_update(|count| *count += 1);
                },
            )
        };
        let options = web_sys::IntersectionObserverInit::new();
        options.set_root(root.as_ref());
        options.set_root_margin(&format!("-{line}px 0px 0px 0px"));
        // Порог 1 — момент, когда верх названия пересёк черту; 0 — когда
        // герой ушёл целиком.
        let thresholds = js_sys::Array::of2(&0.0.into(), &1.0.into());
        options.set_threshold(&thresholds);
        if let Ok(observer) = web_sys::IntersectionObserver::new_with_options(
            callback.as_ref().unchecked_ref(),
            &options,
        ) {
            observer.observe(&target);
            if let Some(title) = &title {
                observer.observe(title);
            }
            // Замыкание держит узлы героя: `forget()` оставил бы их в
            // памяти вместе с экраном. Сначала отключаем наблюдателя,
            // потом роняем замыкание (CLAUDE.md).
            let kept = StoredValue::new_local(Some(callback));
            on_cleanup(move || {
                observer.disconnect();
                let _ = kept.try_update_value(|slot| slot.take());
            });
        }
    });

    view! {
        <div
            class="hero-bar"
            data-collapsed=move || if collapsed.get() { "true" } else { "false" }
            data-hero-seen=move || seen.get().to_string()
        >
            <div class="hero-scrim" aria-hidden="true"></div>
            <BackButton floating=true />
            <div class="hero-strip">
                <BackButton />
                // Имя уже прочитано в герое — второй раз его не озвучиваем.
                <span class="hero-strip-title" aria-hidden="true">
                    {move || {
                        let title = hero.title.get();
                        if title.is_empty() { fallback.clone() } else { title }
                    }}
                </span>
            </div>
        </div>
    }
}
