//! Каталог: вкладки по состоянию выхода, тулбар, полоса условий, фильтр.
//!
//! Вкладки и их условия отбора приходят из ядра (`catalog_tabs`), а не зашиты
//! здесь: «страна — русская строка» и «у OVA `category_id` равен трём» —
//! знание про API, и жить оно должно в одном месте (ADR-002).
//!
//! У каждой вкладки своё состояние: условия, догруженные страницы, прокрутка.
//! Переключение вкладок ничего не сбрасывает — это то же требование, что и
//! у перехода между экранами (ADR-011), только внутри одного экрана.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, CatalogTab, Dictionaries, Filter, Release, Voiceover};
use crate::components::{
    Chip, EmptyState, ErrorState, Hint, ReleaseCard, ReleaseGrid, SkeletonGrid, TabStrip, plural,
};
use crate::filters::{FilterPanel, condition_chips};
use crate::icon::{Icon, IconSize};
use crate::nav::{self, Nav};
use crate::screen::ScrollMetrics;
use crate::shell::Commands;

use crate::PREFETCH_SCREENS;

/// Телефонная ширина — тем же запросом, что в `app.css`.
///
/// Спрашиваем медиа-запрос, а не `innerWidth`: событие `resize` приходит
/// **до** раскладки, и прочитанная в нём ширина — ещё прежняя. На этом уже
/// попадались вкладки каталога (`components::TabStrip`), и на этом же
/// попался тулбар: после программного сужения окна до 380 он оставался
/// «широким» — «Случайный» подписью в 129 px, порядок строкой в 136, — и
/// ряд переносился на второй этаж. `MediaQueryList` отвечает тем же
/// порогом, что CSS, и меняется вместе с ним.
pub const PHONE_QUERY: &str = "(max-width: 719px)";

/// Уже 1200: фильтр рядом с выдачей не помещается и открывается модальной
/// шторкой (`<dialog>`) — и на среднем окне, и на телефоне. Точка 1200 —
/// DESIGN.md, «Layout» и «Панель условий каталога».
const SHEET_QUERY: &str = "(max-width: 1199px)";

/// Сигнал, который идёт за медиа-запросом.
///
/// Слушатель снимается вместе с владельцем: у корня вкладки владелец живёт
/// столько же, сколько окно (ADR-011), а экран поверх стека (релиз,
/// расписание), раздел настроек под `<Show>` и строка выбора создаются
/// много раз. Прежний вариант с `forget` оставлял на каждое создание
/// вечный `MediaQueryList` с замыканием — три на каждый заход в релиз.
/// Звать под владельцем (в теле компонента), не из обработчика события.
pub fn media_signal(query: &str) -> RwSignal<bool> {
    let list = window().match_media(query).ok().flatten();
    let signal = RwSignal::new(list.as_ref().is_some_and(|list| list.matches()));
    if let Some(list) = list {
        let watched = list.clone();
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            let _ = signal.try_set(watched.matches());
        });
        let _ = list.add_event_listener_with_callback("change", closure.as_ref().unchecked_ref());
        // Замыкание живёт в хранилище владельца: снять слушатель раньше,
        // чем уронить его, — иначе событие стрельнёт по освобождённому.
        let held = StoredValue::new_local(Some((list, closure)));
        on_cleanup(move || {
            if let Some(Some((list, closure))) = held.try_update_value(Option::take) {
                let _ = list.remove_event_listener_with_callback(
                    "change",
                    closure.as_ref().unchecked_ref(),
                );
            }
        });
    }
    signal
}

/// Измерение из подписи порядка: часть до запятой.
///
/// В словаре ядра восемь строк вида «По дате обновления, сначала новые»:
/// до запятой — по чему сортируем, после — в какую сторону.
pub(crate) fn measure_of(label: &str) -> &str {
    label.split_once(", ").map_or(label, |(measure, _)| measure)
}

/// Направление из подписи порядка: часть после запятой.
pub(crate) fn direction_of(label: &str) -> &str {
    label.split_once(", ").map_or("", |(_, side)| side)
}

/// Первая буква строчной: «По году» → «по году» внутри фразы.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Первая буква прописной: «сначала новые» → «Сначала новые» в пункте меню.
pub(crate) fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Имя кнопки сортировки словами (DESIGN.md, «Ряд управления выдачей»):
/// видно поле и значок направления, слышно — «Сортировка: по году, по
/// убыванию». Общее с «Списками»: одна кнопка, одно имя.
pub fn sort_aria(measure: &str, descending: bool) -> String {
    let side = if descending {
        "по убыванию"
    } else {
        "по возрастанию"
    };
    format!("Сортировка: {}, {side}", lower_first(measure))
}

/// Значок направления внутри кнопки сортировки.
pub fn sort_icon(descending: bool) -> String {
    if descending {
        "sort-descending".to_string()
    } else {
        "sort-ascending".to_string()
    }
}

/// Ряд управления выдачей: сортировка, фильтр, случайный, обновить.
///
/// Один ряд всегда, и на 360 px (DESIGN.md, «Ряд управления выдачей»):
/// перенос запрещён, не влезло — ряд прокручивается вбок, а край, за
/// которым ещё что-то есть, затухает маской. Затухание только с той
/// стороны, куда есть прокрутка, — как у `TabStrip`; вечный градиент
/// врал бы, что за краем что-то лежит.
///
/// Внутри — дорожка (`.control-track`) шириной по содержимому: её размер
/// меняется вместе с подписями, а размер самого ряда — нет, и наблюдать
/// надо обе рамки.
#[component]
pub fn ControlRow(
    /// Свой класс ряда: `toolbar`, `lists-head-actions`.
    #[prop(into)]
    class: String,
    #[prop(into)] label: String,
    children: Children,
) -> impl IntoView {
    let row = NodeRef::<leptos::html::Div>::new();
    let track = NodeRef::<leptos::html::Div>::new();
    let edges = RwSignal::new((false, false));
    let measure = move || {
        // `try_`: ряд живёт и на экранах, которые «назад» уничтожает.
        let Some(Some(element)) = row.try_get_untracked() else {
            return;
        };
        let left = element.scroll_left();
        let hidden = element.scroll_width() - element.client_width();
        let _ = edges.try_set((left > 1, hidden - left > 1));
    };
    Effect::new(move |_| {
        let (Some(element), Some(inner)) = (row.get(), track.get()) else {
            return;
        };
        let callback = wasm_bindgen::prelude::Closure::<
            dyn FnMut(js_sys::Array, web_sys::ResizeObserver),
        >::new(move |_, observer: web_sys::ResizeObserver| {
            if row.try_get_untracked().flatten().is_none() {
                observer.disconnect();
                return;
            }
            measure();
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            observer.observe(&element);
            observer.observe(&inner);
            // Замыкание держит владелец, а не `forget`: ряд живёт и на
            // экранах, которые «назад» уничтожает (коллекции). Сначала
            // отключаем наблюдателя, потом роняем его замыкание.
            let held = StoredValue::new_local(Some((observer, callback)));
            on_cleanup(move || {
                if let Some(Some((observer, callback))) = held.try_update_value(Option::take) {
                    observer.disconnect();
                    drop(callback);
                }
            });
        }
    });
    view! {
        <div
            class=format!("{class} control-row")
            node_ref=row
            role="toolbar"
            aria-label=label
            data-fade=move || match edges.get() {
                (true, true) => Some("both"),
                (true, false) => Some("start"),
                (false, true) => Some("end"),
                (false, false) => None,
            }
            on:scroll=move |_| measure()
        >
            <div class="control-track" node_ref=track>
                {children()}
            </div>
        </div>
    }
}

/// Счётчик условий внутри кнопки «Фильтр» (DESIGN.md, «Чип и бейдж»:
/// `counter` — `accent-surface` + `accent-text-strong`, `caption`).
///
/// Вслух число говорит имя кнопки, а не сам счётчик: «Фильтр: 3 условия».
pub fn filter_aria(count: usize) -> String {
    if count == 0 {
        return "Фильтр".to_string();
    }
    let word = plural(count as i64, "условие", "условия", "условий");
    format!("Фильтр: {count} {word}")
}

/// Имя кнопки фильтра вместе с порядком выдачи, если он не по умолчанию:
/// «Фильтр: 3 условия. Порядок: по году, сначала старые». `order` — полная
/// подпись порядка из словаря ядра; пустая (словарь ещё не пришёл) — имя
/// всё равно говорит, что порядок свой.
pub fn filter_button_name(count: usize, order: Option<&str>) -> String {
    let name = filter_aria(count);
    match order {
        None => name,
        Some("") => format!("{name}. Порядок выдачи изменён"),
        Some(label) => format!("{name}. Порядок: {}", lower_first(label)),
    }
}

/// Состояние одной вкладки каталога.
///
/// Всё сигналами: экран не размонтируется, и состояние обязано пережить и
/// уход на релиз, и переключение вкладки.
#[derive(Clone)]
pub struct TabState {
    /// Идентификатор, признак «своя», пояснение. Подпись и базовые условия
    /// отсюда не читать: у «Моей вкладки» они меняются по ходу работы и
    /// живут в сигналах `label` и `base`.
    pub tab: CatalogTab,
    /// Подпись вкладки. Сигналом: `<For>` ключуется по идентификатору, и
    /// переименованная «Моя вкладка» иначе осталась бы со старой подписью.
    pub label: RwSignal<String>,
    /// Условия самой вкладки — то, к чему возвращает «Сбросить». У «Моей
    /// вкладки» их переписывает сохранение, поэтому тоже сигнал: состояние
    /// вкладки обновляется на месте, а не создаётся заново (иначе панель
    /// выдачи, смонтированная по прежнему ключу, показывала бы старое).
    pub base: RwSignal<Filter>,
    /// Условия целиком, включая базовые условия вкладки. Панель правит их же:
    /// так не нужно сводить два набора, а «Сбросить» возвращает к базовым.
    pub filter: RwSignal<Filter>,
    pub releases: RwSignal<Vec<Release>>,
    page: RwSignal<i64>,
    has_more: RwSignal<bool>,
    loading: RwSignal<bool>,
    failure: RwSignal<String>,
    /// Просили ли первую страницу. Без этого повторный показ вкладки
    /// запрашивал бы её заново.
    requested: RwSignal<bool>,
    /// Номер поколения ответов: смена условий делает прежние запросы
    /// устаревшими, и их результат дописывать в список нельзя.
    generation: RwSignal<u32>,
    /// Показана прежняя выдача, а новая ещё идёт (`requery`): сетка
    /// приглушена, но на месте — колонка фильтра применяет условия по
    /// каждому касанию, и выдача не должна схлопываться под рукой.
    pub stale: RwSignal<bool>,
}

impl TabState {
    fn new(tab: CatalogTab) -> Self {
        Self {
            filter: RwSignal::new(tab.filter.clone()),
            label: RwSignal::new(tab.label.clone()),
            base: RwSignal::new(tab.filter.clone()),
            tab,
            releases: RwSignal::new(Vec::new()),
            page: RwSignal::new(0),
            has_more: RwSignal::new(true),
            loading: RwSignal::new(false),
            failure: RwSignal::new(String::new()),
            requested: RwSignal::new(false),
            generation: RwSignal::new(0),
            stale: RwSignal::new(false),
        }
    }

    /// Условия вместе с порядком выдачи: сортировка одна на весь каталог.
    fn effective(&self, sort: i32) -> Filter {
        let (dimension, ascending) = bridge::sort_from_code(sort);
        Filter {
            sort: Some(dimension),
            ascending,
            ..self.filter.get_untracked()
        }
    }

    /// Запрашивает следующую страницу.
    fn load(&self, sort: i32) {
        if self.loading.get_untracked() || !self.has_more.get_untracked() {
            return;
        }
        self.requested.set(true);
        self.loading.set(true);
        self.failure.set(String::new());

        let next = self.page.get_untracked();
        let filter = self.effective(sort);
        let generation = self.generation.get_untracked();
        let state = self.clone();
        leptos::task::spawn_local(async move {
            let answer = bridge::filter_releases(&filter, next).await;
            // Пока ответ шёл, условия могли смениться: дописывать его в список
            // значит перемешать две разные выдачи. Нет сигнала — экран ушёл
            // вместе с ним, и писать некуда (`try_*` после `await`, CLAUDE.md).
            if state.generation.try_get_untracked() != Some(generation) {
                return;
            }
            let replacing = state.stale.try_get_untracked() == Some(true);
            match answer {
                Ok(result) => {
                    // Догрузка дописывает вниз и никогда не подменяет уже
                    // показанное: в WebKit нет scroll anchoring. Подменяет
                    // только первая страница новых условий (`requery`).
                    if next == 0 {
                        let _ = state.releases.try_set(result.content);
                    } else {
                        let _ = state
                            .releases
                            .try_update(|list| list.extend(result.content));
                    }
                    let _ = state.has_more.try_set(result.has_more);
                    let _ = state.page.try_set(next + 1);
                }
                Err(error) => {
                    // Прежняя выдача под новыми условиями — неправда.
                    if replacing {
                        let _ = state.releases.try_set(Vec::new());
                    }
                    let _ = state.failure.try_set(error.human());
                }
            }
            let _ = state.loading.try_set(false);
            if replacing {
                let _ = state.stale.try_set(false);
                queue_microtask(results_into_view);
            }
        });
    }

    /// Начинает выдачу заново: сменились условия или сортировка.
    fn reload(&self, sort: i32) {
        self.generation.update(|value| *value += 1);
        self.stale.set(false);
        self.releases.set(Vec::new());
        self.page.set(0);
        self.has_more.set(true);
        self.loading.set(false);
        self.failure.set(String::new());
        self.requested.set(false);
        self.load(sort);
    }

    /// Новые условия без пустоты между выдачами.
    ///
    /// Прежние карточки остаются (приглушённые) до первой страницы новых, и
    /// та подменяет их целиком. Раньше `reload` сразу чистил список: сетка
    /// схлопывалась до заготовок, экран прыгал вверх, а при условиях,
    /// применяемых по касанию, это повторялось бы на каждом чипе. Ответы
    /// не гоняются: прежнее поколение отбрасывается в `load`.
    /// Вкладку перечитали у ядра: подпись и базовые условия — на месте.
    ///
    /// Условия сменились («Моя вкладка» сохранена заново) — выдача
    /// устарела: сбрасываем её, а первую страницу запросит эффект показанной
    /// вкладки. Если человек сам довёл условия до сохранённых (снял чип и
    /// нажал «Сохранить»), выдача уже верна и остаётся.
    fn adopt(&self, tab: &CatalogTab) {
        if self.label.try_get_untracked().as_ref() != Some(&tab.label) {
            let _ = self.label.try_set(tab.label.clone());
        }
        if self.base.try_get_untracked().as_ref() == Some(&tab.filter) {
            return;
        }
        let _ = self.base.try_set(tab.filter.clone());
        if self.filter.try_get_untracked().as_ref() == Some(&tab.filter) {
            return;
        }
        let _ = self.filter.try_set(tab.filter.clone());
        let _ = self.generation.try_update(|value| *value += 1);
        let _ = self.stale.try_set(false);
        let _ = self.releases.try_set(Vec::new());
        let _ = self.page.try_set(0);
        let _ = self.has_more.try_set(true);
        let _ = self.loading.try_set(false);
        let _ = self.failure.try_set(String::new());
        let _ = self.requested.try_set(false);
    }

    fn requery(&self, sort: i32) {
        self.generation.update(|value| *value += 1);
        self.stale
            .set(!self.releases.with_untracked(|value| value.is_empty()));
        self.page.set(0);
        self.has_more.set(true);
        self.loading.set(false);
        self.failure.set(String::new());
        self.requested.set(false);
        self.load(sort);
    }
}

/// Новая выдача встала на место прежней: если её начало уехало выше
/// экрана, подводим его под шапку. Ниже начала — середина чужого списка, и
/// читать его оттуда незачем. Фокус не трогаем: он в колонке фильтра.
fn results_into_view() {
    let Some(screen) = nav::active_screen() else {
        return;
    };
    let Ok(Some(body)) = screen.query_selector(".catalog-body") else {
        return;
    };
    let top = body.get_bounding_client_rect().top() - screen.get_bounding_client_rect().top();
    if top < 0.0 {
        let scrolled = f64::from(screen.scroll_top()) + top;
        screen.set_scroll_top(scrolled.max(0.0).round() as i32);
    }
}

/// Ключ, под которым хранится прокрутка вкладки каталога.
///
/// Вкладки живут внутри одного экрана, поэтому позиция каждой снимается тем
/// же механизмом, что и позиция экрана, — просто под своим ключом.
fn scroll_key(tab: &str) -> String {
    format!("catalog:{tab}")
}

#[component]
pub fn Catalog() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let commands = expect_context::<Commands>();

    let tabs = RwSignal::new(Vec::<TabState>::new());
    let active = RwSignal::new(String::new());
    let sort = RwSignal::new(0_i32);
    let filters_open = RwSignal::new(false);
    let dictionaries = RwSignal::new(Dictionaries::default());
    // Справочник озвучек живёт на экране, а не в панели: панель пересоздаётся
    // при смене вкладки, а 392 записи по сети тянуть заново незачем.
    let voiceovers = RwSignal::new(Vec::<Voiceover>::new());
    let failure = RwSignal::new(String::new());
    // Идентификатор вкладки, которую сейчас настраивают.
    let editing = RwSignal::new(None::<String>);

    // Уже 1200 фильтр — шторка, и на телефоне тоже. Признак «панель
    // открыта» хранится только для колонки широкого окна; шторку при
    // запуске не открываем.
    let sheet = media_signal(SHEET_QUERY);
    let dialog_open = RwSignal::new(false);
    let docked = Signal::derive(move || filters_open.get() && !sheet.get());
    // Фильтр, заказанный с другого экрана (кнопка в строке поиска, F5):
    // шторкой там, где фильтр — шторка, иначе колонкой.
    Effect::new(move |previous: Option<u32>| {
        let ticket = commands.filters.get();
        if previous.is_some_and(|was| was != ticket) {
            if sheet.get_untracked() {
                dialog_open.set(true);
            } else if !filters_open.get_untracked() {
                filters_open.set(true);
                bridge::remember_filters_open(true);
            }
        }
        ticket
    });
    // Окно расширили со шторкой — закрываем её: на новой ширине у фильтра
    // своё место. Черновик шторки при этом не применяется.
    Effect::new(move |_| {
        if !sheet.get() && dialog_open.get_untracked() {
            dialog_open.set(false);
        }
    });

    // Перечитывает список вкладок у ядра, сохраняя уже загруженные выдачи:
    // «Моя вкладка» появляется и исчезает по ходу работы, а ронять из-за
    // этого догруженные страницы остальных вкладок незачем.
    let refresh_tabs = move || {
        leptos::task::spawn_local(async move {
            match bridge::catalog_tabs().await {
                Ok(loaded) => {
                    // Известная вкладка обновляется на месте: её состояние
                    // уже держат панель выдачи и кнопка в полосе (`<For>` по
                    // идентификатору), и новый экземпляр они бы не увидели —
                    // запись шла бы в один, а показ в другой.
                    let Some(before) = tabs.try_with_untracked(|list| {
                        list.iter()
                            .map(|state| state.tab.id.clone())
                            .collect::<Vec<_>>()
                    }) else {
                        return;
                    };
                    let states: Vec<TabState> = loaded
                        .into_iter()
                        .map(|tab| {
                            let known = tabs
                                .try_with_untracked(|list| {
                                    list.iter().find(|state| state.tab.id == tab.id).cloned()
                                })
                                .flatten();
                            match known {
                                Some(state) => {
                                    state.adopt(&tab);
                                    state
                                }
                                None => TabState::new(tab),
                            }
                        })
                        .collect();
                    let same = before.len() == states.len()
                        && before
                            .iter()
                            .zip(&states)
                            .all(|(id, state)| *id == state.tab.id);
                    // Выбранной вкладки может уже не быть: «Мою вкладку»
                    // могли убрать — и между запусками, и только что.
                    let Some(chosen) = active.try_get_untracked() else {
                        return;
                    };
                    if !states.iter().any(|state| state.tab.id == chosen) {
                        let _ = active.try_set(
                            states
                                .iter()
                                .find(|state| state.tab.id == "last")
                                .or_else(|| states.first())
                                .map(|state| state.tab.id.clone())
                                .unwrap_or_default(),
                        );
                    }
                    // Состав не изменился — список не трогаем: запись в
                    // `tabs` будит всех его читателей без сравнения.
                    if !same {
                        let _ = tabs.try_set(states);
                    }
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
        });
    };

    // Настройки и вкладки — один раз на жизнь экрана. Экраны не
    // размонтируются, перезапрашивать при каждом показе незачем.
    Effect::new(move |previous: Option<()>| {
        if previous.is_some() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(saved) = bridge::catalog_settings().await {
                let _ = sort.try_set(saved.sort);
                let _ = filters_open.try_set(saved.filters_open);
                if !saved.tab.is_empty() {
                    let _ = active.try_set(saved.tab);
                }
            }
            refresh_tabs();
        });
        // Справочники нужны полосе условий, а не только панели: без них
        // «status_id=2» нечем подписать.
        leptos::task::spawn_local(async move {
            if let Ok(loaded) = bridge::dictionaries().await {
                let _ = dictionaries.try_set(loaded);
            }
        });
    });

    // Показанная вкладка — по идентификатору, а не по записи в `tabs`:
    // состояние вкладки с тем же идентификатором одно на всю жизнь экрана
    // (`refresh_tabs` обновляет его на месте), и читателям незачем
    // просыпаться, когда список перечитали. Иначе панель фильтра
    // пересоздавалась на «Сохранить как мою вкладку» и теряла черновик.
    let shown_id = Memo::new(move |_| {
        let id = active.get();
        tabs.with(|list| list.iter().any(|state| state.tab.id == id))
            .then_some(id)
    });
    let current = move || {
        let id = shown_id.get()?;
        tabs.with_untracked(|list| list.iter().find(|state| state.tab.id == id).cloned())
    };

    // Первая страница активной вкладки. Соседние вкладки не трогаем: девять
    // запросов на открытие каталога — это девять лишних.
    Effect::new(move |_| {
        if let Some(state) = current()
            && !state.requested.get()
        {
            state.load(sort.get_untracked());
        }
    });

    // Догрузка по прокрутке самого экрана: считаем расстояние до конца,
    // а не факт видимости маркера.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            // Страница упала — прокрутка её не повторяет: каждое событие
            // снимало бы плашку ошибки и слало тот же запрос заново.
            // Повтор — кнопкой плашки.
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && let Some(state) = current()
                && state.failure.with_untracked(String::is_empty)
            {
                state.load(sort.get_untracked());
            }
        });
    }

    // Возврат позиции вкладки — микрозадачей после обновления разметки.
    //
    // Не в самом эффекте: атрибут `hidden` панелей обновляет свой эффект, и
    // порядок между ними не гарантирован. Померили: восстановление успевало
    // раньше, находило карточку с тем же идентификатором в ещё показанной
    // соседней вкладке (один релиз попадает в несколько) и уводило список на
    // пол-экрана.
    //
    // Именно микрозадача, а не `requestAnimationFrame`: кадры не идут, пока
    // окно перекрыто другим, — а самопроверка гоняет приложение именно так.
    // С rAF восстановление не срабатывало вовсе, и это было видно только
    // по логу.
    Effect::new(move |_| {
        let id = active.get();
        if id.is_empty() {
            return;
        }
        queue_microtask(move || {
            if let Some(screen) = nav::active_screen() {
                nav::restore(&scroll_key(&id), &screen);
            }
        });
    });

    let select = move |id: String| {
        let previous = active.get_untracked();
        if previous == id {
            return;
        }
        // Снимать позицию надо до переключения: у скрытого содержимого нет
        // раскладки, и `scrollTop` там уже нулевой.
        nav::capture_for(&scroll_key(&previous));
        bridge::remember_tab(id.clone());
        active.set(id);
    };

    let apply = move || {
        if let Some(state) = current() {
            state.reload(sort.get_untracked());
        }
    };
    // Условия из фильтра: прежняя выдача стоит, пока не пришла новая.
    let requery = move || {
        if let Some(state) = current() {
            state.requery(sort.get_untracked());
        }
    };
    // Сколько своих условий стоит поверх вкладки — счётчик в «Фильтре».
    let conditions = Memo::new(move |_| {
        current()
            .map(|state| {
                let (filter, base) = (state.filter.get(), state.base.get());
                dictionaries.with(|dict| condition_chips(&filter, &base, dict).len())
            })
            .unwrap_or(0)
    });

    // «Обновить» из меню приложения, по Cmd+R и жестом на телефоне.
    commands.on_refresh(move || {
        if let Some(state) = current() {
            state.reload(sort.get_untracked());
        }
    });

    let open_random = move || {
        leptos::task::spawn_local(async move {
            if let Ok(Some(release)) = bridge::random_release().await {
                // Помеченный экран: у него есть «Ещё случайный», и повторный
                // бросок заменяет его, а не кладёт поверх.
                nav.open_random_release(release);
            }
        });
    };

    Effect::new(move |previous: Option<u32>| {
        let ticket = commands.random.get();
        if previous.is_some_and(|was| was != ticket) {
            open_random();
        }
        ticket
    });

    // Порядок выдачи выбирают в фильтре, первой строкой условий (DESIGN.md,
    // «Вкладки и фильтр»); здесь он нужен только подписи вкладки. У API это
    // одно число: остаток от деления на четыре — измерение, «плюс четыре» —
    // обратное направление (`bridge::sort_from_code`).
    let dimension = Signal::derive(move || sort.get().rem_euclid(4));
    // Полная подпись текущего порядка из словаря ядра: «По дате обновления,
    // сначала новые». Своей таблицы подписей здесь нет — они принадлежат
    // ядру (ADR-002), а мы только разбираем строку надвое.
    let full_label = move || {
        let code = sort.get();
        dictionaries.with(|dict| {
            dict.sorts
                .iter()
                .find(|choice| choice.value == code)
                .map(|choice| choice.label.clone())
                .unwrap_or_default()
        })
    };

    // Смена порядка: он один на весь каталог, и устаревают от неё все
    // вкладки разом.
    let set_sort = move |code: i32| {
        sort.set(code);
        bridge::remember_sort(code);
        // Перезапрашиваем только показанную вкладку — остальные догрузятся
        // при переходе.
        tabs.with_untracked(|list| {
            for state in list {
                state.requested.set(false);
                state.generation.update(|value| *value += 1);
                state.releases.set(Vec::new());
                state.page.set(0);
                state.has_more.set(true);
            }
        });
        apply();
    };
    let on_sort = Callback::new(set_sort);

    // Порядок не по умолчанию виден и при закрытом фильтре: значком у
    // «ползунков» и словами в имени кнопки. Иначе каталог, открытый через
    // неделю «по году, сначала старые», ничем не объяснял свою выдачу —
    // счётчик считает только условия, а «Сбросить» порядок не трогает.
    let sort_note = Memo::new(move |_| {
        if sort.get() == 0 {
            return None;
        }
        Some(full_label())
    });
    let filter_name = move || filter_button_name(conditions.get(), sort_note.get().as_deref());

    // Значок фильтра в начале ряда вкладок. Ниже 1200 он открывает шторку,
    // от 1200 — переключает колонку рядом с выдачей.
    let toggle_filters = move || {
        // Шторка не трогает признак «панель открыта»: это настольная
        // настройка, и возвращаться на широкое окно человек должен с тем,
        // что там оставил.
        if sheet.get_untracked() {
            dialog_open.set(true);
            return;
        }
        let open = !filters_open.get_untracked();
        filters_open.set(open);
        bridge::remember_filters_open(open);
    };

    view! {
        // `data-sort` — зацепка самопроверки: порядок выдачи больше не
        // написан на экране, пока фильтр закрыт.
        <div class="stack catalog" data-sort=move || sort.get().to_string()>
            // От 1200 с открытым фильтром экран — две панели (DESIGN.md версии
            // 2, «Layout»; макет — `alld.html`): в основной — ряд вкладок и
            // выдача, во второй — фильтр. Поэтому вкладки лежат внутри тела.
            <div class="catalog-body" class:catalog-body--filters=move || docked.get()>
                <div class="catalog-main">
                    <div class="catalog-tabs">
                        // Ряд вкладок со значком фильтра в начале (DESIGN.md,
                        // «Вкладки и фильтр»): отдельного ряда управления у каталога
                        // нет, порядок выдачи живёт в фильтре.
                        <div class="catalog-tabrow">
                            <button
                                class="catalog-filter"
                                type="button"
                                data-filter="catalog"
                                aria-label=filter_name
                                title=filter_name
                                // Ниже 1200 это открытие шторки, а не переключатель
                                // колонки: нажатого состояния у неё нет.
                                aria-pressed=move || {
                                    if sheet.get() {
                                        None
                                    } else if filters_open.get() {
                                        Some("true")
                                    } else {
                                        Some("false")
                                    }
                                }
                                on:click=move |_| toggle_filters()
                            >
                                <Icon name="sliders-horizontal" size=IconSize::Lg />
                                <Show when=move || { conditions.get() > 0 }>
                                    <span class="counter" aria-hidden="true">{move || conditions.get()}</span>
                                </Show>
                                // Свой порядок выдачи: стрелка направления в
                                // углу значка. Словами — в имени кнопки.
                                <Show when=move || sort.get() != 0>
                                    <span class="catalog-filter-sort" aria-hidden="true">
                                        <Icon
                                            name=Signal::derive(move || {
                                                sort_icon(!bridge::sort_from_code(sort.get()).1)
                                            })
                                            size=IconSize::Xs
                                        />
                                    </span>
                                </Show>
                            </button>
                            // До ответа со вкладками — заготовка полосы, а не пустота
                            // (`docs/archive/UX-PASS-2.md`, 1.11): скелетон с первого
                            // кадра, в том же ряду — ряд не прыгает, когда вкладки
                            // приехали.
                            <Show when=move || tabs.with(Vec::is_empty) && failure.with(String::is_empty)>
                                <div class="skeleton-tabs" aria-hidden="true">
                                    {(0..4).map(|_| view! { <div class="skeleton skeleton-tab"></div> }).collect_view()}
                                </div>
                            </Show>
                            <CatalogTabs
                                tabs=tabs
                                active=active
                                on_select=Callback::new(select)
                                on_configure=Callback::new(move |id: String| editing.set(Some(id)))
                            />
                        </div>
                        // Пояснение вкладки — только читалке (DESIGN.md, «Каталог»: под
                        // рядом вкладок сразу сетка). Порядок выдачи назван в фильтре.
                        <p class="sr-only catalog-subtitle">
                            {move || {
                                current()
                                    .map(|state| {
                                        // «Последнее» — все релизы без фильтра, «недавние»
                                        // они только при порядке по обновлению. При
                                        // другом порядке подпись говорит, что видно на
                                        // деле (F7, `docs/ux/`): «Все релизы по рейтингу».
                                        if state.tab.id == "last" && dimension.get() != 0 {
                                            let label = full_label();
                                            format!("Все релизы {}", lower_first(measure_of(&label)))
                                                .trim_end()
                                                .to_string()
                                        } else {
                                            state.tab.subtitle.clone()
                                        }
                                    })
                                    .unwrap_or_default()
                            }}
                        </p>
                    </div>

                    // «Моя вкладка» — единственная вкладка, которой нет у сервера:
                    // её содержимое человек задал сам и через месяц не вспомнит, чем.
                    // Подсказка появляется только на ней и закрывается навсегда.
                    <Show when=move || current().is_some_and(|state| state.tab.custom)>
                        <Hint
                            id="my-tab"
                            text="«Моя вкладка» — это сохранённые условия фильтра, а не \
                                  раздел сервера. Она живёт на этом устройстве; \
                                  изменить или убрать её можно кнопкой «⋯» на самой \
                                  вкладке."
                        />
                    </Show>

                    // Ряда управления у каталога нет: фильтр — значком в ряду вкладок,
                    // порядок — в фильтре. «Случайный» и «Обновить» ушли раньше (F8,
                    // `docs/ux/`): плиткой «Обзора» и ⌘⇧R, ⌘R, меню и жестом.

                    <Show when=move || current().is_some()>
                        {move || {
                            let state = current().expect("проверено Show");
                            let chips = Signal::derive({
                                let state = state.clone();
                                move || {
                                    let (filter, base) = (state.filter.get(), state.base.get());
                                    dictionaries.with(|dict| condition_chips(&filter, &base, dict))
                                }
                            });
                            let for_removal = state.clone();
                            view! {
                                <Show when=move || !chips.with(Vec::is_empty)>
                                    <div class="chip-bar">
                                        <For
                                            each=move || chips.get()
                                            key=|chip| chip.label.clone()
                                            children={
                                                let state = for_removal.clone();
                                                move |chip| {
                                                    let state = state.clone();
                                                    let clear = chip.clear;
                                                    view! {
                                                        <Chip
                                                            label=chip.label
                                                            on_remove=Callback::new(move |()| {
                                                                let base = state.base.get_untracked();
                                                                state
                                                                    .filter
                                                                    .update(|filter| clear(filter, &base));
                                                                state.reload(sort.get_untracked());
                                                            })
                                                        />
                                                    }
                                                }
                                            }
                                        />
                                    </div>
                                </Show>
                            }
                        }}
                    </Show>

                    <div class="catalog-results">
                        <Show when=move || !failure.with(|value| value.is_empty())>
                            {move || {
                                view! {
                                    <ErrorState
                                        message=failure
                                        on_retry=Callback::new(move |()| {
                                            failure.set(String::new());
                                            refresh_tabs();
                                        })
                                    />
                                }
                            }}
                        </Show>
                        <Show when=move || tabs.with(Vec::is_empty) && failure.with(String::is_empty)>
                            <SkeletonGrid />
                        </Show>
                        // Панели всех вкладок смонтированы разом, показана одна.
                        // Пересоздавать их нельзя: якорь прокрутки нужен уже
                        // в момент возврата, а заново отрисованного содержимого
                        // в этот момент ещё нет — так вкладка и уезжала на пол-экрана.
                        <For
                            each=move || tabs.get()
                            key=|state| state.tab.id.clone()
                            children=move |state| {
                                let id = state.tab.id.clone();
                                let shown = Signal::derive(move || active.get() == id);
                                let stale = state.stale;
                                view! {
                                    <div
                                        class="catalog-panel"
                                        hidden=move || !shown.get()
                                        aria-busy=move || stale.get().then_some("true")
                                    >
                                        <Results state=state sort=sort />
                                    </div>
                                }
                            }
                        />
                    </div>

                </div>

                <Show when=move || docked.get()>
                    {move || {
                        current()
                            .map(|state| {
                                view! {
                                    <FilterPanel
                                        state=state
                                        dictionaries=dictionaries
                                        voiceovers=voiceovers
                                        live=true
                                        sort=sort
                                        on_sort=on_sort
                                        on_apply=Callback::new(move |()| requery())
                                        on_reset=Callback::new(move |()| requery())
                                        on_tabs_changed=Callback::new(move |()| refresh_tabs())
                                        on_close=Callback::new(move |()| {
                                            filters_open.set(false);
                                            bridge::remember_filters_open(false);
                                        })
                                    />
                                }
                            })
                    }}
                </Show>
            </div>

            <Show when=move || dialog_open.get() && sheet.get()>
                {move || {
                    current()
                        .map(|state| {
                            view! {
                                <FilterDialog
                                    state=state
                                    dictionaries=dictionaries
                                    voiceovers=voiceovers
                                    open=dialog_open
                                    sort=sort
                                    on_sort=on_sort
                                    on_apply=Callback::new(move |()| requery())
                                    on_tabs_changed=Callback::new(move |()| refresh_tabs())
                                />
                            }
                        })
                }}
            </Show>

            <MyTabDialog
                open=editing
                tabs=tabs
                on_done=Callback::new(move |()| {
                    editing.set(None);
                    refresh_tabs();
                })
            />
        </div>
    }
}

/// Бывший экран фильтра в стеке (`nav::Screen::Filters`).
///
/// Фильтр на телефоне теперь шторка, как и на среднем окне (ADR-018,
/// правка 2026-11-09), и на стек этот экран больше никто не кладёт. Ветка в
/// `shell.rs` и вариант `Screen::Filters` остаются до уборки каркаса; если
/// экран всё же оказался в стеке, он отправляет назад, в каталог.
#[component]
pub fn CatalogFilters() -> impl IntoView {
    let nav = expect_context::<Nav>();
    view! {
        <div class="stack catalog-filters">
            <EmptyState
                title="Фильтр открывается из каталога"
                hint="Вернитесь в каталог и нажмите «Фильтр» над выдачей."
                action="Вернуться в каталог"
                on_action=Callback::new(move |()| {
                    nav.go_back();
                })
            />
        </div>
    }
}

/// Фильтр шторкой ниже 1200 px — на среднем окне и на телефоне.
///
/// Модальная шторка на всю высоту, снизу, со скруглением `xl` сверху и
/// подвалом «Сбросить» / «Показать» (DESIGN.md, «Панель условий
/// каталога»). Нижней панели телефона под ней не видно: `showModal`
/// кладёт шторку в верхний слой поверх всего. Он же даёт подложку,
/// ловушку фокуса и Escape (`cancel`). Escape на странице формы — шаг к
/// сводке, а не выход: его ловит сама форма и гасит всплытие, а `cancel`
/// здесь подстраховывает тот же шаг через кнопку `[data-back-step]`;
/// системная «назад» Android идёт тем же путём (`main.rs`, `close_overlay`).
#[component]
fn FilterDialog(
    state: TabState,
    dictionaries: RwSignal<Dictionaries>,
    voiceovers: RwSignal<Vec<Voiceover>>,
    open: RwSignal<bool>,
    sort: RwSignal<i32>,
    on_sort: Callback<i32>,
    on_apply: Callback<()>,
    on_tabs_changed: Callback<()>,
) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
        }
    });
    // Фокус возвращается на кнопку, которая открыла шторку.
    on_cleanup(|| {
        queue_microtask(|| {
            if let Ok(Some(button)) =
                document().query_selector(".screen:not([hidden]) [data-filter=\"catalog\"]")
                && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = button.focus();
            }
        });
    });
    let close = move || {
        if let Some(dialog) = dialog.get_untracked() {
            dialog.close();
        }
    };
    view! {
        <dialog
            class="filters-dialog"
            node_ref=dialog
            aria-label="Фильтр каталога"
            on:close=move |_| {
                let _ = open.try_set(false);
            }
            on:cancel=move |event: web_sys::Event| {
                // Страница формы открыта — шаг назад вместо закрытия.
                if let Some(dialog) = dialog.get_untracked()
                    && let Ok(Some(step)) = dialog.query_selector("[data-back-step]")
                    && let Ok(step) = step.dyn_into::<web_sys::HtmlElement>()
                {
                    event.prevent_default();
                    step.click();
                }
            }
            // Щелчок по подложке закрывает: событие приходит на сам
            // `<dialog>`, когда попали мимо содержимого.
            on:click=move |event: web_sys::MouseEvent| {
                let dialog: Option<web_sys::HtmlDialogElement> = dialog.get_untracked();
                if let (Some(dialog), Some(target)) = (dialog, event.target())
                    && dialog.is_same_node(target.dyn_ref::<web_sys::Node>())
                {
                    dialog.close();
                }
            }
        >
            <span class="filters-handle" aria-hidden="true"></span>
            <FilterPanel
                state=state
                dictionaries=dictionaries
                voiceovers=voiceovers
                sort=sort
                on_sort=on_sort
                on_apply=Callback::new(move |()| {
                    on_apply.run(());
                    close();
                })
                on_reset=on_apply
                on_tabs_changed=on_tabs_changed
                on_close=Callback::new(move |()| close())
            />
        </dialog>
    }
}

/// Настройка «Моей вкладки»: переименовать или убрать.
///
/// Отдельный диалог, а не `components::Dialog`: там подтверждение действия,
/// а здесь поле ввода.
#[component]
fn MyTabDialog(
    open: RwSignal<Option<String>>,
    tabs: RwSignal<Vec<TabState>>,
    on_done: Callback<()>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Dialog>::new();
    let name = RwSignal::new(String::new());
    let toasts = expect_context::<crate::components::Toasts>();
    let problem = RwSignal::new(String::new());

    Effect::new(move |_| {
        let Some(element) = node.get() else { return };
        match open.get() {
            Some(id) => {
                let label = tabs.with_untracked(|list| {
                    list.iter()
                        .find(|state| state.tab.id == id)
                        .map(|state| state.label.get_untracked())
                        .unwrap_or_default()
                });
                name.set(label);
                let _ = element.show_modal();
            }
            None => element.close(),
        }
    });

    let filter_of = move || {
        let id = open.get_untracked()?;
        tabs.with_untracked(|list| {
            list.iter()
                .find(|state| state.tab.id == id)
                .map(|state| state.filter.get_untracked())
        })
    };

    let save = move || {
        let title = name.get_untracked().trim().to_string();
        let Some(filter) = filter_of() else { return };
        if title.is_empty() {
            problem.set("Назовите вкладку — так она подписана в каталоге.".into());
            return;
        }
        leptos::task::spawn_local(async move {
            match bridge::set_my_tab(Some(title), Some(filter)).await {
                Ok(_) => {
                    let _ = problem.try_set(String::new());
                    on_done.try_run(());
                }
                Err(error) => {
                    let _ = problem.try_set(error.human());
                }
            }
        });
    };
    // Удаление — с «Отменить» в тосте, а не бесследно: набор условий
    // собирали руками (DESIGN.md «Отменяй, а не подтверждай»).
    let remove = move || {
        let title = name.get_untracked().trim().to_string();
        let filter = filter_of();
        leptos::task::spawn_local(async move {
            match bridge::set_my_tab(None, None).await {
                Ok(_) => {
                    on_done.try_run(());
                    let undo = Callback::new(move |()| {
                        let (title, filter) = (title.clone(), filter.clone());
                        leptos::task::spawn_local(async move {
                            match bridge::set_my_tab(Some(title), filter).await {
                                Ok(_) => {
                                    on_done.try_run(());
                                }
                                Err(error) => toasts.failure("Вкладка не вернулась", &error),
                            }
                        });
                    });
                    toasts.show("Вкладка убрана", Some(undo));
                }
                Err(error) => {
                    let _ = problem.try_set(error.human());
                }
            }
        });
    };

    view! {
        <dialog class="dialog" node_ref=node on:close=move |_| open.set(None)>
            <h2 class="dialog-title">"Моя вкладка"</h2>
            <p class="muted">"Условия берутся из панели фильтров этой вкладки."</p>
            <div class="field">
                <label class="field-label" for="catalog-my-tab-name">"Название"</label>
                <input
                    class="input"
                    id="catalog-my-tab-name"
                    type="text"
                    // Пробел-заглушка: по `:placeholder-shown` подпись поля
                    // лежит на месте текста, пока оно пустое (`.field`).
                    placeholder=" "
                    aria-invalid=move || if problem.with(|value| value.is_empty()) { "false" } else { "true" }
                    prop:value=move || name.get()
                    on:input=move |event| {
                        if let Some(input) = event_target::<web_sys::HtmlInputElement>(&event) {
                            name.set(input.value());
                        }
                    }
                />
            </div>
            <p class="error comment-error" role="alert">{move || problem.get()}</p>
            <div class="dialog-actions dialog-actions--wide">
                <button class="btn btn--primary" type="button" on:click=move |_| save()>
                    "Сохранить"
                </button>
                <button class="btn btn--danger" type="button" on:click=move |_| remove()>
                    "Убрать вкладку"
                </button>
                <button
                    class="btn btn--ghost"
                    type="button"
                    on:click=move |_| open.set(None)
                >
                    "Отмена"
                </button>
            </div>
        </dialog>
    }
}

/// Цель события, приведённая к нужному типу.
fn event_target<T: wasm_bindgen::JsCast>(event: &web_sys::Event) -> Option<T> {
    use wasm_bindgen::JsCast;
    event
        .target()
        .and_then(|target| target.dyn_into::<T>().ok())
}

/// Вкладки каталога.
///
/// Не `components::Tabs`: у каждой вкладки есть контекстное меню по правому
/// клику — так в оригинале настраивается «Моя вкладка» (там долгое нажатие).
///
/// Прокрутку полосы, градиент у края и подводку выбранной вкладки держит
/// общий `components::TabStrip`: вкладки на телефоне в полосу могут не
/// влезть, и это одно и то же поведение во всех разделах — раньше оно было
/// только здесь.
#[component]
fn CatalogTabs(
    tabs: RwSignal<Vec<TabState>>,
    active: RwSignal<String>,
    on_select: Callback<String>,
    on_configure: Callback<String>,
) -> impl IntoView {
    view! {
        <TabStrip
            label="Разделы каталога"
            active=active
            count=Signal::derive(move || tabs.with(Vec::len))
        >
            <For
                each=move || tabs.get()
                key=|state| state.tab.id.clone()
                children=move |state| {
                    let id = state.tab.id.clone();
                    let selected = {
                        let id = id.clone();
                        Signal::derive(move || active.get() == id)
                    };
                    let pick = id.clone();
                    let menu = id.clone();
                    let custom = state.tab.custom;
                    let label = state.label;
                    view! {
                        <span class="tab-slot">
                            <button
                                class="tab"
                                role="tab"
                                type="button"
                                aria-selected=move || if selected.get() { "true" } else { "false" }
                                tabindex=move || if selected.get() { "0" } else { "-1" }
                                on:click=move |_| on_select.run(pick.clone())
                                on:contextmenu={
                                    let menu = menu.clone();
                                    move |event: web_sys::MouseEvent| {
                                        if custom {
                                            event.prevent_default();
                                            on_configure.run(menu.clone());
                                        }
                                    }
                                }
                            >
                                {move || label.get()}
                            </button>
                            // Кнопка, а не только правый клик: действие,
                            // доступное лишь мышью, — не действие (DESIGN.md).
                            <Show when=move || custom>
                                <button
                                    class="tab-more"
                                    type="button"
                                    aria-label="Настроить мою вкладку"
                                    on:click={
                                        let menu = menu.clone();
                                        move |_| on_configure.run(menu.clone())
                                    }
                                >
                                    <Icon name="dots-three" size=IconSize::Sm />
                                </button>
                            </Show>
                        </span>
                    }
                }
            />
        </TabStrip>
    }
}

/// Сетка карточек с догрузкой.
#[component]
fn Results(state: TabState, sort: RwSignal<i32>) -> impl IntoView {
    let nav = expect_context::<Nav>();

    let releases = state.releases;
    let loading = state.loading;
    let failure = state.failure;
    let has_more = state.has_more;
    // Стоит ли поверх вкладки хоть одно своё условие. Сравниваем с условиями
    // самой вкладки, а не с пустым фильтром: «Онгоинги» — это тоже условия,
    // но не те, что выбрал человек, и сбрасывать их некуда.
    let base = state.base;
    let filter = state.filter;
    let filtered = Memo::new(move |_| filter.with(|filter| base.with(|base| filter != base)));
    // Пусто ли — одним значением: `.get()` ради `is_empty` клонировал бы
    // всю выдачу на каждую пришедшую страницу, по разу на читателя.
    let empty = Memo::new(move |_| releases.with(Vec::is_empty));
    // Через `StoredValue`: обработчики внутри `Show` обязаны быть `Fn`,
    // а замыкание, забирающее состояние с собой, — только `FnOnce`.
    let state = StoredValue::new(state);
    let load = move || state.with_value(|state| state.load(sort.get_untracked()));
    // Тот же сброс, что у панели фильтров: вернуть условия вкладки и
    // перезапросить. Полосу чипов это чистит само — она считается от них же.
    let reset = move || {
        state.with_value(|state| {
            state.filter.set(state.base.get_untracked());
            state.reload(sort.get_untracked());
        });
    };

    view! {
        <Show when=move || !failure.with(|value| value.is_empty())>
            {move || {
                view! {
                    <ErrorState message=failure on_retry=Callback::new(move |()| load()) />
                }
            }}
        </Show>

        <Show when=move || empty.get() && loading.get()>
            <SkeletonGrid />
        </Show>

        // Пустая выдача с условиями и без них — разные вещи: в первом случае
        // выход есть и он один, во втором пусто у самого API.
        <Show when=move || {
            empty.get() && !loading.get() && failure.with(String::is_empty) && filtered.get()
        }>
            <EmptyState
                title="Ничего не нашлось"
                hint="Под все условия сразу ничего не подошло. Полоса над выдачей \
                      показывает их все — снимите часть или сбросьте разом."
                action="Сбросить условия"
                on_action=Callback::new(move |()| reset())
            />
        </Show>

        <Show when=move || {
            empty.get() && !loading.get() && failure.with(String::is_empty) && !filtered.get()
        }>
            <EmptyState
                title="Ничего не нашлось"
                hint="В этом разделе сейчас пусто. Так бывает ночью в день выхода \
                      новой серии — каталог обновляется раз в несколько часов."
                action="В Обзор"
                on_action=Callback::new(move |()| nav.select(crate::nav::Tab::Overview))
            />
        </Show>

        // Окно на длинной выдаче — `ReleaseGrid`.
        <ReleaseGrid
            // Сам сигнал, а не производный от него: у производного и
            // `track`, и `with_untracked` клонировали бы всю выдачу.
            items=releases
            card=move |release| {
                view! {
                    <ReleaseCard
                        release=release
                        on_open=Callback::new(move |release| nav.open_release(release))
                    />
                }
            }
        />

        <crate::components::LoadMore
            more=Signal::derive(move || has_more.get() && !empty.get())
            loading=Signal::derive(move || loading.get() && !empty.get())
            on_more=Callback::new(move |()| load())
        />

        <Show when=move || !has_more.get() && !empty.get()>
            <p class="muted">"Это конец выдачи."</p>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::{filter_aria, filter_button_name, sort_aria, sort_icon};

    #[test]
    fn filter_button_names_custom_order() {
        assert_eq!(filter_button_name(0, None), "Фильтр");
        assert_eq!(filter_button_name(2, None), "Фильтр: 2 условия");
        assert_eq!(
            filter_button_name(0, Some("По году, сначала старые")),
            "Фильтр. Порядок: по году, сначала старые"
        );
        assert_eq!(
            filter_button_name(3, Some("По рейтингу, сначала высокий")),
            "Фильтр: 3 условия. Порядок: по рейтингу, сначала высокий"
        );
        assert_eq!(
            filter_button_name(1, Some("")),
            "Фильтр: 1 условие. Порядок выдачи изменён"
        );
    }

    #[test]
    fn sort_button_names_field_and_direction() {
        assert_eq!(
            sort_aria("По дате обновления", true),
            "Сортировка: по дате обновления, по убыванию"
        );
        assert_eq!(
            sort_aria("По году", false),
            "Сортировка: по году, по возрастанию"
        );
        assert_eq!(sort_icon(true), "sort-descending");
        assert_eq!(sort_icon(false), "sort-ascending");
    }

    #[test]
    fn filter_button_says_how_many_conditions() {
        assert_eq!(filter_aria(0), "Фильтр");
        assert_eq!(filter_aria(1), "Фильтр: 1 условие");
        assert_eq!(filter_aria(3), "Фильтр: 3 условия");
        assert_eq!(filter_aria(5), "Фильтр: 5 условий");
    }
}
