//! Списки профиля: семь вкладок, сортировка, поиск внутри, массовые действия.
//!
//! Восьмая вкладка — «Коллекции»: свои собранные подборки. Они тоже личное,
//! и место им здесь, рядом с закладками и историей, а не отдельным разделом:
//! в разделе «Коллекции» своя вкладка «Мои» означала бы два одинаковых
//! списка в двух местах.
//!
//! «Избранное» и «История» — отдельные сущности API, а не шестой и седьмой
//! списки профиля: у них свои эндпоинты и свои возможности. Поэтому вкладка
//! знает, чем она наполняется, а не только своим кодом.
//!
//! Сортировка и фильтр анонсов уходят в запрос, а не отбирают уже полученную
//! страницу: список постраничный, и отбор на месте показывал бы не то,
//! что просили.

use std::collections::BTreeSet;

use leptos::prelude::*;

use wasm_bindgen::JsCast;

use crate::action_sheet::{Gesture, release_actions};
use crate::bridge::{self, Collection, Release};
use crate::catalog::{ControlRow, PHONE_QUERY, media_signal, sort_aria, sort_icon};
use crate::collections::CollectionCard;
use crate::components::FadeImage;
use crate::components::{
    ButtonKind, EmptyState, ErrorState, LISTS_VIEWS, MenuButton, MenuItem, ReleaseCard,
    ReleaseGrid, SignInInvite, SkeletonCollections, SkeletonGrid, SkeletonListRows, TabStrip,
    Toasts, ask_search, episodes_line, grouped, list_search_request, lists_tab_request, lists_view,
    short_grade,
};
use crate::components::{arrive, arrive_on_mount};
use crate::icon::{Icon, IconSize};
use crate::nav::{self, Nav, Tab as Section};
use crate::screen::ScrollMetrics;
use crate::shell::{Auth, Commands, Mutations};

use crate::{PREFETCH_SCREENS, SEARCH_DELAY_MS};

/// Чем наполняется вкладка.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Один из пяти списков профиля, код — в `id`.
    Profile,
    Favorites,
    History,
}

/// Вкладка раздела.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tab {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    kind: Kind,
}

/// Пустой список говорит про себя: что в нём будет и как туда попадают —
/// а не общее «Список пуст» на всех семи вкладках (`docs/ux/`, 2026-11-21).
fn empty_copy(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "watching" => (
            "play",
            "Сейчас ничего не смотрите",
            "Отметьте «Смотрю» у релиза — он встанет сюда, и к нему будет быстрый путь.",
        ),
        "planned" => (
            "bookmark-simple",
            "Планов пока нет",
            "Отмечайте «В планах» то, что хотите посмотреть потом.",
        ),
        "completed" => (
            "check",
            "Досмотренного пока нет",
            "Отмечайте «Просмотрено» — здесь соберётся всё, что вы посмотрели.",
        ),
        "on_hold" => (
            "pause",
            "Отложенного нет",
            "Сюда попадает то, что вы отметили «Отложено», чтобы вернуться позже.",
        ),
        "dropped" => (
            "x",
            "Брошенного нет",
            "Здесь будет то, что вы отметили «Брошено».",
        ),
        "favorites" => (
            "heart",
            "В избранном пусто",
            "Нажмите «В избранное» у релиза — он сохранится здесь.",
        ),
        _ => (
            "clock",
            "История пуста",
            "Здесь появится то, что вы смотрели.",
        ),
    }
}

pub(crate) const TABS: [Tab; 7] = [
    Tab {
        id: "watching",
        label: "Смотрю",
        kind: Kind::Profile,
    },
    Tab {
        id: "planned",
        label: "В планах",
        kind: Kind::Profile,
    },
    Tab {
        id: "completed",
        label: "Просмотрено",
        kind: Kind::Profile,
    },
    Tab {
        id: "on_hold",
        label: "Отложено",
        kind: Kind::Profile,
    },
    Tab {
        id: "dropped",
        label: "Брошено",
        kind: Kind::Profile,
    },
    Tab {
        id: "favorites",
        label: "Избранное",
        kind: Kind::Favorites,
    },
    Tab {
        id: "history",
        label: "История",
        kind: Kind::History,
    },
];

/// Порядок выдачи: четыре измерения, у каждого два направления — так же
/// устроено меню оригинала (`bookmarks_sort`). Кнопка одна (DESIGN.md, «Ряд
/// управления выдачей»): значок направления, название поля и «▾» — у
/// оригинала в шапке закладок стоит ровно это. В меню две группы: поле и
/// направление.
///
/// Восемь пунктов вместо четырёх и стрелки читались бы вдвое дольше, а
/// подпись «По добавлению: сначала новые» не помещается в кнопку.
///
/// Строки — имена вариантов `anix_api::BookmarkSort`. Порядок в четвёрке:
/// измерение, подпись, по убыванию, по возрастанию. Сортировка по рейтингу
/// у списков **есть**: раньше было записано обратное, проверено живьём
/// (`docs/API.md`, коды 7 и 8).
const SORTS: [(&str, &str, &str, &str); 4] = [
    ("added", "По добавлению", "added_new", "added_old"),
    ("year", "По году", "year_new", "year_old"),
    ("title", "По алфавиту", "title_desc", "title_asc"),
    ("rating", "По рейтингу", "rating_high", "rating_low"),
];

/// Разбирает сохранённый порядок на измерение и направление.
///
/// Неизвестное значение — это порядок по умолчанию: настройки мог записать
/// прежний выпуск, и падать из-за них нельзя.
fn split_sort(id: &str) -> (usize, bool) {
    SORTS
        .iter()
        .enumerate()
        .find_map(|(index, (_, _, down, up))| {
            if *down == id {
                Some((index, true))
            } else if *up == id {
                Some((index, false))
            } else {
                None
            }
        })
        .unwrap_or((0, true))
}

/// Собирает порядок обратно: измерение плюс направление.
fn join_sort(measure: usize, down: bool) -> String {
    // Неизвестное измерение — то же, что неизвестный порядок: первое.
    let (_, _, low, high) = SORTS.get(measure).unwrap_or(&SORTS[0]);
    if down { low } else { high }.to_string()
}

/// Вкладка «Коллекции» — восьмая в полосе, но не из `TABS`: наполняется она
/// коллекциями, а не релизами, и общее состояние вкладок ей не подходит.
/// Сортировки, фильтра анонсов и «случайного» у неё нет — нечему.
const COLLECTIONS_TAB: &str = "collections";

const ANNOUNCE: [(&str, &str); 3] = [
    ("show", "С анонсами"),
    ("hide", "Без анонсов"),
    ("only", "Только анонсы"),
];

/// Состояние одной вкладки.
#[derive(Clone, Copy)]
struct TabState {
    tab: Tab,
    releases: RwSignal<Vec<Release>>,
    page: RwSignal<i64>,
    has_more: RwSignal<bool>,
    loading: RwSignal<bool>,
    failure: RwSignal<String>,
    /// Нужен ли вход. Отдельно от текста ошибки: у этого состояния своё
    /// объяснение и своя кнопка.
    needs_sign_in: RwSignal<bool>,
    requested: RwSignal<bool>,
    generation: RwSignal<u32>,
    /// Поколение запроса, который сейчас в полёте.
    ///
    /// Нужно, чтобы опоздавший ответ гасил крутилку только за собой: между
    /// его уходом и приходом мог начаться новый запрос, и общий признак
    /// `loading` принадлежит уже ему. Погасив чужую крутилку, мы открыли бы
    /// дорогу второму запросу за той же страницей — и карточки задвоились
    /// бы: `For` ключуется по идентификатору релиза.
    flight: RwSignal<u32>,
    /// Сколько записей в списке всего — по ответу первой страницы.
    total: RwSignal<i64>,
    /// Каким запросом наполнена вкладка.
    ///
    /// Запрос в шапке один на весь раздел, а выдачи у вкладок свои: набрали
    /// на «Смотрю», перешли в «В планах» — та обязана показать своё по тому
    /// же слову. Сама смена вкладки про поиск не знает, поэтому вкладка
    /// помнит, чем наполнена, и расхождение с текстом в шапке значит
    /// «выдача не от того запроса».
    applied: RwSignal<String>,
    /// Можно ли верить `total`. Итоги заполнены не везде: у `/filter`
    /// `total_count` равен размеру страницы (`docs/API.md`), и то же бывает
    /// у поиска внутри списка. Поэтому признак выводим из самого ответа, а
    /// не из вида вкладки — и выдуманного числа над сеткой не появляется.
    honest: RwSignal<bool>,
}

impl TabState {
    fn new(tab: Tab) -> Self {
        Self {
            tab,
            releases: RwSignal::new(Vec::new()),
            page: RwSignal::new(0),
            has_more: RwSignal::new(true),
            loading: RwSignal::new(false),
            failure: RwSignal::new(String::new()),
            needs_sign_in: RwSignal::new(false),
            requested: RwSignal::new(false),
            generation: RwSignal::new(0),
            flight: RwSignal::new(0),
            total: RwSignal::new(0),
            honest: RwSignal::new(false),
            applied: RwSignal::new(String::new()),
        }
    }

    fn load(&self, sort: String, announce: String, query: String) {
        if self.loading.get_untracked() || !self.has_more.get_untracked() {
            return;
        }
        self.requested.set(true);
        self.loading.set(true);
        self.failure.set(String::new());
        self.needs_sign_in.set(false);

        let next = self.page.get_untracked();
        // Чем наполняется вкладка — записываем до запроса: по этому следу
        // смена вкладки узнаёт, что показанное собрано не тем словом.
        let query = query.trim().to_string();
        if next == 0 {
            self.applied.set(query.clone());
        }
        let generation = self.generation.get_untracked();
        self.flight.set(generation);
        let state = *self;
        let tab = self.tab;
        leptos::task::spawn_local(async move {
            let answer = match (tab.kind, query.is_empty()) {
                (Kind::Profile, true) => bridge::bookmarks(tab.id, next, &sort, &announce).await,
                (Kind::Profile, false) => bridge::search_in_list(tab.id, &query, next).await,
                (Kind::Favorites, true) => bridge::favorites(next, &sort).await,
                (Kind::Favorites, false) => bridge::search_favorites(&query, next).await,
                (Kind::History, true) => bridge::history(next).await,
                (Kind::History, false) => bridge::search_history(&query, next).await,
            };
            // После `await` — только `try_*`: экран мог уйти вместе с
            // сигналами, пока шёл ответ (CLAUDE.md). Нет сигнала — нет и
            // экрана, писать некуда.
            let Some(current) = state.generation.try_get_untracked() else {
                return;
            };
            if generation != current {
                // Пока мы ходили в сеть, вкладку успели сбросить. Крутилку
                // гасим, только если её зажгли мы: без этого она горела
                // вечно — сброс `requested` звал `load`, тот упирался в
                // поднятый `loading` и молча уходил ни с чем.
                if state.flight.try_get_untracked() == Some(generation) {
                    let _ = state.loading.try_set(false);
                }
                return;
            }
            match answer {
                Ok(result) => {
                    if next == 0 {
                        let shown = result.content.len() as i64;
                        let _ = state.total.try_set(result.total_count);
                        // Итог честен, когда сервер знает больше, чем
                        // прислал, либо прислал всё. Равенство размеру
                        // страницы при «есть ещё» — это и есть та самая ложь.
                        let _ = state.honest.try_set(
                            result.total_count > 0
                                && (result.total_count > shown || !result.has_more),
                        );
                    }
                    let _ = state
                        .releases
                        .try_update(|list| list.extend(result.content));
                    let _ = state.has_more.try_set(result.has_more);
                    let _ = state.page.try_set(next + 1);
                }
                // «Нужен вход» — не ошибка сети, а состояние экрана.
                // Страниц больше нет: иначе каждая прокрутка слала бы
                // заведомо провальный запрос. Вернёт их «Повторить»
                // и смена условий — они и так перезапрашивают всё.
                Err(error) if error.kind == "not_signed_in" => {
                    let _ = state.needs_sign_in.try_set(true);
                    let _ = state.has_more.try_set(false);
                }
                Err(error) => {
                    let _ = state.failure.try_set(error.human());
                    let _ = state.has_more.try_set(false);
                }
            }
            let _ = state.loading.try_set(false);
        });
    }

    fn reload(&self, sort: String, announce: String, query: String) {
        self.forget();
        self.load(sort, announce, query);
    }

    /// Забывает всё, что показывала вкладка, и не просит ничего взамен.
    ///
    /// Нужно смене входа: перезапрашивать сразу имеет смысл только показанной
    /// вкладке, а остальные шесть запросят себя сами, когда их откроют, —
    /// признак `requested` для того и сброшен.
    fn forget(&self) {
        self.generation.update(|value| *value += 1);
        self.releases.set(Vec::new());
        self.page.set(0);
        self.has_more.set(true);
        self.loading.set(false);
        self.failure.set(String::new());
        self.needs_sign_in.set(false);
        self.requested.set(false);
        self.total.set(0);
        self.honest.set(false);
        self.applied.set(String::new());
    }
}

/// Состояние вкладки «Коллекции».
///
/// Отдельно от `TabState`: там релизы, порядок, фильтр анонсов и массовые
/// действия — ничего этого у коллекций нет, а страницы и «нужен вход»
/// устроены так же.
#[derive(Clone, Copy)]
struct CollectionsState {
    /// Избранные коллекции, а не свои (F10, `docs/ux/`): всё личное про
    /// коллекции — здесь, раздел «Коллекции» показывает только общие.
    favorites: bool,
    items: RwSignal<Vec<Collection>>,
    page: RwSignal<i64>,
    has_more: RwSignal<bool>,
    total: RwSignal<i64>,
    loading: RwSignal<bool>,
    failure: RwSignal<String>,
    /// Нужен ли вход. Отдельно от текста ошибки: своё объяснение и своя
    /// кнопка.
    needs_sign_in: RwSignal<bool>,
    requested: RwSignal<bool>,
    generation: RwSignal<u32>,
}

impl CollectionsState {
    fn new(favorites: bool) -> Self {
        Self {
            favorites,
            items: RwSignal::new(Vec::new()),
            page: RwSignal::new(0),
            has_more: RwSignal::new(true),
            total: RwSignal::new(0),
            loading: RwSignal::new(false),
            failure: RwSignal::new(String::new()),
            needs_sign_in: RwSignal::new(false),
            requested: RwSignal::new(false),
            generation: RwSignal::new(0),
        }
    }

    fn load(&self) {
        if self.loading.get_untracked() || !self.has_more.get_untracked() {
            return;
        }
        self.requested.set(true);
        self.loading.set(true);
        self.failure.set(String::new());
        self.needs_sign_in.set(false);

        let next = self.page.get_untracked();
        let generation = self.generation.get_untracked();
        let state = *self;
        leptos::task::spawn_local(async move {
            // Без номера профиля — значит свои: ядро возьмёт его из токена,
            // а без токена ответит `not_signed_in`.
            let answer = if state.favorites {
                bridge::favorite_collections(next).await
            } else {
                bridge::profile_collections(None, next).await
            };
            if state.generation.try_get_untracked() != Some(generation) {
                return;
            }
            // После `await` — только `try_set`: пока ответ шёл, экран мог
            // уйти вместе со своими сигналами (CLAUDE.md).
            match answer {
                Ok(result) => {
                    let _ = state.items.try_update(|list| list.extend(result.content));
                    let _ = state.has_more.try_set(result.has_more);
                    let _ = state.total.try_set(result.total_count);
                    let _ = state.page.try_set(next + 1);
                }
                // «Нужен вход» — не ошибка сети, а состояние экрана. Страниц
                // больше нет: иначе каждая прокрутка слала бы заведомо
                // провальный запрос.
                Err(error) if error.kind == "not_signed_in" => {
                    let _ = state.needs_sign_in.try_set(true);
                    let _ = state.has_more.try_set(false);
                }
                Err(error) => {
                    let _ = state.failure.try_set(error.human());
                    let _ = state.has_more.try_set(false);
                }
            }
            let _ = state.loading.try_set(false);
        });
    }

    fn reload(&self) {
        self.forget();
        self.load();
    }

    fn forget(&self) {
        self.generation.update(|value| *value += 1);
        self.items.set(Vec::new());
        self.page.set(0);
        self.has_more.set(true);
        self.total.set(0);
        self.loading.set(false);
        self.failure.set(String::new());
        self.needs_sign_in.set(false);
        self.requested.set(false);
    }
}

fn scroll_key(tab: &str) -> String {
    format!("lists:{tab}")
}

#[component]
pub fn Lists() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let toasts = expect_context::<Toasts>();
    let mutations = expect_context::<Mutations>();

    let tabs: Vec<TabState> = TABS.into_iter().map(TabState::new).collect();
    let tabs = StoredValue::new(tabs);
    // Коллекции — восьмая вкладка со своим состоянием. `current()` про неё
    // ничего не знает и отвечает `None`: шапка с порядком, «случайный» и
    // массовые действия тогда молчат сами, а не отключаются поштучно.
    let mine = CollectionsState::new(false);
    let liked = CollectionsState::new(true);
    let active = RwSignal::new(TABS[0].id.to_string());
    let sort = RwSignal::new("added_new".to_string());
    // Отметки направления в меню сортировки — сигналы экрана, а не
    // пересчёта пунктов (см. такое же место в `catalog.rs`).
    let sort_down = Signal::derive(move || split_sort(&sort.get()).1);
    let sort_up = Signal::derive(move || !split_sort(&sort.get()).1);
    let announce = RwSignal::new("show".to_string());
    // Телефонная ширина: «Случайный» там — значок 24 под палец.
    let narrow = media_signal(PHONE_QUERY);
    // Вид выдачи — один на все вкладки: это привычка чтения, а не свойство
    // списка. Переживает перезапуск (`anix-config`), как вкладка и порядок.
    //
    // Переключатель — в ряду управления (`ViewToggle`, решение 2026-11-10):
    // вид меняют, глядя на сам список. Сигнал общий на фронт. Корень вкладки
    // не уничтожается (ADR-011), поэтому ручку сюда берём разом, а не на
    // каждое чтение.
    let view: RwSignal<String> = lists_view().into();
    let query = RwSignal::new(String::new());
    // Выделенное — по идентификаторам: карточки перерисовываются, а выбор
    // обязан пережить и догрузку, и уход с экрана.
    let picked = RwSignal::new(BTreeSet::<i64>::new());
    let last_clicked = RwSignal::new(None::<i64>);
    // Вкладку попросили снаружи («Показать все» из профиля). Тогда
    // сохранённая вкладка не применяется: настройки читаются асинхронно и
    // приходят уже после просьбы — без этого флага они бы её перебили.
    let forced = StoredValue::new(false);

    let current = move || {
        let id = active.get();
        tabs.with_value(|list| list.iter().find(|state| state.tab.id == id).copied())
    };
    let on_collections = Signal::derive(move || active.get() == COLLECTIONS_TAB);

    Effect::new(move |previous: Option<()>| {
        if previous.is_some() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(saved) = bridge::lists_settings().await {
                if !saved.sort.is_empty() {
                    let _ = sort.try_set(saved.sort);
                }
                if !saved.announce.is_empty() {
                    let _ = announce.try_set(saved.announce);
                }
                if LISTS_VIEWS.iter().any(|(id, _)| *id == saved.view) {
                    let _ = view.try_set(saved.view);
                }
                let known =
                    TABS.iter().any(|tab| tab.id == saved.tab) || saved.tab == COLLECTIONS_TAB;
                if known && forced.try_get_value() == Some(false) {
                    let _ = active.try_set(saved.tab);
                }
            }
        });
    });

    let remember = move || {
        bridge::remember_lists(
            active.get_untracked(),
            sort.get_untracked(),
            announce.get_untracked(),
            view.get_untracked(),
        );
    };
    let change_view = Callback::new(move |id: String| {
        view.set(id);
        remember();
    });

    // Первая страница показанной вкладки. Соседние не трогаем.
    //
    // Здесь же поиск догоняет вкладку: запрос один на раздел, а выдачи у
    // вкладок свои, и «набрал, переключил вкладку» показывало старое —
    // вкладка была уже запрошена и о новом слове не знала (замечание
    // пользователя). Поэтому мало признака «не запрашивали»: вкладка,
    // наполненная другим словом, перезапрашивается целиком.
    //
    // Текст читаем **без** подписки: на него подписан таймер задержки, и
    // отслеживай мы его здесь, каждая буква уносила бы запрос мимо этой
    // задержки. Эффект будит смена вкладки, а не набор.
    Effect::new(move |_| {
        let Some(state) = current() else {
            return;
        };
        let wanted = query.get_untracked().trim().to_string();
        if !state.requested.get() {
            state.load(sort.get_untracked(), announce.get_untracked(), wanted);
        } else if state.applied.get_untracked() != wanted {
            state.reload(sort.get_untracked(), announce.get_untracked(), wanted);
        }
    });

    // Первая страница вкладки «Коллекции» — своё состояние и свой запрос.
    Effect::new(move |_| {
        if on_collections.get() && !mine.requested.get() {
            mine.load();
        }
        if on_collections.get() && !liked.requested.get() {
            liked.load();
        }
    });

    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height <= 0.0 || total - top - height >= height * PREFETCH_SCREENS {
                return;
            }
            if on_collections.get() {
                // Сперва свои до конца, потом избранные: блоки идут подряд.
                if mine.has_more.get_untracked() {
                    mine.load();
                } else {
                    liked.load();
                }
            } else if let Some(state) = current() {
                state.load(
                    sort.get_untracked(),
                    announce.get_untracked(),
                    query.get_untracked(),
                );
            }
        });
    }

    // Кто-то перенёс релиз в другой список — списки об этом узнают сразу.
    // Экраны не размонтируются, и без шины «Смотрю» показывал бы то, что
    // из него уже убрали.
    Effect::new(move |previous: Option<u32>| {
        let Some((release_id, list, ticket)) = mutations.list.get() else {
            return 0;
        };
        if previous.is_some_and(|was| was == ticket) {
            return ticket;
        }
        tabs.with_value(|all| {
            for state in all {
                if state.tab.kind != Kind::Profile {
                    continue;
                }
                let belongs = list.as_deref() == Some(state.tab.id);
                let known = state
                    .releases
                    .get_untracked()
                    .iter()
                    .any(|release| release.id == release_id);
                if belongs && !known {
                    // Вкладка, куда релиз переехал, устарела целиком: где
                    // именно он должен встать, знает сервер, а не мы.
                    //
                    // Крутилку гасим здесь же: запрос, начатый до сброса,
                    // теперь чужого поколения и выдачу не принесёт, а
                    // поднятый `loading` не пустит новый.
                    state.requested.set(false);
                    state.generation.update(|value| *value += 1);
                    state.releases.set(Vec::new());
                    state.page.set(0);
                    state.has_more.set(true);
                    state.loading.set(false);
                } else if !belongs && known {
                    // Откуда убрали — там убираем сразу, без перезапроса:
                    // это не догадка, а то самое действие.
                    state
                        .releases
                        .update(|list| list.retain(|release| release.id != release_id));
                }
            }
        });
        ticket
    });

    // То же для «Избранного»: звезду снимают со страницы релиза, а список
    // открыт рядом.
    Effect::new(move |previous: Option<u32>| {
        let Some((release_id, on, ticket)) = mutations.favorite.get() else {
            return 0;
        };
        if previous.is_some_and(|was| was == ticket) {
            return ticket;
        }
        tabs.with_value(|all| {
            if let Some(state) = all.iter().find(|state| state.tab.kind == Kind::Favorites) {
                if on {
                    state.requested.set(false);
                    state.generation.update(|value| *value += 1);
                    state.releases.set(Vec::new());
                    state.page.set(0);
                    state.has_more.set(true);
                    state.loading.set(false);
                } else {
                    state
                        .releases
                        .update(|list| list.retain(|release| release.id != release_id));
                }
            }
        });
        ticket
    });

    // Возврат позиции вкладки — микрозадачей после обновления разметки:
    // кадры не идут, пока окно перекрыто (см. `catalog`).
    Effect::new(move |_| {
        let id = active.get();
        queue_microtask(move || {
            if let Some(screen) = nav::active_screen() {
                nav::restore(&scroll_key(&id), &screen);
            }
        });
    });

    let reload_current = move || {
        if on_collections.get_untracked() {
            mine.reload();
            liked.reload();
        } else if let Some(state) = current() {
            state.reload(
                sort.get_untracked(),
                announce.get_untracked(),
                query.get_untracked(),
            );
        }
    };
    expect_context::<Commands>().on_refresh(reload_current);

    // Вход или выход: все семь вкладок показывают чужое. Сбрасываем каждую,
    // а перезапрашиваем только показанную — остальные попросят себя сами,
    // когда их откроют. Заодно уходит и плашка «Нужен вход».
    expect_context::<Auth>().on_change(move || {
        tabs.with_value(|list| {
            for state in list {
                state.forget();
            }
        });
        mine.forget();
        liked.forget();
        reload_current();
    });

    let select_tab = move |id: String| {
        if active.get_untracked() == id {
            return;
        }
        nav::capture_for(&scroll_key(&active.get_untracked()));
        picked.set(BTreeSet::new());
        active.set(id);
        remember();
    };

    // Просьба снаружи: «Показать все» в профиле открывает раздел на вкладке
    // «История». Экраны не размонтируются (ADR-011), поэтому просьба приходит
    // шиной, а не параметром — раздел уже мог быть открыт час назад.
    {
        let request = lists_tab_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((id, ticket)) = request.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            if TABS.iter().any(|tab| tab.id == id) || id == COLLECTIONS_TAB {
                forced.set_value(true);
                select_tab(id);
            }
            ticket
        });
    }

    // Поиск с задержкой: печатают быстрее, чем отвечает сеть.
    // Таймер вместе со своим замыканием: держать его живым обязательно.
    let search_timer =
        StoredValue::new_local(None::<(i32, wasm_bindgen::closure::Closure<dyn FnMut()>)>);
    let on_search = move |text: String| {
        let cleared = text.trim().is_empty();
        query.set(text);
        // По своим коллекциям поиска нет: `search/collections` ищет по всем
        // подряд, а отбирать на месте значило бы отбирать первую страницу.
        // Набранное ждёт возвращения на список — вкладка помнит, чем она
        // наполнена, и догонит запрос сама.
        if on_collections.get_untracked() {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        // Снятый отбор возвращает вкладку сразу — как в коллекциях: ждать
        // полсекунды, чтобы показать то, что и так лежит на сервере, незачем.
        if cleared {
            search_timer.update_value(|slot| {
                if let Some((handle, _)) = slot.take() {
                    window.clear_timeout_with_handle(handle);
                }
            });
            reload_current();
            return;
        }
        // Прежний таймер снимаем до того, как уронить его замыкание: иначе
        // отменённое замыкание освободится, а сработать успеет.
        search_timer.update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
        // Замыкание держим у себя, а не отдаём в `setTimeout` и роняем:
        // `once_into_js` возвращает лишь ручку, и её падение освобождает
        // данные. Таймер стрелял по освобождённой памяти — вебвью падал
        // «Unreachable code should not be executed», и ловилось это не
        // каждый прогон.
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(reload_current);
        if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            SEARCH_DELAY_MS,
        ) {
            search_timer.set_value(Some((handle, closure)));
        }
    };

    // Отбор приходит из пилюли шапки: своего поля у раздела больше нет.
    // В оригинале (`fragment_tabs`) поиск в шапке ищет там, где стоишь, —
    // на «Закладках» по закладкам. Пустая строка снимает отбор.
    {
        let request = list_search_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = request.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            on_search(text);
            ticket
        });
    }

    // «Случайный из списка» — отдельный эндпоинт API, а не отбор на месте:
    // список постраничный, и выбирать из показанной страницы значило бы
    // выбирать из первых сорока (`docs/API.md`).
    let rolling = RwSignal::new(false);
    let open_random = move || {
        let Some(state) = current() else { return };
        if rolling.get_untracked() {
            return;
        }
        let kind = state.tab.kind;
        let list = state.tab.id.to_string();
        rolling.set(true);
        leptos::task::spawn_local(async move {
            let answer = match kind {
                Kind::Favorites => bridge::random_favorite().await,
                Kind::Profile => bridge::random_from_list(&list, None).await,
                // У истории случайного нет, и кнопки для неё тоже.
                Kind::History => Ok(None),
            };
            let _ = rolling.try_set(false);
            match answer {
                Ok(Some(release)) => nav.open_release(release),
                // Промах сервера и пустой список отличить нечем: и то и
                // другое приезжает пустым ответом. Говорим про список.
                Ok(None) => toasts.show("В этом списке пусто", None),
                Err(error) => toasts.failure("Не получилось", &error),
            }
        });
    };

    // Вернуть перенесённое или убранное — тостом «Отменить», а не
    // подтверждением заранее (N3, `docs/ux/`): релиз возвращается в тот же
    // список, хоть и не на прежнее место — его API не хранит.
    let restore = move |ids: Vec<i64>, kind: Kind, list: String| {
        Callback::new(move |()| {
            let ids = ids.clone();
            let list = list.clone();
            leptos::task::spawn_local(async move {
                for id in &ids {
                    let _ = match kind {
                        Kind::Favorites => bridge::add_favorite(*id).await,
                        Kind::Profile => bridge::add_to_list(&list, *id).await,
                        Kind::History => Ok(()),
                    };
                }
                reload_current();
            });
        })
    };

    // Массовое действие: перенести выделенное в другой список.
    let move_to = move |list: String| {
        let ids: Vec<i64> = picked.get_untracked().into_iter().collect();
        if ids.is_empty() {
            return;
        }
        let label = TABS
            .iter()
            .find(|tab| tab.id == list)
            .map(|tab| tab.label)
            .unwrap_or("список");
        // Отменить перенос можно только из списка: из избранного и истории
        // «перенос» лишь добавляет в список, и прежнего места у релиза нет.
        let back = current()
            .filter(|state| state.tab.kind == Kind::Profile)
            .map(|state| state.tab.id.to_string());
        leptos::task::spawn_local(async move {
            let mut failed = BTreeSet::new();
            for id in &ids {
                if bridge::add_to_list(&list, *id).await.is_err() {
                    failed.insert(*id);
                }
            }
            if failed.is_empty() {
                let undo = back.map(|from| restore(ids.clone(), Kind::Profile, from));
                toasts.show(format!("Перенесено в «{label}»: {}", ids.len()), undo);
            } else {
                // Что случилось и что делать (N5, `docs/ux/`): непереносённые
                // остаются выделенными — повторить можно тем же действием.
                toasts.show(
                    format!(
                        "Не перенеслись {} из {} — они остались выделенными, повторите",
                        failed.len(),
                        ids.len()
                    ),
                    None,
                );
            }
            let _ = picked.try_set(failed);
            reload_current();
        });
    };

    // Убрать из списка — сразу, с «Отменить» в тосте (N3).
    let remove_picked = move || {
        let ids: Vec<i64> = picked.get_untracked().into_iter().collect();
        let Some(state) = current() else { return };
        let kind = state.tab.kind;
        let list = state.tab.id.to_string();
        leptos::task::spawn_local(async move {
            let mut failed = 0;
            for id in &ids {
                let done = match kind {
                    Kind::Favorites => bridge::remove_favorite(*id).await,
                    // История чистится не поштучно — этого API не даёт.
                    Kind::History => Ok(()),
                    Kind::Profile => bridge::remove_from_list(&list, *id).await,
                };
                if done.is_err() {
                    failed += 1;
                }
            }
            if failed == 0 {
                let undo =
                    (kind != Kind::History).then(|| restore(ids.clone(), kind, list.clone()));
                toasts.show(format!("Убрано: {}", ids.len()), undo);
            } else {
                toasts.show(format!("Не убралось: {failed} из {}", ids.len()), None);
            }
            let _ = picked.try_set(BTreeSet::new());
            reload_current();
        });
    };

    // Строка над сеткой: сколько записей в списке.
    //
    // «Всего» пишем только там, где итог честен; иначе — сколько уже
    // загружено. Выдумывать число нельзя: у части выдач `total_count`
    // равен размеру страницы (`docs/API.md`).
    let count_label = move || {
        let Some(state) = current() else {
            return String::new();
        };
        let shown = state.releases.with(|value| value.len()) as i64;
        if state.honest.get() {
            format!("{} всего", grouped(state.total.get()))
        } else if shown > 0 {
            format!("{} загружено", grouped(shown))
        } else {
            String::new()
        }
    };

    let open_or_pick = move |release: Release, shift: bool, command: bool| {
        let selecting = !picked.with_untracked(|value| value.is_empty());
        if !selecting && !command && !shift {
            nav.open_release(release);
            return;
        }
        let id = release.id;
        if shift
            && let Some(anchor) = last_clicked.get_untracked()
            && let Some(state) = current()
        {
            // Диапазон по показанному порядку, а не по идентификаторам.
            let ids: Vec<i64> = state
                .releases
                .get_untracked()
                .iter()
                .map(|release| release.id)
                .collect();
            let from = ids.iter().position(|value| *value == anchor);
            let to = ids.iter().position(|value| *value == id);
            if let (Some(from), Some(to)) = (from, to) {
                let (from, to) = if from <= to { (from, to) } else { (to, from) };
                picked.update(|set| set.extend(ids[from..=to].iter().copied()));
                return;
            }
        }
        picked.update(|set| {
            if !set.remove(&id) {
                set.insert(id);
            }
        });
        last_clicked.set(Some(id));
    };

    // Органы управления показываем только тогда, когда есть чем управлять.
    //
    // Без входа списка не покажут вовсе, и поиск по нему, порядок, фильтр
    // анонсов, «случайный» и переключатель вида не управляют ничем: на
    // телефоне это 200 px между полосой вкладок и объяснением «нужен вход».
    // В оригинале на их месте `fragment_need_auth` — экран целиком.
    //
    // То же и при отказе сети, но только пока ничего не загружено: если
    // страница уже показана, а догрузка сорвалась, органы управления
    // по-прежнему управляют показанным, и убирать их не за что.
    let controls = Signal::derive(move || {
        current().is_some_and(|state| {
            !state.needs_sign_in.get()
                && (state.failure.with(|value| value.is_empty())
                    || !state.releases.with(|value| value.is_empty()))
        })
    });

    view! {
        <div class="stack lists">
            <TabStrip label="Списки" active=active count=Signal::derive(|| TABS.len() + 1)>
                {TABS
                    .into_iter()
                    .map(|tab| {
                        let id = tab.id;
                        let selected = Signal::derive(move || active.get() == id);
                        view! {
                            <button
                                class="tab"
                                role="tab"
                                type="button"
                                aria-selected=move || if selected.get() { "true" } else { "false" }
                                tabindex=move || if selected.get() { "0" } else { "-1" }
                                on:click=move |_| select_tab(id.to_string())
                            >
                                {tab.label}
                            </button>
                        }
                    })
                    .collect_view()}
                // Восьмая вкладка стоит особняком и в разметке: наполняется
                // она коллекциями, и общего состояния вкладок у неё нет.
                {
                    let selected = Signal::derive(move || active.get() == COLLECTIONS_TAB);
                    view! {
                        <button
                            class="tab"
                            role="tab"
                            type="button"
                            aria-selected=move || if selected.get() { "true" } else { "false" }
                            tabindex=move || if selected.get() { "0" } else { "-1" }
                            on:click=move |_| select_tab(COLLECTIONS_TAB.to_string())
                        >
                            "Коллекции"
                        </button>
                    }
                }
            </TabStrip>

            <Show when=move || controls.get()>
                // Шапка вкладки: слева — порядок и отборы, справа — сколько
                // записей, как в каталоге (решение 2026-11-10 в
                // `docs/DECISIONS.md`, ADR-008: отход от
                // `item_extra_bookmarks` оригинала).
                <div class="lists-head">
                    <ControlRow class="lists-head-actions" label="Порядок и отбор списка">

                        // У истории своего порядка нет: она и так по времени.
                        <Show when=move || {
                            current().is_some_and(|state| state.tab.kind != Kind::History)
                        }>
                            // Направление — значком внутри кнопки, а не
                            // отдельной стрелкой: подпись называет поле,
                            // значок — сторону, имя кнопки — то и другое.
                            <MenuButton
                                label=Signal::derive(move || {
                                    let (measure, _) = split_sort(&sort.get());
                                    SORTS[measure].1.to_string()
                                })
                                icon=Signal::derive(move || sort_icon(split_sort(&sort.get()).1))
                                aria_label=Signal::derive(move || direction_label(&sort.get()))
                                items=Signal::derive(move || {
                                    let mut items = SORTS
                                        .iter()
                                        .map(|(id, label, _, _)| MenuItem::new(id, label))
                                        .collect::<Vec<_>>();
                                    items.push(
                                        MenuItem::new(DOWN, "По убыванию")
                                            .checked(sort_down)
                                            .divided(),
                                    );
                                    items.push(
                                        MenuItem::new(UP, "По возрастанию")
                                            .checked(sort_up),
                                    );
                                    items
                                })
                                on_pick=Callback::new(move |id: String| {
                                    let (measure, down) = split_sort(&sort.get_untracked());
                                    let next = match id.as_str() {
                                        DOWN => join_sort(measure, true),
                                        UP => join_sort(measure, false),
                                        _ => {
                                            let picked = SORTS
                                                .iter()
                                                .position(|(measure, _, _, _)| *measure == id)
                                                .unwrap_or(0);
                                            join_sort(picked, down)
                                        }
                                    };
                                    sort.set(next);
                                    remember();
                                    reload_current();
                                })
                                selected=Signal::derive(move || {
                                    let (measure, _) = split_sort(&sort.get());
                                    Some(SORTS[measure].0.to_string())
                                })
                                anchor="lists-sort"
                                kind=ButtonKind::Chip
                            />
                        </Show>

                        <Show when=move || {
                            current().is_some_and(|state| state.tab.kind == Kind::Profile)
                        }>
                            <MenuButton
                                label=Signal::derive(move || {
                                    ANNOUNCE
                                        .iter()
                                        .find(|(id, _)| *id == announce.get())
                                        .map(|(_, label)| (*label).to_string())
                                        .unwrap_or_else(|| "Анонсы".into())
                                })
                                items=Signal::derive(|| {
                                    ANNOUNCE.iter().map(|(id, label)| MenuItem::new(id, label)).collect()
                                })
                                on_pick=Callback::new(move |id: String| {
                                    announce.set(id);
                                    remember();
                                    reload_current();
                                })
                                selected=Signal::derive(move || Some(announce.get()))
                                anchor="lists-announce"
                                kind=ButtonKind::Chip
                            />
                        </Show>
                        // Вид выдачи — здесь, в ряду, а не в настройках
                        // (решение 2026-11-10): «Сетка / Строки» меняют, глядя
                        // на сам список. На телефоне — вне прокручиваемого
                        // ряда (ниже): в нём кнопка уезжала за край.
                        <Show when=move || !narrow.get()>
                            <ViewToggle view=view narrow=narrow on_change=change_view />
                        </Show>
                        // Случайный из списка. У истории его нет: случайная
                        // запись в ленте просмотра ничего не решает. Кнопка-
                        // значок в конце ряда; на телефоне значок 24, как
                        // и положено пальцевой цели (DESIGN.md, «Прикосновение»).
                        <Show when=move || {
                            current().is_some_and(|state| state.tab.kind != Kind::History)
                        }>
                            <button
                                class="btn btn--ghost lists-random"
                                type="button"
                                data-random="lists"
                                aria-label="Случайный из списка"
                                title="Случайный из списка"
                                disabled=move || rolling.get()
                                on:click=move |_| open_random()
                            >
                                <Icon name="shuffle" size=IconSize::Lg />
                            </button>
                        </Show>

                    </ControlRow>
                    <Show when=move || narrow.get()>
                        <ViewToggle view=view narrow=narrow on_change=change_view />
                    </Show>
                    <span class="lists-count">{count_label}</span>
                </div>
            </Show>

            // Панели всех вкладок смонтированы разом, показана одна — как в
            // каталоге. Раньше тело строилось замыканием от показанной
            // вкладки, и каждая смена вкладки снимала и заново строила всю
            // сетку (до трёх сотен карточек с подписками), хотя выдача уже
            // лежала в сигналах. Обёртка в раскладке не участвует
            // (`display: contents`): блоки остаются детьми колонки экрана.
            {tabs
                .get_value()
                .into_iter()
                .map(|state| {
                    let id = state.tab.id;
                    view! {
                        <div
                            class="lists-panel"
                            data-list-panel=id
                            hidden=move || active.with(|active| active != id)
                        >
                            <Show when=move || state.needs_sign_in.get()>
                                <SignInInvite
                                    icon="bookmark-simple"
                                    title="Здесь будут ваши списки"
                                    hint="«Смотрю», «В планах», «Просмотрено» — и прогресс серий на всех ваших устройствах."
                                />
                            </Show>

                            <Show when=move || !state.failure.with(|value| value.is_empty())>
                                {move || {
                                    view! {
                                        <ErrorState
                                            message=state.failure
                                            on_retry=Callback::new(move |()| reload_current())
                                        />
                                    }
                                }}
                            </Show>

                            <Show when=move || {
                                state.releases.with(|value| value.is_empty()) && state.loading.get()
                            }>
                                // Заготовка того вида, в котором придёт выдача.
                                <Show when=move || view.get() == "list" fallback=|| view! { <SkeletonGrid /> }>
                                    <SkeletonListRows />
                                </Show>
                            </Show>

                            // Пустой список и пустая выдача поиска по нему —
                            // разные тупики, и выход из них разный: из первого
                            // ведёт каталог, из второго — поиск по всему.
                            // Пусто из-за фильтра анонсов — это не «список
                            // пуст»: выход — снять фильтр, а не идти в каталог.
                            <Show when=move || {
                                state.releases.with(|value| value.is_empty()) && !state.loading.get()
                                    && !state.needs_sign_in.get() && state.failure.with(|value| value.is_empty())
                                    && query.get().trim().is_empty()
                                    && state.tab.kind == Kind::Profile && announce.get() != "show"
                            }>
                                <EmptyState
                                    title="Под фильтр ничего не подошло"
                                    hint="В списке есть релизы, но не такие."
                                    action="Показать все"
                                    on_action=Callback::new(move |()| {
                                        announce.set("show".into());
                                        remember();
                                        reload_current();
                                    })
                                />
                            </Show>
                            <Show when=move || {
                                state.releases.with(|value| value.is_empty()) && !state.loading.get()
                                    && !state.needs_sign_in.get() && state.failure.with(|value| value.is_empty())
                                    && query.get().trim().is_empty()
                                    && !(state.tab.kind == Kind::Profile && announce.get() != "show")
                            }>
                                {
                                    let (icon, title, hint) = empty_copy(state.tab.id);
                                    view! {
                                        <EmptyState
                                            icon=icon
                                            title=title
                                            hint=hint
                                            action="В каталог"
                                            on_action=Callback::new(move |()| {
                                                nav.select(Section::Catalog)
                                            })
                                        />
                                    }
                                }
                            </Show>

                            <Show when=move || {
                                state.releases.with(|value| value.is_empty()) && !state.loading.get()
                                    && !state.needs_sign_in.get() && state.failure.with(|value| value.is_empty())
                                    && !query.get().trim().is_empty()
                            }>
                                <EmptyState
                                    title="В списке ничего не нашлось"
                                    hint="Поиск идёт только по этому списку. \
                                          По каталогу целиком — в разделе «Поиск»."
                                    action="Искать во всём каталоге"
                                    on_action=Callback::new(move |()| {
                                        ask_search(query.get_untracked().trim());
                                        nav.select(Section::Search);
                                    })
                                />
                            </Show>

                            // Два вида одной и той же выдачи. Выделение
                            // работает в обоих: оно живёт в `picked` по
                            // идентификаторам, а не в разметке.
                            <Show when=move || view.get() != "list">
                                // Окно на длинной выдаче — `ReleaseGrid`.
                                <ReleaseGrid
                                    items=state.releases
                                    card=move |release| {
                                        let id = release.id;
                                        let chosen = Signal::derive(move || {
                                            picked.get().contains(&id)
                                        });
                                        view! {
                                            <span class="card-slot" on:click=keep_modifiers>
                                                <ReleaseCard
                                                    release=release.clone()
                                                    selected=chosen
                                                    // Вкладка и так называет
                                                    // список: пилюля на каждой
                                                    // карточке повторяла бы её.
                                                    show_status=false
                                                    on_open=Callback::new(move |release| {
                                                        let event = last_event();
                                                        open_or_pick(
                                                            release,
                                                            event.0,
                                                            event.1,
                                                        );
                                                    })
                                                />
                                            </span>
                                        }
                                    }
                                />
                            </Show>

                            <Show when=move || view.get() == "list">
                                <div class="lists-rows" use:arrive=Signal::derive(move || state.releases.with(|releases| !releases.is_empty()))>
                                    <For
                                        each=move || state.releases.get()
                                        key=|release| release.id
                                        children=move |release| {
                                            let id = release.id;
                                            let chosen = Signal::derive(move || {
                                                picked.get().contains(&id)
                                            });
                                            view! {
                                                <span class="card-slot" on:click=keep_modifiers>
                                                    <ListRow
                                                        release=release.clone()
                                                        selected=chosen
                                                        on_open=Callback::new(move |release| {
                                                            let event = last_event();
                                                            open_or_pick(
                                                                release,
                                                                event.0,
                                                                event.1,
                                                            );
                                                        })
                                                    />
                                                </span>
                                            }
                                        }
                                    />
                                </div>
                            </Show>

                            <Show when=move || {
                                state.loading.get() && !state.releases.with(|value| value.is_empty())
                            }>
                                <p class="muted" role="status">"Загрузка…"</p>
                            </Show>
                        </div>
                    }
                })
                .collect_view()}

            // Вкладка «Коллекции» — всё личное про коллекции (F10, `docs/ux/`):
            // свои подборки и избранные, двумя блоками. Раздел «Коллекции» —
            // только общие.
            <Show when=move || on_collections.get()>
                <Show when=move || mine.needs_sign_in.get()>
                    <SignInInvite
                        icon="stack"
                        title="Здесь будут ваши коллекции"
                        hint="Собирайте свои подборки и сохраняйте чужие — после входа."
                    />
                </Show>

                <Show when=move || {
                    (mine.items.with(|value| value.is_empty()) && mine.loading.get())
                        || (liked.items.with(|value| value.is_empty()) && liked.loading.get() && mine.items.with(|value| value.is_empty()))
                }>
                    <SkeletonCollections />
                </Show>

                // Пусто в обоих блоках — одно приглашение на оба.
                <Show when=move || {
                    mine.items.with(|value| value.is_empty()) && liked.items.with(|value| value.is_empty())
                        && !mine.loading.get() && !liked.loading.get()
                        && !mine.needs_sign_in.get()
                        && mine.failure.with(|value| value.is_empty()) && liked.failure.with(|value| value.is_empty())
                }>
                    <EmptyState
                        title="Коллекций пока нет"
                        hint="Здесь будут ваши подборки и коллекции, отмеченные «В избранное»."
                        action="Все коллекции"
                        on_action=Callback::new(move |()| nav.select(Section::Collections))
                    />
                </Show>

                {move || {
                    [(mine, "Свои"), (liked, "Избранные")]
                        .into_iter()
                        .map(|(state, title)| {
                            view! {
                                <Show when=move || !state.failure.with(|value| value.is_empty())>
                                    <ErrorState
                                        message=state.failure
                                        on_retry=Callback::new(move |()| state.reload())
                                    />
                                </Show>
                                <Show when=move || !state.items.with(|value| value.is_empty())>
                                    <section class="lists-collections" data-collections=title>
                                        <h2 class="section-title">{title}</h2>
                                        <div class="collection-grid" use:arrive_on_mount>
                                            <For
                                                each=move || state.items.get()
                                                key=|collection| collection.id
                                                children=move |collection| {
                                                    view! {
                                                        <CollectionCard
                                                            collection=collection
                                                            on_open=Callback::new(move |collection| {
                                                                nav.open_collection(collection)
                                                            })
                                                        />
                                                    }
                                                }
                                            />
                                        </div>
                                    </section>
                                </Show>
                            }
                        })
                        .collect_view()
                }}

                <Show when=move || {
                    (mine.loading.get() && !mine.items.with(|value| value.is_empty()))
                        || (liked.loading.get() && !liked.items.with(|value| value.is_empty()))
                }>
                    <p class="muted" role="status">"Загрузка…"</p>
                </Show>
            </Show>

            <Show when=move || !picked.with(|value| value.is_empty())>
                <div class="bulk-bar" role="region" aria-label="Действия с выделенным">
                    <span>{move || format!("Выделено: {}", picked.with(|value| value.len()))}</span>
                    <MenuButton
                        label="Перенести в список"
                        items=Signal::derive(|| {
                            TABS.iter()
                                .filter(|tab| tab.kind == Kind::Profile)
                                .map(|tab| MenuItem::new(tab.id, tab.label))
                                .collect()
                        })
                        on_pick=Callback::new(move |id: String| move_to(id))
                        anchor="lists-move"
                    />
                    <button
                        class="btn btn--danger"
                        type="button"
                        on:click=move |_| remove_picked()
                    >
                        "Убрать"
                    </button>
                    <button
                        class="btn btn--ghost"
                        type="button"
                        on:click=move |_| picked.set(BTreeSet::new())
                    >
                        "Снять выделение"
                    </button>
                </div>
            </Show>

        </div>
    }
}

/// Строка списка — отдельная карточка во всю ширину: постер (96×144 на
/// десктопе, 72×108 на телефоне), название до двух строк, «Сериал · 2026 ·
/// 24 эп.», оценка и своя оценка, от 720 — описание в две-три строки,
/// справа «⋮» (DESIGN.md версии 2, «Списки»; этап 6б, 2026-11-29).
///
/// Второй вид той же выдачи. Описание здесь владелец разрешил прямо — на
/// карточке-постере его по-прежнему нет. Кнопку в кнопку не вложить:
/// строка и «⋮» — соседи в обёртке `.lists-row-wrap`, фон и скругление
/// карточки держит обёртка.
#[component]
fn ListRow(release: Release, selected: Signal<bool>, on_open: Callback<Release>) -> impl IntoView {
    let proxy = expect_context::<bridge::ProxyBase>().0;
    let card = release.clone();
    let title = release.title();
    let letter = release.letter();
    let image = release.image.clone();
    let facts = row_facts(
        release
            .category
            .as_ref()
            .map(|category| category.name.as_str()),
        release.year.as_deref(),
        episodes_line(release.episodes_released, release.episodes_total),
    );
    let grade = release.grade;
    let own = release.own_vote();
    let about = row_about(release.description.as_deref(), release.genres.as_deref());

    // Избранное и шторка действий — сигналами жеста, как у карточки: звезду
    // снимают на экране релиза, а строка продолжает жить (ADR-011), и без
    // шины она врала бы. Вкладка и так называет список — переноса не слушаем.
    let gesture = Gesture::new(&release, false);
    let favorite = gesture.favorite;

    view! {
        <span class="lists-row-wrap" class:lists-row-wrap--selected=move || selected.get()>
            <button
                class="lists-row"
                class:lists-row--selected=move || selected.get()
                type="button"
                data-anchor=release.id.to_string()
                aria-pressed=move || if selected.get() { "true" } else { "false" }
                on:click=move |_| on_open.run(card.clone())
                use:release_actions=gesture
            >
                <span class="lists-row-poster">
                    {move || match (proxy.get(), image.clone()) {
                        (Some(base), Some(url)) => {
                            let src = bridge::image(&Some(base), &url, 240);
                            view! { <FadeImage src=src /> }.into_any()
                        }
                        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                    }}
                </span>
                <span class="lists-row-text">
                    <span class="lists-row-title">{title}</span>
                    {(!facts.is_empty())
                        .then(|| view! { <span class="lists-row-facts">{facts.clone()}</span> })}
                    // Оценка — та же `.grade`, что на карточке; своя — рядом
                    // словами, избранное — сердцем, а не второй звездой.
                    <span class="lists-row-marks">
                        {(grade > 0.0)
                            .then(|| {
                                view! {
                                    <span class="grade">
                                        {short_grade(grade)}
                                        <Icon name="star" filled=true size=IconSize::Xs />
                                    </span>
                                }
                            })}
                        {own
                            .map(|vote| {
                                view! {
                                    <span class="lists-row-own">
                                        {format!("ваша {vote}")}
                                        <Icon name="star" filled=true size=IconSize::Xs />
                                    </span>
                                }
                            })}
                        <Show when=move || favorite.get()>
                            <span class="lists-row-fav">
                                <Icon name="heart" filled=true size=IconSize::Xs />
                                <span class="sr-only">"В избранном"</span>
                            </span>
                        </Show>
                    </span>
                    // Показывается от 720 (каскад): на телефоне строке и без
                    // того тесно.
                    {about.map(|text| view! { <span class="lists-row-about">{text}</span> })}
                </span>
            </button>
            // То же меню, что у карточки: под мышью — у кнопки, под пальцем —
            // шторкой. С клавиатуры его открывает клавиша контекстного меню
            // на самой строке, отсюда `tabindex="-1"`.
            <button
                class="lists-row-more"
                type="button"
                tabindex="-1"
                aria-label="Ещё"
                title="Ещё"
                on:click=move |event: web_sys::MouseEvent| {
                    event.stop_propagation();
                    let (x, y) = event
                        .current_target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                        .map(|button| {
                            let box_ = button.get_bounding_client_rect();
                            (box_.left(), box_.bottom())
                        })
                        .unwrap_or((f64::from(event.client_x()), f64::from(event.client_y())));
                    gesture.open_menu_at(x, y);
                }
            >
                <Icon name="dots-three" />
            </button>
            {gesture.sheet()}
        </span>
    }
}

/// Сколько знаков описания API отдаёт в выдаче списка: ровно столько, и
/// режет посреди слова, без многоточия (замер по кассете, 2026-11-29).
const LISTED_DESCRIPTION: usize = 180;

/// О чём релиз — для широкой строки: описание одной строкой текста (переводы
/// строк API ставит щедро), а где его нет — жанры, как их отдал API. Нет ни
/// того, ни другого — ничего: выдумывать нечего.
///
/// Описание, обрезанное сервером, доводится до целого слова и многоточия:
/// «Среди воцари» читается как поломка.
fn row_about(description: Option<&str>, genres: Option<&str>) -> Option<String> {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = description.is_some_and(|text| text.chars().count() >= LISTED_DESCRIPTION);
    description
        .map(flat)
        .filter(|text| !text.is_empty())
        .map(|text| {
            if !cut {
                return text;
            }
            let whole = text
                .rsplit_once(' ')
                .map_or(text.as_str(), |(head, _)| head);
            let tidy =
                whole.trim_end_matches(|c: char| !c.is_alphanumeric() && !"»)!?".contains(c));
            format!("{tidy}…")
        })
        .or_else(|| genres.map(flat).filter(|text| !text.is_empty()))
}

/// Вторая строка карточки-строки: «Сериал · 2026 · 24 эп.» — что известно.
fn row_facts(category: Option<&str>, year: Option<&str>, episodes: Option<String>) -> String {
    [
        category
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        year.map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string),
        episodes,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Пункты направления в меню сортировки — рядом с идентификаторами полей.
const DOWN: &str = "down";
const UP: &str = "up";

/// Чем кнопка сортировки называется вслух.
///
/// Видно поле и значок направления, а слышно то и другое словами:
/// «Сортировка: по добавлению, по убыванию».
fn direction_label(sort: &str) -> String {
    let (measure, down) = split_sort(sort);
    sort_aria(SORTS[measure].1, down)
}

/// Гасит клик с модификатором: он выделяет, а не открывает.
///
/// Мышью выделяем по Shift и Cmd, как в файловых менеджерах; обычный клик
/// открывает релиз.
fn keep_modifiers(event: web_sys::MouseEvent) {
    if event.shift_key() || event.meta_key() || event.ctrl_key() {
        event.prevent_default();
        event.stop_propagation();
    }
}

/// Модификаторы последнего события мыши.
///
/// Карточка отдаёт наружу только сам релиз — она общая для трёх экранов, и
/// класть в её контракт клавиши-модификаторы ради одного из них не стоит.
fn last_event() -> (bool, bool) {
    LAST_MODIFIERS.with(|value| value.get())
}

thread_local! {
    static LAST_MODIFIERS: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
}

/// Запоминает модификаторы: вешается один раз на окно.
pub fn watch_modifiers() {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let handler = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::MouseEvent)>::new(
        move |event: web_sys::MouseEvent| {
            LAST_MODIFIERS
                .with(|value| value.set((event.shift_key(), event.meta_key() || event.ctrl_key())));
        },
    );
    let _ = window.add_event_listener_with_callback("mousedown", handler.as_ref().unchecked_ref());
    handler.forget();
}

#[cfg(test)]
mod tests {
    use super::{
        SORTS, TABS, direction_label, empty_copy, join_sort, row_about, row_facts, split_sort,
    };

    #[test]
    fn row_about_prefers_description_then_genres() {
        assert_eq!(
            row_about(Some(" Первая строка.\n\nВторая. "), Some("экшен, драма")).as_deref(),
            Some("Первая строка. Вторая.")
        );
        assert_eq!(
            row_about(Some("  "), Some("экшен, драма")).as_deref(),
            Some("экшен, драма")
        );
        assert_eq!(row_about(None, None), None);
        // Обрезанное сервером на 180-м знаке — до целого слова и многоточия.
        let long = format!("{} начало, сере", "слово ".repeat(28));
        assert_eq!(long.chars().count(), 181);
        let shown = row_about(Some(&long), None).unwrap();
        assert!(shown.ends_with("слово начало…"), "{shown}");
    }

    #[test]
    fn row_facts_joins_what_is_known() {
        assert_eq!(
            row_facts(Some("Сериал"), Some("2026"), Some("24\u{a0}эп.".into())),
            "Сериал · 2026 · 24\u{a0}эп."
        );
        assert_eq!(row_facts(None, Some(" 2026 "), None), "2026");
        assert_eq!(row_facts(Some(""), None, None), "");
    }

    #[test]
    fn every_tab_explains_its_own_emptiness() {
        let mut titles = std::collections::HashSet::new();
        for tab in TABS {
            let (icon, title, hint) = empty_copy(tab.id);
            assert!(!icon.is_empty() && !hint.is_empty(), "{}", tab.id);
            assert!(titles.insert(title), "у вкладки {} чужая пустота", tab.id);
        }
    }

    #[test]
    fn sort_comes_apart_and_back_together() {
        for (index, (_, _, down, up)) in SORTS.iter().enumerate() {
            assert_eq!(split_sort(down), (index, true), "{down}");
            assert_eq!(split_sort(up), (index, false), "{up}");
            assert_eq!(join_sort(index, true), *down);
            assert_eq!(join_sort(index, false), *up);
        }
    }

    #[test]
    fn unknown_sort_falls_back_to_the_default() {
        // Настройки мог записать прежний выпуск: падать из-за них нельзя.
        assert_eq!(split_sort(""), (0, true));
        assert_eq!(split_sort("whatever"), (0, true));
        assert_eq!(join_sort(99, true), "added_new");
    }

    #[test]
    fn direction_is_named_for_reading_aloud() {
        // Видимого текста у кнопки нет — только стрелка; вслух она обязана
        // называть и измерение, и сторону.
        assert_eq!(
            direction_label("added_new"),
            "Сортировка: по добавлению, по убыванию"
        );
        assert_eq!(
            direction_label("title_asc"),
            "Сортировка: по алфавиту, по возрастанию"
        );
        assert_eq!(
            direction_label("rating_high"),
            "Сортировка: по рейтингу, по убыванию"
        );
    }
}

/// Переключатель вида «Списков» в ряду управления.
///
/// Десктоп — два значка (`squares-four`, `rows`), `role="radiogroup"`: это
/// выбор значения. Телефон — одна кнопка-значок в цели 44, показывающая вид,
/// на который переключит: два значка рядом там занимали бы место сортировки.
#[component]
fn ViewToggle(
    view: RwSignal<String>,
    narrow: RwSignal<bool>,
    on_change: Callback<String>,
) -> impl IntoView {
    const OPTIONS: [(&str, &str, &str); 2] = [
        ("grid", "Сетка", "squares-four"),
        ("list", "Строки", "rows"),
    ];
    view! {
        <Show
            when=move || narrow.get()
            fallback=move || {
                view! {
                    <div class="view-toggle" role="radiogroup" aria-label="Вид списка">
                        {OPTIONS
                            .into_iter()
                            .map(|(id, label, icon)| {
                                let on = Signal::derive(move || view.get() == id);
                                view! {
                                    <button
                                        class="view-toggle-option"
                                        class:view-toggle-option--on=move || on.get()
                                        type="button"
                                        role="radio"
                                        aria-checked=move || if on.get() { "true" } else { "false" }
                                        aria-label=label
                                        title=label
                                        on:click=move |_| on_change.run(id.to_string())
                                    >
                                        <Icon name=icon size=IconSize::Md />
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                }
            }
        >
            {move || {
                let (next, label, icon) = if view.get() == "list" {
                    ("grid", "Показать сеткой", "squares-four")
                } else {
                    ("list", "Показать строками", "rows")
                };
                view! {
                    <button
                        class="btn btn--ghost lists-view-switch"
                        type="button"
                        aria-label=label
                        title=label
                        on:click=move |_| on_change.run(next.to_string())
                    >
                        <Icon name=icon size=IconSize::Lg />
                    </button>
                }
            }}
        </Show>
    }
}
