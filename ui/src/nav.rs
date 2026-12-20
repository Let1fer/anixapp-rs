//! Навигация: у каждой вкладки свой стек экранов (ADR-011).
//!
//! Экраны не размонтируются при уходе — поэтому возврат не перезапрашивает
//! список и не теряет позицию. Всё, что имеет побочные эффекты, обязано
//! спрашивать `Screen::active`.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{Collection, Release};

/// Разделы приложения. Порядок здесь — порядок в рейке навигации.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Overview,
    Catalog,
    Schedule,
    Search,
    Collections,
    Lists,
    Downloads,
    Profile,
    Settings,
}

pub const TABS: [Tab; 9] = [
    Tab::Overview,
    Tab::Catalog,
    Tab::Schedule,
    Tab::Search,
    Tab::Collections,
    Tab::Lists,
    Tab::Downloads,
    Tab::Profile,
    Tab::Settings,
];

impl Tab {
    pub fn id(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Catalog => "catalog",
            Tab::Schedule => "schedule",
            Tab::Search => "search",
            Tab::Collections => "collections",
            Tab::Lists => "lists",
            Tab::Downloads => "downloads",
            Tab::Profile => "profile",
            Tab::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Обзор",
            Tab::Catalog => "Каталог",
            Tab::Schedule => "Расписание",
            Tab::Search => "Поиск",
            Tab::Collections => "Коллекции",
            Tab::Lists => "Списки",
            Tab::Downloads => "Загрузки",
            Tab::Profile => "Профиль",
            Tab::Settings => "Настройки",
        }
    }

    /// Значок раздела (`icon.rs`, набор Material Symbols Rounded).
    ///
    /// Прежде здесь стояли символы шрифта (◈ ▦ ▤ ⌕ …): их рисует шрифт
    /// системы, на каждой платформе по-своему, а «Каталог» и «Расписание»
    /// были неотличимы (ревью 2026-10-28, D1). Девять разных значков одного
    /// штриха; «Расписание» и «Коллекции» — те же, что у плиток «Обзора».
    pub fn icon(self) -> &'static str {
        match self {
            Tab::Overview => "house",
            Tab::Catalog => "compass",
            Tab::Schedule => "calendar-blank",
            Tab::Search => "magnifying-glass",
            Tab::Collections => "stack",
            Tab::Lists => "bookmark-simple",
            Tab::Downloads => "download-simple",
            Tab::Profile => "user-circle",
            Tab::Settings => "gear-six",
        }
    }

    pub fn from_id(id: &str) -> Option<Tab> {
        TABS.into_iter().find(|tab| tab.id() == id)
    }
}

/// Какую полку «Обзора» показать целиком.
///
/// Полка сама по себе — тупик: увидел пять карточек, дальше некуда. За
/// «Показать все» стоит этот экран; выдачу он запрашивает сам, а не
/// получает из полки — иначе пришлось бы тащить её через стек и держать
/// два источника одних и тех же карточек.
///
/// Вариант здесь один, и это не недоделка: «Показать все» имеет смысл там,
/// где за полкой есть продолжение. У `discover/discussing` его нет — API
/// отдаёт ровно пять релизов и страниц не знает, — поэтому у «Обсуждают»
/// перехода нет вовсе: он открывал те же пять карточек, потеряв по дороге
/// причину обсуждения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfKind {
    /// `discover/watching` — страницами по 25.
    WatchingNow,
}

impl ShelfKind {
    pub fn title(self) -> &'static str {
        match self {
            ShelfKind::WatchingNow => "Смотрят сейчас",
        }
    }
}

/// Что показано на экране стека.
///
/// Релиз за `Box`: карточка растолстела до 280 байт, а `Entry` со `Screen`
/// внутри копируется на каждый переход и на каждую отрисовку стека.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Tab(Tab),
    Release(Box<Release>),
    Collection(Collection),
    /// Раздел коллекций целиком, положенный поверх стека.
    ///
    /// Слота в нижней панели у коллекций больше нет: пунктов там четыре, и
    /// ежедневный путь важнее. Заходят в них плиткой с «Обзора», и это шаг
    /// внутрь, а не смена раздела — «назад» возвращает туда, откуда пришли.
    /// Под мышью «Коллекции» остаются разделом бокового меню, и тот же
    /// экран живёт ещё и корнем своей вкладки: экраны не размонтируются
    /// (ADR-011), так что их два сразу — это норма.
    Collections,
    Shelf(ShelfKind),
    /// «Популярное»: четыре вкладки поверх `POST /filter` с `sort = 3`.
    ///
    /// Вложенный экран, а не вкладка панели: так же устроен оригинал —
    /// плитка супер-меню «Обзора» открывает `fragment_top_tabs` поверх
    /// стека, а не переключает раздел. Своего состояния в записи нет:
    /// вкладки и выдачу экран берёт у ядра сам.
    Popular,
    /// Чужой профиль поверх стека. Номером, а не объектом: ссылка
    /// `anixart://profile?id=` и автор комментария несут только его.
    Profile(i64),
    /// Все комментарии релиза или коллекции. Название несём с собой: экран
    /// комментариев живёт сам по себе и хозяина заново не запрашивает.
    Comments {
        of: Discussion,
        title: String,
    },
    /// Все части франшизы по порядку выхода (`docs/ux/V11.md`, № 1 и № 14):
    /// сюда ведут «Все N частей» со страницы релиза и строка франшизы из
    /// выдачи поиска. Имя и число несём с собой — заголовок нужен сразу;
    /// `here` — открытый релиз, его строка отмечена «Вы здесь».
    Franchise {
        id: i64,
        name: String,
        count: i64,
        here: Option<i64>,
    },
    /// Бывший экран фильтра каталога на телефоне. С правки ADR-018
    /// 2026-11-09 фильтр ниже 1200 px — модальная шторка, и этот экран на
    /// стек никто не кладёт. Вариант живёт, пока на него ссылается каркас
    /// (`shell.rs`: ветка экрана и `tabbar--hidden`); убрать вместе с ними.
    #[allow(dead_code)]
    Filters,
}

/// Запись стека. Ключ стабилен: экран не должен пересоздаваться.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub screen: Screen,
}

impl Screen {
    /// Есть ли у экрана своя крупная шапка.
    ///
    /// Релиз, страница коллекции и чужой профиль называют себя сами —
    /// героем во всю ширину. На телефоне это значит, что верхняя строка
    /// приложения повторяла бы название вторым кеглем: «тупо дублируется»
    /// (замечание пользователя). Поэтому у таких экранов строки нет вовсе,
    /// а «назад» плавает круглой кнопкой поверх содержимого, как в
    /// оригинале (`fragment_release`: `back` поверх постера). У остальных
    /// вложенных экранов — комментарии, полка «Показать все» — своего
    /// заголовка нет, и строка им нужна.
    pub fn has_own_header(&self) -> bool {
        matches!(
            self,
            Screen::Release(_) | Screen::Collection(_) | Screen::Profile(_)
        )
    }
}

impl Entry {
    pub fn title(&self) -> String {
        match &self.screen {
            Screen::Tab(tab) => tab.label().to_string(),
            Screen::Release(release) => release.title(),
            Screen::Collection(collection) => collection.title.clone(),
            Screen::Collections => Tab::Collections.label().to_string(),
            Screen::Shelf(kind) => kind.title().to_string(),
            Screen::Popular => "Популярное".to_string(),
            // Логин узнаётся только после запроса, а заголовок нужен сразу.
            Screen::Profile(_) => "Профиль".to_string(),
            Screen::Comments { .. } => "Комментарии".to_string(),
            Screen::Franchise { name, .. } if !name.trim().is_empty() => name.clone(),
            Screen::Franchise { .. } => "Франшиза".to_string(),
            Screen::Filters => "Фильтр".to_string(),
        }
    }
}

/// Что ищет пилюля шапки.
///
/// В оригинале (`fragment_tabs`) поиск в шапке ищет там, где стоишь: на
/// «Закладках» — по закладкам, а не по всему каталогу.
///
/// Признак объявлен здесь, а не в шапке: шапка спрашивает про вкладку, а
/// коллекции живут ещё и вложенным экраном (`Screen::Collections`), у
/// которого вкладка чужая. Подключает его `shell::Header` — до тех пор
/// признак никем не читается, и это не забытый код, а заготовленный
/// контракт.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchScope {
    /// Весь каталог: отдельный экран поиска.
    Releases,
    /// Показанный список — поле раскрывается прямо в шапке.
    List,
    /// Коллекции — тоже на месте.
    Collections,
}

impl Screen {
    /// Что ищет пилюля шапки, когда показан этот экран.
    ///
    /// По экрану, а не по вкладке: коллекции живут сразу двумя — разделом
    /// бокового меню и вложенным экраном поверх «Обзора», — а искать в них
    /// надо одинаково. По вкладке вложенный экран достался бы «Обзору»,
    /// и пилюля над коллекциями искала бы аниме.
    #[allow(dead_code)]
    pub fn search_scope(&self) -> SearchScope {
        match self {
            Screen::Tab(Tab::Lists) => SearchScope::List,
            Screen::Tab(Tab::Collections) | Screen::Collections => SearchScope::Collections,
            _ => SearchScope::Releases,
        }
    }
}

/// Позиция прокрутки: пиксели и якорь.
///
/// Пикселей мало: пока экран скрыт, окно могли изменить, а сетка `auto-fill`
/// пересобирает колонки — то же смещение показывает другое место.
#[derive(Debug, Clone, Default)]
struct Position {
    top: f64,
    anchor: Option<(String, f64)>,
    /// Вложенные области прокрутки: карусели и список серий.
    nested: Vec<(String, f64, f64)>,
}

thread_local! {
    static POSITIONS: RefCell<HashMap<String, Position>> = RefCell::new(HashMap::new());
    static FOCUS: RefCell<HashMap<String, web_sys::HtmlElement>> = RefCell::new(HashMap::new());
}

fn document() -> web_sys::Document {
    web_sys::window()
        .expect("окно есть всегда")
        .document()
        .expect("документ есть всегда")
}

/// Контейнер прокрутки показанного экрана.
pub fn active_screen() -> Option<web_sys::HtmlElement> {
    document()
        .query_selector(".screen[data-active=\"true\"]")
        .ok()
        .flatten()
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
}

/// Просил ли человек меньше движения (`prefers-reduced-motion: reduce`).
pub(crate) fn reduced_motion() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

fn elements(root: &web_sys::Element, selector: &str) -> Vec<web_sys::HtmlElement> {
    let mut found = Vec::new();
    if let Ok(list) = root.query_selector_all(selector) {
        for index in 0..list.length() {
            if let Some(element) = list
                .item(index)
                .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
            {
                found.push(element);
            }
        }
    }
    found
}

/// Снимает позицию под произвольным ключом.
///
/// Нужно вкладкам каталога: они живут внутри одного экрана, но у каждой своя
/// прокрутка, и механизм для неё тот же самый.
pub fn capture_for(key: &str) {
    capture(key);
}

/// Снимает позицию и фокус перед уходом с экрана.
///
/// Именно перед: у скрытого элемента нет раскладки, и `scroll_top` там уже
/// нулевой. По той же причине это не обработчик `scroll` — считать якорь на
/// каждое движение колеса незачем.
fn capture(key: &str) {
    let Some(screen) = active_screen() else {
        return;
    };
    let top = screen.scroll_top() as f64;

    let anchor = elements(&screen, "[data-anchor]")
        .into_iter()
        // Скрытое содержимое якорем быть не может: у него нет раскладки,
        // `offset_top` там нулевой. Внутри экрана скрытое есть — вкладки
        // каталога живут все сразу, показана одна.
        .filter(|node| node.offset_parent().is_some())
        .find(|node| (node.offset_top() + node.offset_height()) as f64 > top)
        .and_then(|node| {
            node.dataset()
                .get("anchor")
                .map(|id| (id, node.offset_top() as f64 - top))
        });

    let nested = elements(&screen, "[data-keep-scroll]")
        .into_iter()
        .filter_map(|node| {
            node.dataset()
                .get("keepScroll")
                .map(|name| (name, node.scroll_top() as f64, node.scroll_left() as f64))
        })
        .collect();

    POSITIONS.with(|positions| {
        positions.borrow_mut().insert(
            key.to_string(),
            Position {
                top,
                anchor,
                nested,
            },
        );
    });

    let focused = document()
        .active_element()
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        .filter(|node| screen.contains(Some(node)));
    FOCUS.with(|focus| match focused {
        Some(node) => {
            focus.borrow_mut().insert(key.to_string(), node);
        }
        None => {
            focus.borrow_mut().remove(key);
        }
    });
}

/// Возвращает позицию, фокус и вложенные прокрутки при показе экрана.
pub fn restore(key: &str, screen: &web_sys::HtmlElement) {
    let position = POSITIONS.with(|positions| positions.borrow().get(key).cloned());
    let Some(position) = position else {
        return;
    };

    // Сначала якорь: он переживает смену ширины окна, пиксели — нет.
    let target = position
        .anchor
        .as_ref()
        .and_then(|(id, offset)| {
            // Именно первый показанный: один и тот же релиз попадает в
            // несколько вкладок каталога, и совпадение якорей — норма.
            elements(screen, &format!("[data-anchor=\"{id}\"]"))
                .into_iter()
                .find(|node| node.offset_parent().is_some())
                .map(|node| (node.offset_top() as f64 - offset).max(0.0))
        })
        .unwrap_or(position.top);
    screen.set_scroll_top(target as i32);

    for (name, top, left) in &position.nested {
        if let Some(node) = screen
            .query_selector(&format!("[data-keep-scroll=\"{name}\"]"))
            .ok()
            .flatten()
            .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        {
            node.set_scroll_top(*top as i32);
            node.set_scroll_left(*left as i32);
        }
    }

    // Фокус переезжает вместе с экраном: на новом — в его начало, при
    // возврате — туда, откуда ушли.
    let saved = FOCUS.with(|focus| focus.borrow().get(key).cloned());
    let options = web_sys::FocusOptions::new();
    options.set_prevent_scroll(true);
    match saved.filter(|node| node.is_connected()) {
        Some(node) => node.focus_with_options(&options).ok(),
        None => screen.focus_with_options(&options).ok(),
    };
}

fn forget(key: &str) {
    POSITIONS.with(|positions| positions.borrow_mut().remove(key));
    FOCUS.with(|focus| focus.borrow_mut().remove(key));
}

/// Сколько экранов держим в одной вкладке.
const DEPTH_LIMIT: usize = 8;

thread_local! {
    static COUNTER: RefCell<u64> = const { RefCell::new(0) };
}

fn next_key() -> String {
    COUNTER.with(|counter| {
        let mut value = counter.borrow_mut();
        *value += 1;
        format!("screen-{value}")
    })
}

/// Чьи комментарии. Экран и разметка у релиза и коллекции одни — как и в
/// оригинале, где под ними один `fragment_comments`; разные только команды
/// моста, а сортировка у обеих одна (`CommentSort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discussion {
    Release(i64),
    Collection(i64),
}

/// Как пришли на показанный экран — от этого зависит, откуда он появится.
///
/// Вглубь стека новый экран въезжает справа, назад — прежний возвращается
/// слева (Material, shared axis X). Между разделами экран приходит со
/// стороны выбранного пункта меню: ниже по боковой панели — снизу, правее
/// в нижней — справа; ось выбирает каскад по ширине окна. Замена — тот же
/// уровень и то же место, она просто проявляется.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Fade,
    Push,
    Pop,
    /// К разделу ниже (правее) по меню.
    TabNext,
    /// К разделу выше (левее) по меню.
    TabPrev,
    /// С клавиатуры: сочетание жмут десятки раз в день, и экран обязан
    /// стоять на месте сразу — анимация там только задерживает взгляд.
    Instant,
}

impl Motion {
    /// Значение `data-motion` у стопки экранов; каскад выбирает по нему анимацию.
    pub fn attr(self) -> &'static str {
        match self {
            Motion::Fade => "fade",
            Motion::Push => "push",
            Motion::Pop => "pop",
            Motion::TabNext => "tab-next",
            Motion::TabPrev => "tab-prev",
            Motion::Instant => "none",
        }
    }

    /// Переход между разделами — по их порядку в меню. Нижняя панель
    /// телефона берёт из того же списка часть в том же порядке, так что
    /// «правее» там совпадает с «ниже» здесь.
    fn between(from: Tab, to: Tab) -> Self {
        let place = |tab: Tab| TABS.iter().position(|item| *item == tab).unwrap_or(0);
        if place(to) > place(from) {
            Motion::TabNext
        } else {
            Motion::TabPrev
        }
    }
}

/// Стек экранов на каждую вкладку.
#[derive(Clone, Copy)]
pub struct Nav {
    pub tab: RwSignal<Tab>,
    /// Направление последнего перехода. Ставится только вместе со сменой
    /// экрана: анимация перезапускается, когда экран выходит из
    /// `display: none`, а смена имени анимации у показанного экрана
    /// проиграла бы её заново на месте.
    pub motion: RwSignal<Motion>,
    stacks: RwSignal<Vec<(Tab, Vec<Entry>)>>,
    visited: RwSignal<Vec<Tab>>,
    history: RwSignal<Vec<Tab>>,
    /// Экран, открытый «случайным»: ключ записи и релиз в ней.
    ///
    /// Нужен кнопке «Ещё случайный»: она есть только у релиза, до которого
    /// дошли жребием, и заменяет его собой, а не кладёт новый поверх —
    /// иначе «назад» пришлось бы жать столько раз, сколько было бросков.
    /// Цепочка одна: два случайных релиза одновременно — это уже не
    /// «попробовать ещё раз», а две истории.
    random: RwSignal<Option<(String, i64)>>,
    /// Просьба открывшемуся релизу сразу запустить серию — из полки
    /// «Продолжить просмотр». Забирает экран релиза при создании
    /// ([`Self::take_resume`]); чужой релиз её не тронет.
    resume: RwSignal<Option<Resume>>,
}

/// Какую серию запустить сразу после открытия релиза.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resume {
    pub release_id: i64,
    pub voiceover_id: i64,
    pub source_id: i64,
    pub position: i32,
}

impl Nav {
    pub fn new() -> Self {
        let stacks = TABS
            .into_iter()
            .map(|tab| {
                (
                    tab,
                    vec![Entry {
                        key: next_key(),
                        screen: Screen::Tab(tab),
                    }],
                )
            })
            .collect();
        Self {
            tab: RwSignal::new(Tab::Catalog),
            motion: RwSignal::new(Motion::Fade),
            stacks: RwSignal::new(stacks),
            visited: RwSignal::new(vec![Tab::Catalog]),
            history: RwSignal::new(Vec::new()),
            random: RwSignal::new(None),
            resume: RwSignal::new(None),
        }
    }

    pub fn stack(&self, tab: Tab) -> Vec<Entry> {
        self.stacks.with(|stacks| {
            stacks
                .iter()
                .find(|(id, _)| *id == tab)
                .map(|(_, entries)| entries.clone())
                .unwrap_or_default()
        })
    }

    /// Экран, показанный сейчас.
    pub fn top(&self) -> Entry {
        let tab = self.tab.get();
        self.stack(tab)
            .last()
            .cloned()
            .expect("в стеке всегда есть корень вкладки")
    }

    /// Показан ли сейчас экран с этим ключом. То же, что
    /// `top().key == key`, но без клона стека с релизами внутри: вопрос
    /// задаёт каждый смонтированный экран на каждый переход.
    pub fn top_key_is(&self, key: &str) -> bool {
        let tab = self.tab.get();
        self.stacks.with(|stacks| {
            stacks
                .iter()
                .find(|(id, _)| *id == tab)
                .and_then(|(_, entries)| entries.last())
                .is_some_and(|entry| entry.key == key)
        })
    }

    pub fn visited(&self, tab: Tab) -> bool {
        self.visited.with(|visited| visited.contains(&tab))
    }

    /// Есть ли куда возвращаться: по стеку вкладки, а в её корне — на
    /// предыдущую вкладку. Это про действие, а не про кнопку в шапке.
    pub fn can_go_back(&self) -> bool {
        self.nested() || !self.history.with(Vec::is_empty)
    }

    /// Что ищет пилюля шапки сейчас — по показанному экрану.
    #[allow(dead_code)]
    pub fn search_scope(&self) -> SearchScope {
        self.top().screen.search_scope()
    }

    /// Провалились ли мы внутрь вкладки — в релиз, коллекцию, профиль.
    ///
    /// Кнопка «Назад» в шапке показывается именно по этому признаку, а не по
    /// `can_go_back`: переход между вкладками возвратом не считается. Иначе
    /// стоит один раз сходить из «Каталога» в «Поиск» — и кнопка поселится
    /// в шапке всех разделов, где возвращаться некуда.
    pub fn nested(&self) -> bool {
        self.stack(self.tab.get()).len() > 1
    }

    fn set_stack(&self, tab: Tab, entries: Vec<Entry>) {
        self.stacks.update(|stacks| {
            if let Some(slot) = stacks.iter_mut().find(|(id, _)| *id == tab) {
                slot.1 = entries;
            }
        });
    }

    /// Открывает релиз поверх текущей вкладки.
    pub fn open_release(&self, release: Release) {
        self.push(Screen::Release(Box::new(release)));
    }

    /// Открывает релиз и сразу запускает серию с того места, где
    /// остановились: озвучка, источник и серия — из прогресса просмотра.
    pub fn open_release_resume(&self, release: Release, resume: Resume) {
        self.resume.set(Some(resume));
        self.open_release(release);
    }

    /// Забирает просьбу запустить серию, если она про этот релиз.
    pub fn take_resume(&self, release_id: i64) -> Option<Resume> {
        let found = self
            .resume
            .get_untracked()
            .filter(|resume| resume.release_id == release_id);
        if found.is_some() {
            self.resume.set(None);
        }
        found
    }

    /// Открывает релиз, выпавший жребием.
    ///
    /// Отличается от [`Self::open_release`] только пометкой: у такого экрана
    /// есть кнопка «Ещё случайный».
    pub fn open_random_release(&self, release: Release) {
        let id = release.id;
        self.push(Screen::Release(Box::new(release)));
        let key = self.top().key;
        self.random.set(Some((key, id)));
    }

    /// Меняет релиз, выпавший жребием, на следующий такой же.
    ///
    /// Именно замена, а не новый экран поверх: цепочка из десяти бросков
    /// означала бы десять нажатий «назад» до каталога. Если сверху лежит не
    /// тот экран (ушли на другую вкладку и бросили оттуда), кладём поверх —
    /// затирать чужое нельзя.
    pub fn replace_random(&self, release: Release) {
        let id = release.id;
        let marked = self.random.get_untracked().map(|(key, _)| key);
        let tab = self.tab.get_untracked();
        let entries = self.stack(tab);
        let replaceable = entries.len() > 1
            && entries
                .last()
                .is_some_and(|entry| Some(&entry.key) == marked.as_ref());
        if !replaceable {
            self.open_random_release(release);
            return;
        }
        self.replace(Screen::Release(Box::new(release)));
        let key = self.top().key;
        self.random.set(Some((key, id)));
    }

    /// Открыт ли этот релиз жребием.
    pub fn is_random(&self, release_id: i64) -> bool {
        self.random.get().is_some_and(|(_, id)| id == release_id)
    }

    /// Снимает пометку «случайный», если уходит помеченный экран.
    fn unmark_random(&self, key: &str) {
        if self
            .random
            .get_untracked()
            .is_some_and(|(marked, _)| marked == key)
        {
            self.random.set(None);
        }
    }

    /// Заменяет показанный экран другим, не удлиняя стек.
    ///
    /// Корень вкладки не заменяется: у вкладки должен остаться свой экран.
    pub fn replace(&self, screen: Screen) {
        let tab = self.tab.get_untracked();
        let mut entries = self.stack(tab);
        if entries.len() < 2 {
            self.push(screen);
            return;
        }
        if let Some(dropped) = entries.pop() {
            forget(&dropped.key);
        }
        entries.push(Entry {
            key: next_key(),
            screen,
        });
        self.motion.set(Motion::Fade);
        self.set_stack(tab, entries);
    }

    /// Открывает коллекцию поверх текущей вкладки.
    pub fn open_collection(&self, collection: Collection) {
        self.push(Screen::Collection(collection));
    }

    /// Открывает раздел коллекций поверх текущей вкладки.
    pub fn open_collections(&self) {
        self.push(Screen::Collections);
    }

    /// Открывает полку «Обзора» целиком поверх текущей вкладки.
    pub fn open_shelf(&self, kind: ShelfKind) {
        self.push(Screen::Shelf(kind));
    }
    /// Открывает «Популярное» поверх текущей вкладки.
    pub fn open_popular(&self) {
        self.push(Screen::Popular);
    }
    /// Открывает чужой профиль поверх текущей вкладки.
    pub fn open_profile(&self, id: i64) {
        self.push(Screen::Profile(id));
    }
    /// Открывает все комментарии релиза поверх текущей вкладки.
    pub fn open_comments(&self, of: Discussion, title: String) {
        self.push(Screen::Comments { of, title });
    }
    /// Открывает все части франшизы поверх текущей вкладки. `here` —
    /// релиз, с которого пришли: его строка будет отмечена.
    pub fn open_franchise(&self, id: i64, name: String, count: i64, here: Option<i64>) {
        self.push(Screen::Franchise {
            id,
            name,
            count,
            here,
        });
    }

    /// Кладёт экран поверх стека вкладки.
    fn push(&self, screen: Screen) {
        let tab = self.tab.get();
        let mut entries = self.stack(tab);
        // То же самое поверх себя — повторный клик, а не новый экран.
        if entries.last().is_some_and(|entry| entry.screen == screen) {
            return;
        }
        capture(&self.top().key);
        entries.push(Entry {
            key: next_key(),
            screen,
        });
        // Глубину ограничиваем: цепочка «похожие → похожие» иначе растёт без
        // конца, а каждый экран держит в памяти свои картинки.
        if entries.len() > DEPTH_LIMIT {
            let dropped = entries.remove(1);
            self.unmark_random(&dropped.key);
            forget(&dropped.key);
        }
        self.motion.set(Motion::Push);
        self.set_stack(tab, entries);
    }

    /// Назад: по стеку вкладки, а в её корне — на предыдущую вкладку.
    pub fn go_back(&self) -> bool {
        // Сначала шаг внутри экрана: страница формы фильтра возвращается к
        // сводке, а не снимает экран целиком. Так работают все пути назад
        // разом — кнопка строки, Cmd+[, меню и системная «назад».
        if press_back_step(None) {
            return true;
        }
        let tab = self.tab.get();
        let mut entries = self.stack(tab);
        if entries.len() > 1 {
            if let Some(dropped) = entries.pop() {
                self.unmark_random(&dropped.key);
                forget(&dropped.key);
            }
            self.motion.set(Motion::Pop);
            self.set_stack(tab, entries);
            return true;
        }
        let previous = self.history.with(|history| history.last().copied());
        let Some(previous) = previous else {
            return false;
        };
        capture(&self.top().key);
        self.history.update(|history| {
            history.pop();
        });
        self.motion.set(Motion::between(tab, previous));
        self.tab.set(previous);
        true
    }

    /// Переключает вкладку. Повторный выбор активной сначала возвращает к её
    /// корню, а затем мотает наверх — так ведут себя нижние панели в
    /// мобильных приложениях, и это самый быстрый способ «домой».
    pub fn select(&self, tab: Tab) {
        let current = self.tab.get();
        if tab != current {
            capture(&self.top().key);
            // В истории вкладка встречается один раз: иначе «назад» ходил бы
            // по кругу между двумя разделами.
            self.history.update(|history| {
                history.retain(|id| *id != current);
                history.push(current);
            });
            self.visited.update(|visited| {
                if !visited.contains(&tab) {
                    visited.push(tab);
                }
            });
            self.motion.set(Motion::between(current, tab));
            self.tab.set(tab);
            return;
        }

        let entries = self.stack(tab);
        if entries.len() > 1 {
            for entry in entries.iter().skip(1) {
                self.unmark_random(&entry.key);
                forget(&entry.key);
            }
            self.motion.set(Motion::Pop);
            self.set_stack(tab, entries[..1].to_vec());
            return;
        }

        forget(&self.top().key);
        if let Some(screen) = active_screen() {
            let options = web_sys::ScrollToOptions::new();
            options.set_top(0.0);
            // Без анимации, если человек просил меньше движения
            // (DESIGN.md → «Нижняя панель», «Движение»).
            options.set_behavior(if reduced_motion() {
                web_sys::ScrollBehavior::Auto
            } else {
                web_sys::ScrollBehavior::Smooth
            });
            screen.scroll_to_with_scroll_to_options(&options);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Motion, Tab};

    #[test]
    fn tab_motion_follows_menu_order() {
        // «Загрузки» ниже «Каталога» в боковой панели — экран приходит снизу.
        assert_eq!(
            Motion::between(Tab::Catalog, Tab::Downloads),
            Motion::TabNext
        );
        assert_eq!(
            Motion::between(Tab::Downloads, Tab::Catalog),
            Motion::TabPrev
        );
        // Нижняя панель — часть того же списка в том же порядке: «Профиль»
        // правее «Обзора».
        assert_eq!(
            Motion::between(Tab::Overview, Tab::Profile),
            Motion::TabNext
        );
    }
}

/// Нажимает кнопку `[data-back-step]` — шаг назад внутри экрана или
/// шторки. Возвращает `true`, если шаг был.
///
/// Без `scope` ищет в показанном экране: скрытые экраны (ADR-011) лежат
/// под `[hidden]`, а кнопки в `<dialog>` — дело самой шторки. Видимой
/// кнопка быть не обязана: на телефоне шаг назад делает строка шапки, и
/// своя стрелка у страницы спрятана, чтобы не было двух стрелок подряд.
pub fn press_back_step(scope: Option<&web_sys::Element>) -> bool {
    let found = match scope {
        Some(element) => element.query_selector_all("[data-back-step]").ok(),
        None => web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.query_selector_all("[data-back-step]").ok()),
    };
    let Some(found) = found else {
        return false;
    };
    for index in 0..found.length() {
        let Some(button) = found
            .item(index)
            .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            continue;
        };
        if scope.is_none()
            && (button.closest("[hidden]").ok().flatten().is_some()
                || button.closest("dialog").ok().flatten().is_some())
        {
            continue;
        }
        button.click();
        return true;
    }
    false
}

thread_local! {
    /// Последний ввод был с клавиатуры. По умолчанию — да: без единого
    /// касания и щелчка (самопроверка, читалка экрана) фокус переносится
    /// как раньше.
    static KEYBOARD: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Следит, чем человек пользуется: клавиатурой или указателем.
pub fn install_input_modality() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let pointer = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
        |event: web_sys::Event| {
            // Синтетический щелчок самопроверки (`isTrusted = false`) —
            // не человек с мышью.
            if event.is_trusted() {
                KEYBOARD.with(|cell| cell.set(false));
            }
        },
    );
    let keyboard =
        wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(|_: web_sys::Event| {
            KEYBOARD.with(|cell| cell.set(true))
        });
    use wasm_bindgen::JsCast;
    let _ = window.add_event_listener_with_callback_and_bool(
        "pointerdown",
        pointer.as_ref().unchecked_ref(),
        true,
    );
    let _ = window.add_event_listener_with_callback_and_bool(
        "keydown",
        keyboard.as_ref().unchecked_ref(),
        true,
    );
    pointer.forget();
    keyboard.forget();
}

/// Перенос фокуса вслед за сменой страницы внутри экрана (страница серий,
/// выбор озвучки, возврат к релизу) — только для клавиатуры. После щелчка
/// или касания перенесённый фокус рисовал кольцо на строке, которую никто
/// не выбирал (замечание владельца с компьютера, 2026-11-08); клавиатуре
/// же он нужен, иначе после смены страницы она начинает с начала документа.
pub fn follow_focus(element: &web_sys::HtmlElement) {
    if KEYBOARD.with(std::cell::Cell::get) {
        let options = web_sys::FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = element.focus_with_options(&options);
    }
}
