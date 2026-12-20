//! Каркас: рейка навигации, верхняя строка и контейнер экранов.
//!
//! Панель живёт вне контейнера экранов — иначе каждый экран нарисовал бы свою.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::bridge::{self, ProxyBase, Release};
use crate::catalog::{Catalog, CatalogFilters};
use crate::collections::{CollectionScreen, Collections};
use crate::components::{
    Avatar, BackButton, Hero, HeroBar, ToastHost, Toasts, ask_collection_search, ask_list_search,
    ask_people_search,
};
use crate::downloads::Downloads;
use crate::icon::{Icon, IconSize};
use crate::lists::Lists;
use crate::nav::{Motion, Nav, Screen as ScreenKind, TABS, Tab};
use crate::overview::{Overview, ScheduleScreen};
use crate::overview_blocks::ShelfScreen;
use crate::popular::PopularScreen;
use crate::profile::ProfileScreen;
use crate::release::ReleaseScreen;
use crate::release_blocks::CommentsScreen;
use crate::screen::{Screen, Width};
use crate::search::Search;
use crate::settings::SettingsScreen;

/// Шина изменений: кто-то поменял состояние релиза, остальные экраны должны
/// узнать.
///
/// Экраны не размонтируются (ADR-011), поэтому список, показанный час назад,
/// сам о правке не узнает. Отдельная шина, а не перезапрос при показе: из
/// «Смотрю» релиз надо убрать сразу, а не через минуту.
#[derive(Clone, Copy)]
pub struct Mutations {
    /// Релиз, его новый список (`None` — вынут отовсюду) и номер события.
    pub list: RwSignal<Option<(i64, Option<String>, u32)>>,
    /// Релиз и попал ли он в избранное.
    pub favorite: RwSignal<Option<(i64, bool, u32)>>,
    /// Плеер записал прогресс: релиз, источник и отметка серии от ядра.
    /// По нему обновляются отметки серий на всех экранах этого релиза.
    pub progress: RwSignal<Option<(i64, i64, bridge::EpisodeMark, u32)>>,
    /// Счётчик событий списков и избранного — отдельно от самих событий:
    /// `forget` стирает последнее событие, а номера обязаны расти дальше.
    ticket: StoredValue<u32>,
}

impl Mutations {
    fn new() -> Self {
        Self {
            list: RwSignal::new(None),
            favorite: RwSignal::new(None),
            progress: RwSignal::new(None),
            ticket: StoredValue::new(0),
        }
    }

    fn next_ticket(&self) -> u32 {
        self.ticket
            .try_update_value(|value| {
                *value += 1;
                *value
            })
            .unwrap_or(1)
    }

    /// Забывает последние события списков и избранного — при смене входа.
    ///
    /// Шина хранит последнее событие, и новая карточка читает его при
    /// создании. После выхода или входа под другим аккаунтом это событие —
    /// чужое: карточка релиза, пришедшая с сервера без списка, получала
    /// пилюлю «Смотрю» прежнего хозяина.
    pub fn forget(&self) {
        let _ = self.list.try_set(None);
        let _ = self.favorite.try_set(None);
    }

    /// Сообщает о записанном прогрессе серии.
    pub fn progress(&self, release_id: i64, source_id: i64, mark: bridge::EpisodeMark) {
        let ticket = self
            .progress
            .try_get_untracked()
            .flatten()
            .map_or(0, |(_, _, _, n)| n)
            + 1;
        let _ = self
            .progress
            .try_set(Some((release_id, source_id, mark, ticket)));
    }

    /// Сообщает о переносе релиза в список.
    pub fn moved(&self, release_id: i64, list: Option<String>) {
        let ticket = self.next_ticket();
        self.list.set(Some((release_id, list, ticket)));
    }

    /// Сообщает об изменении «избранного».
    pub fn favorited(&self, release_id: i64, on: bool) {
        let ticket = self.next_ticket();
        self.favorite.set(Some((release_id, on, ticket)));
    }
}

/// Кто вошёл. `None` — входа нет.
#[derive(Clone, Copy)]
pub struct Account(pub RwSignal<Option<bridge::Account>>);

/// Шина входа: вошли или вышли — номер поколения вырос.
///
/// Экраны не размонтируются (ADR-011), поэтому личный экран, открытый до
/// входа, сам о нём не узнает: профиль так и остаётся с плашкой «Нужен
/// вход», пока окно не перезапустят. Отдельная шина, а не подписка на
/// `Account`: перечитать надо и то, что от самого аккаунта не зависит —
/// списки, коллекции, свою оценку релиза.
#[derive(Clone, Copy)]
pub struct Auth(pub RwSignal<u32>);

impl Auth {
    /// Сообщает о смене входа: всё личное устарело.
    pub fn changed(self) {
        self.0.update(|value| *value += 1);
    }

    /// Подписывает экран на смену входа.
    ///
    /// Первое срабатывание эффекта — подписка, а не команда. `is_active`
    /// здесь не спрашиваем намеренно, в отличие от «Обновить»: невидимый
    /// экран обязан перечитать себя сам, иначе возврат на него покажет
    /// чужое — или «Нужен вход» после входа.
    pub fn on_change(self, reload: impl Fn() + 'static) {
        Effect::new(move |previous: Option<u32>| {
            let ticket = self.0.get();
            if previous.is_some_and(|was| was != ticket) {
                reload();
            }
            ticket
        });
    }
}

/// Выбранная тема: `auto`, `dark`, `light` или `amoled`.
///
/// Общее состояние фронта, а не поле экрана настроек: переключатель обязан
/// перекрасить окно сразу, а не к следующему запуску. Хранит тему ядро
/// (`bridge::settings`), здесь — её копия, за которой следит эффект.
#[derive(Clone, Copy)]
pub struct Theme(pub RwSignal<String>);

/// Команды приложения, у которых нет своего места в разметке.
///
/// «Обновить» и «Случайный» приходят из меню и с клавиатуры, а исполняет их
/// показанный экран. Счётчик, а не флаг: два нажатия подряд — два действия.
#[derive(Clone, Copy)]
pub struct Commands {
    pub refresh: RwSignal<u32>,
    pub random: RwSignal<u32>,
    /// «Открыть фильтр каталога» — из строки поиска (F5, `docs/ux/`).
    pub filters: RwSignal<u32>,
}

impl Commands {
    /// Подписывает экран на «Обновить»: меню приложения, Cmd+R, жест на
    /// телефоне.
    ///
    /// Первое срабатывание эффекта — подписка, а не команда. Скрытые экраны
    /// команду пропускают: она адресована тому, что перед глазами, а экраны
    /// не размонтируются (ADR-011) — иначе Cmd+R в «Списках» перезапрашивал
    /// бы и каталог.
    pub fn on_refresh(self, reload: impl Fn() + 'static) {
        let active = crate::screen::is_active();
        // Экран умеет обновляться — значит, при возврате на устаревший ему
        // есть что предложить (`screen.rs`, «Обновить» сверху).
        if let Some(crate::screen::Refreshable(flag)) = use_context() {
            flag.set_value(true);
        }
        Effect::new(move |previous: Option<u32>| {
            let ticket = self.refresh.get();
            if previous.is_some_and(|was| was != ticket) && active.get_untracked() {
                reload();
            }
            ticket
        });
    }
}

impl Commands {
    fn new() -> Self {
        Self {
            refresh: RwSignal::new(0),
            random: RwSignal::new(0),
            filters: RwSignal::new(0),
        }
    }

    /// Публичная: тот же «Обновить» вызывает и жест на телефоне
    /// (`screen.rs`), а не только меню и клавиатура.
    pub fn fire(signal: RwSignal<u32>) {
        signal.update(|value| *value += 1);
    }
}

/// Недосмотренное по релизам: доля просмотра последней начатой серии, 0–100.
///
/// Прогресс локальный и живёт в ядре (`continue_watching`); здесь — его
/// снимок на всё приложение, чтобы карточка показала полоску недосмотренного
/// (DESIGN.md, «Карточка релиза», `card-progress`), не спрашивая ядро сама:
/// карточек сотни. Перечитывается при старте и всякий раз, как плеер
/// записал прогресс (`Mutations::progress`).
#[derive(Clone, Copy)]
pub struct Watching(pub RwSignal<std::collections::HashMap<i64, f64>>);

/// Сколько недосмотренного держать в снимке: больше, чем человек начинает.
const WATCHING_LIMIT: usize = 500;

impl Watching {
    fn reload(self) {
        leptos::task::spawn_local(async move {
            if let Ok(found) = bridge::continue_watching(WATCHING_LIMIT).await {
                let map = found
                    .into_iter()
                    .map(|item| {
                        let share = crate::overview::watched_percent(item.seconds, item.duration);
                        (item.release_id, share)
                    })
                    .filter(|(_, share)| *share > 0.0)
                    .collect();
                let _ = self.0.try_set(map);
            }
        });
    }
}

#[component]
pub fn App() -> impl IntoView {
    let nav = Nav::new();
    provide_context(nav);
    // Очередь тостов одна на приложение: у обратимого действия «Отменить»
    // здесь, а не в диалоге подтверждения.
    provide_context(Toasts::new(Callback::new(move |()| {
        crate::settings::open_sign_in(nav)
    })));
    let commands = Commands::new();
    provide_context(commands);
    let mutations = Mutations::new();
    provide_context(mutations);
    let watching = Watching(RwSignal::new(std::collections::HashMap::new()));
    provide_context(watching);
    // Снимок недосмотренного: при старте, после каждой записи прогресса и
    // при смене раздела — прогресс пишут и мимо плеера этой вкладки
    // (другой стек, скачанное), а вызов локальный и дешёвый.
    Effect::new(move |_| {
        mutations.progress.track();
        nav.tab.track();
        watching.reload();
    });

    // Адрес прокси приезжает после первой отрисовки, поэтому сигналом:
    // иначе карточки навсегда останутся со ссылками мимо ресайза.
    let proxy = RwSignal::new(None::<String>);
    provide_context(ProxyBase(proxy));
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            match bridge::proxy_base().await {
                Ok(base) => {
                    bridge::log("info", &format!("прокси картинок: {base}"));
                    let _ = proxy.try_set(Some(base));
                }
                Err(error) => bridge::log(
                    "error",
                    &format!("адрес прокси не получен: {}", error.message),
                ),
            }
        });
    });

    let account = RwSignal::new(None::<bridge::Account>);
    let read_account = move || {
        leptos::task::spawn_local(async move {
            account.set(bridge::current_account().await.ok().flatten());
        });
    };
    // Вход нужен не только шапке: на экране релиза им подписан блок своей
    // оценки — аватар вместо слова «ваша».
    provide_context(Account(account));
    Effect::new(move |_| read_account());
    // Токен ядро читает из связки ключей в фоне: на macOS система может
    // спросить разрешение и ждать ответа сколько угодно. До ответа окно уже
    // нарисовано и показывает «Войти» — по готовности перечитываем.
    bridge::on_event("auth://ready", move |_| read_account());

    // Вход и выход: шапка обязана назвать нового хозяина, а личные экраны —
    // перечитать себя. Аккаунт перечитываем здесь, поколение поднимают
    // настройки: только они знают, что запрос удался.
    let auth = Auth(RwSignal::new(0));
    provide_context(auth);
    auth.on_change(read_account);
    auth.on_change(move || mutations.forget());

    // Тема хранится в настройках ядра, а не во фронте: она переживает
    // перезапуск и общая для всех окон. Во фронте — сигнал, потому что
    // переключатель в настройках обязан перекрасить окно сразу.
    //
    // Стартовое значение — то, что хозяин окна прочитал из настроек до
    // загрузки страницы (`bridge::boot_theme`, этап 11): иначе до ответа
    // `settings` окно красилось по системе, и выбравший тёмную при светлой
    // системе видел вспышку. Ответ ядра потом подтверждает его.
    let theme = RwSignal::new(bridge::boot_theme());
    provide_context(Theme(theme));
    provide_context(crate::settings::PartTitle(RwSignal::new(None)));
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            leptos::task::spawn_local(async move {
                if let Ok(settings) = bridge::settings().await {
                    let _ = theme.try_set(settings.theme);
                }
            });
        }
    });
    // «Как в системе» обязано идти за системой и после запуска: оформление
    // macOS переключается по расписанию, а окно остаётся открытым.
    let system_dark = RwSignal::new(true);
    watch_system_theme(system_dark);
    // Сразу, а не эффектом: эффект отработает уже после первого рендера.
    apply_theme(&theme.get_untracked(), system_dark.get_untracked());
    Effect::new(move |_| apply_theme(&theme.get(), system_dark.get()));

    // Заголовок окна: на macOS это единственное место, где видно, что открыто.
    Effect::new(move |_| {
        let title = nav.top().title();
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            document.set_title(&format!("{title} — AnixApp"));
        }
    });

    // Пункты меню делают то же, что клавиши: одно поведение, две точки входа.
    // Меню на macOS — это и есть сочетания клавиш, поэтому экран без анимации.
    bridge::on_event("menu://command", move |id| match id.as_str() {
        "back" => {
            if nav.go_back() {
                nav.motion.set(Motion::Instant);
            }
        }
        "search" => {
            nav.select(Tab::Search);
            nav.motion.set(Motion::Instant);
        }
        "settings" => {
            nav.select(Tab::Settings);
            nav.motion.set(Motion::Instant);
        }
        "refresh" => Commands::fire(commands.refresh),
        "random" => Commands::fire(commands.random),
        other => {
            if let Some(tab) = other.strip_prefix("tab:").and_then(Tab::from_id) {
                nav.select(tab);
                nav.motion.set(Motion::Instant);
            }
        }
    });

    // Очередь загрузок целиком — общая на приложение: счётчик в панели,
    // отметка «скачана» в строке серии на странице релиза.
    let queue = RwSignal::new(Vec::<bridge::DownloadEntry>::new());
    provide_context(crate::downloads::Queue(queue));
    let queued = queued_downloads(queue);

    expose_smoke_hooks(nav, auth, expect_context::<Toasts>());
    install_deep_links(nav, expect_context::<Toasts>());

    view! {
        <div class="shell">
            <Sidebar queued=queued />
            <div class="main">
                <Header account=account queued=queued />
                <ConnectionBar />
                <div class="screens" data-motion=move || nav.motion.get().attr()>
                    {TABS
                        .into_iter()
                        .map(|tab| view! { <TabStack tab=tab /> })
                        .collect_view()}
                </div>
            </div>
            <Tabbar />
            <ToastHost />
        </div>
    }
}

/// Плашка «нет соединения» под шапкой.
///
/// Одна на приложение: связь одна, и каждый экран говорил о её потере
/// по-своему — строкой ошибки с текстом `reqwest`. Теперь экран остаётся
/// с тем, что успело загрузиться, а о связи говорит каркас.
///
/// Пока связи нет, плашка сама пробует её: через 2 с, потом через 4, 8 — и
/// не реже раза в 30 с. Вернулась — тост, и показанный экран перезапрашивает
/// себя, но только если он показывает ошибку: экран с содержимым не трогаем,
/// перезапрос сбросил бы догруженное и место прокрутки.
#[component]
fn ConnectionBar() -> impl IntoView {
    let offline = bridge::offline();
    let toasts = expect_context::<Toasts>();
    let commands = expect_context::<Commands>();
    let probing = StoredValue::new(false);
    let checking = RwSignal::new(false);

    let start = move || {
        if probing.get_value() {
            return;
        }
        probing.set_value(true);
        let offline = bridge::offline();
        leptos::task::spawn_local(async move {
            let mut delay = 2_000;
            while offline.get_untracked() {
                pause(delay).await;
                if !offline.get_untracked() || bridge::probe().await {
                    break;
                }
                delay = (delay * 2).min(30_000);
            }
            // Плашка живёт всё время работы, но правило одно: после `await`
            // — только `try_*` (CLAUDE.md).
            let _ = probing.try_set_value(false);
        });
    };

    // Переходы признака: пропала — пробовать; вернулась — сказать и
    // перезапросить показанное, если оно сломано.
    {
        let offline = offline.clone();
        Effect::new(move |was: Option<bool>| {
            let now = offline.get();
            if now && was != Some(true) {
                start();
            }
            if !now && was == Some(true) {
                toasts.show("Соединение восстановлено", None);
                let broken = crate::nav::active_screen().is_some_and(|screen| {
                    screen
                        .query_selector(".error, .state--error")
                        .ok()
                        .flatten()
                        .is_some()
                });
                if broken {
                    Commands::fire(commands.refresh);
                }
            }
            now
        });
    }

    // Система знает о потере сети раньше нас: плашка встаёт сразу, не
    // дожидаясь сбоя запроса. О возвращении она знает хуже — `online`
    // приходит и при сети без выхода в интернет, — поэтому только пробуем.
    let lost = window_event_listener(leptos::ev::offline, |_| bridge::set_offline(true));
    let found = window_event_listener(leptos::ev::online, move |_| {
        leptos::task::spawn_local(async move {
            bridge::probe().await;
        });
    });
    on_cleanup(move || {
        lost.remove();
        found.remove();
    });

    let retry = move || {
        if checking.get_untracked() {
            return;
        }
        checking.set(true);
        leptos::task::spawn_local(async move {
            if !bridge::probe().await {
                toasts.show("Соединения всё ещё нет", None);
            }
            let _ = checking.try_set(false);
        });
    };

    let shown = Signal::derive(move || offline.get());
    view! {
        <Show when=move || shown.get()>
            // DESIGN.md, «Состояния списка», «нет сети»: `surface-card-inner`,
            // `wifi-slash` 20 `warning-text`, «Повторить» — secondary. Про
            // кэш плашка молчит: она не знает, есть ли он у экрана. Есть —
            // экран показывает его, нет — своё состояние ошибки.
            <div class="connection-bar" role="status" data-connection="offline">
                <Icon name="wifi-slash" size=IconSize::Md />
                <p class="connection-bar-text">
                    "Нет связи с сервером"
                </p>
                <button
                    class="btn btn--secondary connection-bar-retry"
                    type="button"
                    disabled=move || checking.get()
                    on:click=move |_| retry()
                >
                    {move || if checking.get() { "Проверяю…" } else { "Повторить" }}
                </button>
            </div>
        </Show>
    }
}

/// Пауза без замыкания на нашей стороне: `resolve` промиса и есть функция
/// для таймера, держать живым нечего (CLAUDE.md, «замыкание в `setTimeout`»).
async fn pause(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Стек одной вкладки. Экраны не размонтируются: возврат должен показать тот
/// же список в том же месте, а не перезапросить его с первой страницы.
#[component]
fn TabStack(tab: Tab) -> impl IntoView {
    let nav = expect_context::<Nav>();
    view! {
        <Show when=move || nav.visited(tab)>
            <For
                each=move || nav.stack(tab)
                key=|entry| entry.key.clone()
                children=move |entry| {
                    let key = entry.key.clone();
                    let active_key = entry.key.clone();
                    // Запомнено: переход будит этот расчёт у каждого
                    // смонтированного экрана, а значение меняется у двух —
                    // того, с которого ушли, и того, на который пришли.
                    // Остальным и их эффектам (прокрутка, плеер, полоса
                    // вкладок) просыпаться незачем.
                    let active: Signal<bool> = Memo::new(move |_| {
                        nav.tab.get() == tab && nav.top_key_is(&active_key)
                    })
                    .into();
                    let width = match &entry.screen {
                        // Настройки — две колонки (навигация и раздел в
                        // ширину чтения): шире, чем одна читаемая колонка.
                        ScreenKind::Tab(Tab::Settings) => Width::Detail,
                        // Релиз делит экран на панели сам.
                        ScreenKind::Release(_) => Width::Panes,
                        // Коллекция собрана из частей релиза — и панели её.
                        ScreenKind::Collection(_) => Width::Panes,
                        // Комментарии — сплошной текст: читаемая ширина, а не
                        // вся страница детали.
                        ScreenKind::Comments { .. } => Width::Reading,
                        // Части франшизы — столбик строк, как комментарии.
                        ScreenKind::Franchise { .. } => Width::Reading,
                        _ => Width::Full,
                    };
                    // Экран со своей крупной шапкой на телефоне живёт без
                    // строки приложения — и сам отступает от строки
                    // состояния (каскад по `data-own-header`).
                    let own_header = entry.screen.has_own_header();
                    let screen = entry.screen.clone();
                    // Герой экрана и строка, сменяющая плавающую «назад»,
                    // когда он ушёл (`HeroBar`). Своя на каждый экран, а
                    // не одна в каркасе: экран прокручивается сам, и
                    // наблюдать надо его героя.
                    let fallback = entry.title();
                    if own_header {
                        Hero::provide();
                    }
                    view! {
                        <Screen key=key active=active width=width own_header=own_header>
                            {own_header.then(|| view! { <HeroBar fallback=fallback.clone() /> })}
                            {match screen {
                                ScreenKind::Release(release) => {
                                    view! { <ReleaseScreen release=*release /> }.into_any()
                                }
                                ScreenKind::Tab(Tab::Catalog) => view! { <Catalog /> }.into_any(),
                                ScreenKind::Tab(Tab::Lists) => view! { <Lists /> }.into_any(),
                                ScreenKind::Collection(collection) => {
                                    view! { <CollectionScreen collection=collection /> }.into_any()
                                }
                                ScreenKind::Comments { of, title } => {
                                    view! {
                                        <CommentsScreen of=of title=title />
                                    }
                                        .into_any()
                                }
                                ScreenKind::Franchise { id, count, here, .. } => {
                                    view! {
                                        <crate::release_blocks::FranchiseScreen
                                            franchise_id=id
                                            count=count
                                            here=here
                                        />
                                    }
                                        .into_any()
                                }
                                // Раздел коллекций живёт сразу двумя экранами:
                                // корнем своей вкладки под мышью и вложенным
                                // поверх «Обзора» на телефоне.
                                ScreenKind::Tab(Tab::Collections) | ScreenKind::Collections => {
                                    view! { <Collections /> }.into_any()
                                }
                                ScreenKind::Tab(Tab::Downloads) => {
                                    view! { <Downloads /> }.into_any()
                                }
                                ScreenKind::Tab(Tab::Overview) => view! { <Overview /> }.into_any(),
                                // Полка «Обзора» целиком: «Показать все».
                                ScreenKind::Shelf(kind) => {
                                    view! { <ShelfScreen kind=kind /> }.into_any()
                                }
                                // «Популярное»: вложенный экран, как
                                // `fragment_top_tabs` в оригинале.
                                ScreenKind::Popular => view! { <PopularScreen /> }.into_any(),
                                ScreenKind::Tab(Tab::Schedule) => {
                                    view! { <ScheduleScreen /> }.into_any()
                                }
                                ScreenKind::Tab(Tab::Search) => view! { <Search /> }.into_any(),
                                ScreenKind::Tab(Tab::Settings) => {
                                    view! { <SettingsScreen /> }.into_any()
                                }
                                ScreenKind::Tab(Tab::Profile) => {
                                    view! { <ProfileScreen /> }.into_any()
                                }
                                ScreenKind::Profile(id) => {
                                    view! { <ProfileScreen id=id /> }.into_any()
                                }
                                // Фильтр каталога на телефоне: отдельный
                                // экран, состояние берёт из шины каталога.
                                ScreenKind::Filters => {
                                    view! { <CatalogFilters /> }.into_any()
                                }
                            }}
                        </Screen>
                    }
                }
            />
        </Show>
    }
}

/// Сколько загрузок в работе: значок в шапке телефона и счётчик пункта
/// «Загрузки» боковой панели (DESIGN.md → «Боковая панель»). Один подсчёт
/// на приложение — оба места показывают одно число. Ядро само сообщает о
/// продвижении (`anix://downloads`), опрашивать незачем.
fn queued_downloads(all: RwSignal<Vec<bridge::DownloadEntry>>) -> Signal<usize> {
    let queued = RwSignal::new(0_usize);
    let count_downloads = move || {
        leptos::task::spawn_local(async move {
            if let Ok(entries) = bridge::downloads().await {
                let waiting = entries
                    .iter()
                    .filter(|entry| matches!(entry.status(), "queued" | "running"))
                    .count();
                let _ = queued.try_set(waiting);
                let _ = all.try_set(entries);
            }
        });
    };
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            count_downloads();
        }
    });
    bridge::on_event("anix://downloads", move |_| count_downloads());
    queued.into()
}

/// Пункты рейки навигации, сверху вниз. «Настройки» стоят отдельно —
/// прижаты к низу. «Поиска» в рейке нет (F9, `docs/ux/`): вход в него один —
/// пилюля в верхней строке с ⌘K.
const RAIL: [Tab; 7] = [
    Tab::Overview,
    Tab::Catalog,
    Tab::Schedule,
    Tab::Collections,
    Tab::Lists,
    Tab::Downloads,
    Tab::Profile,
];

/// Рейка навигации десктопа (DESIGN.md, «Рейка навигации»): ширина 96,
/// пункт — значок 24 в пилюле 56×32 и подпись под ним, «Настройки» внизу.
///
/// Класс `.sidebar` остался от боковой панели первой версии: на нём стоят
/// зацепки самопроверки, а короткое `.rail` занято полкой (`Rail`).
/// Кнопки меню сверху, как на макете, нет: действия за ней в коде нет —
/// раскрытая рейка не решена (DESIGN.md, «Открытые вопросы»).
#[component]
fn Sidebar(queued: Signal<usize>) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let item = move |tab: Tab| {
        view! {
            <button
                class="nav-item"
                type="button"
                // Зацепка самопроверки: какая вкладка сейчас,
                // чтобы вернуть её за собой.
                data-tab=tab.id()
                aria-current=move || {
                    if nav.tab.get() == tab { Some("page") } else { None }
                }
                on:click=move |_| nav.select(tab)
            >
                // Текущий раздел — пилюля под значком и тот же значок в
                // заливке; остальные — контур (DESIGN.md, «Нижняя панель»).
                <span class="nav-glyph" aria-hidden="true">
                    <Icon
                        name=tab.icon()
                        size=IconSize::Lg
                        filled=Signal::derive(move || nav.tab.get() == tab)
                    />
                </span>
                <span class="nav-label">{tab.label()}</span>
                // Счётчик очереди загрузок — меткой у пилюли, пока не
                // ноль. Доступное имя пункта — подпись, число читается
                // следом.
                {(tab == Tab::Downloads)
                    .then(|| {
                        view! {
                            <Show when=move || { queued.get() > 0 }>
                                <span class="nav-count">{move || queued.get()}</span>
                            </Show>
                        }
                    })}
            </button>
        }
    };

    view! {
        <nav class="sidebar" aria-label="Разделы">
            {RAIL.into_iter().map(item).collect_view()}
            <div class="sidebar-spacer"></div>
            {item(Tab::Settings)}
        </nav>
    }
}

/// Разделы, которые помещаются в нижнюю панель телефона.
///
/// Девять пунктов бокового меню в панель не влезают — там принято от трёх
/// до пяти. Эти четыре покрывают ежедневный путь; остальные уходят в меню
/// «Ещё» в шапке, тоже только на телефоне.
///
/// Поиска здесь нет намеренно: отдавать ему целый слот расточительно, когда
/// он живёт пилюлей в шапке (так же устроен оригинал — `fragment_tabs`).
/// Коллекций тоже нет — заходят в них редко, а слот стоит дорого: теперь
/// это плитка на «Обзоре», открывающая раздел вложенным экраном, и вкладка
/// «Коллекции» в «Списках» для своих (замечание пользователя). Под мышью
/// боковое меню оставляет их разделом.
const TABBAR: [Tab; 4] = [Tab::Overview, Tab::Catalog, Tab::Lists, Tab::Profile];

/// Нижняя навигация телефона. На широком экране скрыта: там боковое меню.
#[component]
fn Tabbar() -> impl IntoView {
    let nav = expect_context::<Nav>();
    // Какой пункт панели считать текущим.
    //
    // Разделов девять, а слотов четыре: Поиск, Расписание, Коллекции,
    // Настройки и Загрузки в панель не попали, и на них не подсвечивался ни
    // один пункт — панель переставала отвечать на «где я». Подсвечиваем ту
    // вкладку, из которой ушли: у каждой свой стек (ADR-011), и возврат в
    // неё вернёт человека ровно туда, откуда он шагнул в сторону.
    let current = RwSignal::new(
        TABBAR
            .into_iter()
            .find(|tab| *tab == nav.tab.get_untracked())
            .unwrap_or(TABBAR[0]),
    );
    Effect::new(move |_| {
        let tab = nav.tab.get();
        if TABBAR.contains(&tab) {
            current.set(tab);
        }
    });
    view! {
        // На экране фильтра панели нет: внизу закреплены «Сбросить» и
        // «Применить», а две полосы друг над другом съедали низ экрана
        // и путали, какая из них «уходит» (ревью 2026-11-08).
        <nav
            class="tabbar"
            class:tabbar--hidden=move || {
                // Без нижней панели — комментарии, загрузки и настройки
                // (DESIGN.md версии 2, «Остальные экраны телефона»): выход
                // с них — стрелка шапки, а пункт панели, из которого ушли,
                // остаётся отмеченным (`aria-current`).
                matches!(
                    nav.top().screen,
                    crate::nav::Screen::Filters
                        | crate::nav::Screen::Comments { .. }
                        | crate::nav::Screen::Tab(Tab::Settings | Tab::Downloads)
                )
            }
            aria-label="Разделы"
        >
            {TABBAR
                .into_iter()
                .map(|tab| {
                    view! {
                        <button
                            class="tabbar-item"
                            type="button"
                            aria-current=move || {
                                if current.get() == tab { Some("page") } else { None }
                            }
                            on:click=move |_| nav.select(tab)
                        >
                            // Текущий пункт — пилюля 56×32 под значком и
                            // сам значок в заливке (DESIGN.md → «Нижняя
                            // панель»); форму рисует каскад.
                            <span class="tabbar-glyph" aria-hidden="true">
                                <Icon
                                    name=tab.icon()
                                    size=IconSize::Lg
                                    filled=Signal::derive(move || current.get() == tab)
                                />
                            </span>
                            <span class="tabbar-label">{tab.label()}</span>
                        </button>
                    }
                })
                .collect_view()}
        </nav>
    }
}

/// Что ищет пилюля в шапке. Зависит от раздела: в оригинале
/// (`fragment_tabs`) поиск в шапке ищет там, где стоишь, — на «Закладках»
/// по закладкам, а не по всему каталогу.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// Весь каталог: отдельный экран поиска.
    Releases,
    /// Показанный список — поле раскрывается прямо в шапке.
    List,
    /// Коллекции — тоже на месте.
    Collections,
    /// Люди: `search/profiles`. Выдача — на самом экране профиля, поверх
    /// своего. Искать аниме из раздела про людей значит обещать одно, а
    /// показывать другое (замечание пользователя после теста APK).
    People,
}

impl Scope {
    fn of(tab: Tab) -> Self {
        match tab {
            Tab::Lists => Scope::List,
            Tab::Collections => Scope::Collections,
            Tab::Profile => Scope::People,
            _ => Scope::Releases,
        }
    }

    /// Подсказка в пилюле: она же обещание, что найдётся.
    fn hint(self) -> &'static str {
        match self {
            Scope::Releases => "Поиск аниме",
            Scope::List => "Поиск в списке",
            Scope::Collections => "Поиск коллекций",
            Scope::People => "Поиск людей",
        }
    }

    /// Куда уходит набранное.
    fn ask(self, query: &str) {
        match self {
            Scope::Releases => {}
            Scope::List => ask_list_search(query),
            Scope::Collections => ask_collection_search(query),
            Scope::People => ask_people_search(query),
        }
    }
}

#[component]
fn Header(account: RwSignal<Option<bridge::Account>>, queued: Signal<usize>) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let field = NodeRef::<leptos::html::Input>::new();
    // Раскрытая пилюля: на «Списках» и «Коллекциях» она превращается в поле
    // прямо в шапке, а не уводит на другой экран — искать надо там, где
    // стоишь, и выдача перед глазами.
    let open = RwSignal::new(false);
    let query = RwSignal::new(String::new());
    // Область считается по верхнему экрану стека, а не только по вкладке:
    // экран коллекций теперь открывается поверх «Обзора», и пилюля над ним
    // должна искать коллекции, а не аниме (`Nav::search_scope`).
    let scope = Signal::derive(move || {
        if matches!(nav.top().screen, ScreenKind::Collections) {
            Scope::Collections
        } else {
            Scope::of(nav.tab.get())
        }
    });
    // Экран со своей крупной шапкой (релиз, коллекция, чужой профиль)
    // называет себя сам. На телефоне строки у него нет вовсе — её убирает
    // каскад, а «назад» плавает кнопкой поверх содержимого; на десктопе
    // строка остаётся, но без названия: оно уже есть в герое.
    let own_header = move || nav.nested() && nav.top().screen.has_own_header();
    // Раздел настроек, открытый на телефоне, называет себя в строке
    // (`settings::PartTitle`).
    let part_title = use_context::<crate::settings::PartTitle>();
    // Раздел без слота в нижней панели — «Поиск», «Расписание»,
    // «Настройки», «Загрузки». На телефоне в него попадают шагом из
    // другого раздела (пилюля, плитка «Обзора», значки шапки), и это шаг
    // внутрь, а не смена раздела: нижняя панель по-прежнему подсвечивает,
    // откуда пришли. Поэтому шапка у него та же, что у вложенного экрана, —
    // «назад» и заголовок, как у «Популярного» (`navigation-consistency`,
    // ревью Н5/Н6): прежде на «Поиске» оставались два значка, прижатые
    // влево, без «назад» и без имени экрана.
    //
    // «Коллекции» сюда не входят: на телефоне их открывает плитка
    // вложенным экраном (`Screen::Collections`), а корень вкладки живёт
    // только под мышью — со своей пилюлей «Поиск коллекций».
    let aside = move || {
        let tab = nav.tab.get();
        !nav.nested() && !TABBAR.contains(&tab) && tab != Tab::Collections
    };
    let stepped = move || nav.nested() || aside();
    // Экран «Поиск» на десктопе: запрос набирают прямо в пилюле верхней
    // строки (DESIGN.md версии 2, «Поиск»). На телефоне поле стоит на самом
    // экране, под строкой «назад + Поиск».
    let desk = crate::catalog::media_signal("(min-width: 720px)");
    let searching = move || desk.get() && nav.tab.get() == Tab::Search && !nav.nested();
    let search_text = crate::components::search_text();
    let search_field = NodeRef::<leptos::html::Input>::new();
    // Каретка в поле при каждом входе на экран: по Cmd+K, пилюле, «назад».
    Effect::new(move |_| {
        if !searching() {
            return;
        }
        queue_microtask(move || {
            if let Some(input) = search_field.get_untracked() {
                let _ = input.focus();
            }
        });
    });

    // Запрос принадлежит разделу: уходя, снимаем отбор и закрываем поле.
    // Иначе «Списки» остались бы отфильтрованными по слову, которое
    // человек набирал полчаса назад и с экрана уже не видит.
    // Следим за областью, а не за вкладкой: уход с вложенного экрана
    // коллекций назад на «Обзор» — тоже смена области.
    Effect::new(move |previous: Option<Scope>| {
        let now = scope.get();
        if let Some(was) = previous
            && was != now
        {
            if !query.with_untracked(|value| value.is_empty()) {
                was.ask("");
            }
            query.set(String::new());
            open.set(false);
        }
        now
    });

    let close = move || {
        if !query.with_untracked(|value| value.is_empty()) {
            scope.get_untracked().ask("");
        }
        query.set(String::new());
        open.set(false);
    };

    let activate = move || {
        if scope.get_untracked() == Scope::Releases {
            nav.select(Tab::Search);
            return;
        }
        open.set(true);
        // Микрозадачей, а не сразу: поля ещё нет в документе — его только
        // что создал `Show`. И не rAF: кадров у перекрытого окна нет.
        queue_microtask(move || {
            if let Some(input) = field.get_untracked() {
                let _ = input.focus();
            }
        });
    };

    view! {
        <header
            class="header"
            // `data-nested` — для каскада телефона: строка «назад +
            // заголовок» и у вложенного экрана, и у раздела без слота в
            // нижней панели. `data-aside` различает их под мышью: там
            // раздел — пункт бокового меню, и «назад» ему не нужна.
            data-nested=move || if stepped() { "true" } else { "false" }
            data-aside=move || if aside() { "true" } else { "false" }
            data-own-header=move || if own_header() { "true" } else { "false" }
            data-searching=move || searching().then_some("true")
        >
            <Show when=stepped>
                <BackButton />
            </Show>
            // Заголовок раздела виден под мышью. На телефоне его прячет
            // каскад: раздел назван нижней панелью, и повторять его имя
            // значит отнимать ширину у поиска (`docs/UX-AUDIT.md`, 2.1).
            // У экрана со своей шапкой заголовка нет ни там, ни там: имя
            // релиза написано героем, и в строке оно дублировалось.
            <Show when=move || !own_header()>
                <h1>
                    {move || {
                        let part = part_title
                            .and_then(|slot| slot.0.get())
                            .filter(|_| nav.tab.get() == Tab::Settings && !nav.nested());
                        match part {
                            Some(part) => part.to_string(),
                            None => nav.top().title(),
                        }
                    }}
                </h1>
            </Show>
            // Пилюля поиска. На телефоне это единственный вход в поиск:
            // слот нижней панели отдан Коллекциям. Внутри релиза и
            // коллекции пилюля убрана — там шапку занимает название
            // (`.header[data-nested]`).
            <Show when=searching>
                {
                    let shown = search_text.clone();
                    let filled = search_text.clone();
                    view! {
                        <div class="search-box search-box--open search-box--screen">
                            <Icon name="magnifying-glass" size=IconSize::Lg />
                            <input
                                class="search-box-field search-field"
                                node_ref=search_field
                                type="search"
                                enterkeyhint="search"
                                placeholder="Поиск аниме"
                                aria-label="Поиск релизов"
                                prop:value=move || shown.get()
                                on:input=move |event| {
                                    if let Some(input) = event
                                        .target()
                                        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                                    {
                                        crate::components::type_search(&input.value());
                                    }
                                }
                                on:keydown=move |event: web_sys::KeyboardEvent| {
                                    match event.key().as_str() {
                                        // Enter ищет сразу, без задержки.
                                        "Enter" => {
                                            event.prevent_default();
                                            if let Some(input) = search_field.get_untracked() {
                                                crate::components::enter_search(&input.value());
                                            }
                                        }
                                        "Escape" => {
                                            event.prevent_default();
                                            crate::components::type_search("");
                                        }
                                        _ => {}
                                    }
                                }
                            />
                            <Show when=move || !filled.with(|value| value.is_empty())>
                                <button
                                    class="search-box-close search-box-clear search-field-clear"
                                    type="button"
                                    aria-label="Очистить поиск"
                                    on:click=move |_| {
                                        crate::components::type_search("");
                                        if let Some(input) = search_field.get_untracked() {
                                            let _ = input.focus();
                                        }
                                    }
                                >
                                    <Icon name="x" size=IconSize::Md />
                                </button>
                            </Show>
                        </div>
                    }
                }
            </Show>
            <Show
                when=move || open.get()
                fallback=move || {
                    view! {
                        <button
                            class="search-box"
                            type="button"
                            data-search-pill=move || match scope.get() {
                                Scope::Releases => "releases",
                                Scope::List => "list",
                                Scope::Collections => "collections",
                                Scope::People => "people",
                            }
                            aria-label=move || scope.get().hint()
                            // На самом экране поиска пилюля лишняя: поле уже
                            // перед глазами, а вторая строка поиска над
                            // первой ведёт туда, где стоишь.
                            hidden=move || nav.tab.get() == Tab::Search
                            on:click=move |_| activate()
                        >
                            <Icon name="magnifying-glass" size=IconSize::Lg />
                            <span class="search-box-label">{move || scope.get().hint()}</span>
                            <span class="kbd">{shortcut_hint()}</span>
                        </button>
                    }
                }
            >
                <div class="search-box search-box--open">
                    // Пилюля 48 на любой ширине — значок 24 (DESIGN.md,
                    // «Строка поиска»).
                    <Icon name="magnifying-glass" size=IconSize::Lg />
                    <input
                        class="search-box-field"
                        node_ref=field
                        type="search"
                        // Клавиша ввода на экранной клавиатуре — «Найти»,
                        // а не стрелка перевода строки (`input-type-keyboard`).
                        enterkeyhint="search"
                        placeholder=move || scope.get_untracked().hint()
                        aria-label=move || scope.get_untracked().hint()
                        prop:value=move || query.get()
                        on:input=move |event| {
                            if let Some(input) = event
                                .target()
                                .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                            {
                                let text = input.value();
                                query.set(text.clone());
                                scope.get_untracked().ask(&text);
                            }
                        }
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if event.key() == "Escape" {
                                event.prevent_default();
                                close();
                            }
                        }
                    />
                    // Один крестик, два смысла по очереди: пока набрано —
                    // очищает поле и оставляет каретку (`input-clear`),
                    // пустое — закрывает поиск. Два крестика рядом читались
                    // бы как одно действие, повторённое дважды.
                    <Show
                        when=move || !query.with(|value| value.is_empty())
                        fallback=move || {
                            view! {
                                <button
                                    class="search-box-close"
                                    type="button"
                                    aria-label="Закрыть поиск"
                                    on:click=move |_| close()
                                >
                                    <Icon name="x" size=IconSize::Md />
                                </button>
                            }
                        }
                    >
                        <button
                            class="search-box-close search-box-clear"
                            type="button"
                            aria-label="Очистить поиск"
                            on:click=move |_| {
                                query.set(String::new());
                                scope.get_untracked().ask("");
                                if let Some(input) = field.get_untracked() {
                                    let _ = input.focus();
                                }
                            }
                        >
                            <Icon name="x" size=IconSize::Md />
                        </button>
                    </Show>
                </div>
            </Show>
            // Распорщик — после пилюли: на десктопе она стоит слева, шириной
            // до 560, а «Войти» прижато к правому краю (DESIGN.md, «Строка
            // поиска»). На телефоне его нет — ширину забирает пилюля.
            <span class="grow"></span>
            // Загрузки — своя кнопка в шапке, с отметкой работающих
            // задач. Только на телефоне: под мышью раздел виден в боковом
            // меню, и второй вход туда же лишний.
            <button
                class="header-downloads"
                type="button"
                data-link="downloads"
                aria-label=move || {
                    match queued.get() {
                        0 => "Загрузки".to_string(),
                        count => format!("Загрузки, в работе {count}"),
                    }
                }
                title="Загрузки"
                on:click=move |_| nav.select(Tab::Downloads)
            >
                // Кнопка живёт только в телефонной шапке: значок 24 в цели 44.
                <Icon name="download-simple" size=IconSize::Lg />
                // Идущая загрузка — точка, а не число (DESIGN.md, «Шапка»):
                // сколько задач, говорит доступное имя и сам раздел.
                <Show when=move || { queued.get() > 0 }>
                    <span class="header-downloads-dot" aria-hidden="true"></span>
                </Show>
            </button>
            // Настройки — вторая кнопка шапки оригинала (`fragment_tabs`:
            // пилюля, шестерня, колокол). Только на телефоне: под мышью
            // раздел виден в боковом меню.
            <button
                class="header-settings"
                type="button"
                aria-label="Настройки"
                title="Настройки"
                on:click=move |_| nav.select(Tab::Settings)
            >
                <Icon name="gear-six" size=IconSize::Lg />
            </button>
            <div class="account">
                <Show
                    when=move || account.with(|value| value.is_some())
                    // Тональная кнопка 40 (DESIGN.md, «Кнопки»); форму даёт
                    // каскад по `.account-signin`.
                    // Без входа здесь действие, а не надпись «без входа»
                    // (`empty-nav-state`: объясни и дай действие; ревью D2).
                    // Ведёт туда, где вход живёт, — в настройки, и сразу
                    // ставит каретку в логин.
                    fallback=move || {
                        view! {
                            <button
                                class="btn account-signin"
                                type="button"
                                data-signin="header"
                                on:click=move |_| sign_in(nav)
                            >
                                "Войти"
                            </button>
                        }
                    }
                >
                    <span class="muted">
                        {move || account.get().map(|found| found.login).unwrap_or_default()}
                    </span>
                    {move || {
                        let found = account.get();
                        view! {
                            <Avatar
                                name=found.as_ref().map(|a| a.login.clone()).unwrap_or_default()
                                src=found.and_then(|a| a.avatar)
                                width=56
                            />
                        }
                    }}
                </Show>
            </div>
        </header>
    }
}

/// Подсказка клавиш в пилюле поиска: «⌘K» на маке, «Ctrl K» на остальных.
///
/// Слушатель принимает и Cmd, и Ctrl (`on_key`), а подпись была зашита
/// маковской — на Windows она обещала клавишу, которой там нет (ревью D4,
/// `platform-adaptive`). `userAgentData.platform` — где он есть, иначе
/// старый `navigator.platform`.
fn shortcut_hint() -> &'static str {
    if is_mac() { "⌘K" } else { "Ctrl K" }
}

/// Подпись сочетания с командной клавишей под платформу: `command_hint("R")`
/// — «⌘R» на маке и «Ctrl+R» на остальных; `Shift+` на маке — «⇧».
pub(crate) fn command_hint(rest: &str) -> String {
    if is_mac() {
        format!("⌘{}", rest.replace("Shift+", "⇧"))
    } else {
        format!("Ctrl+{rest}")
    }
}

fn is_mac() -> bool {
    let platform = web_sys::window()
        .map(|window| {
            let navigator = js_sys::Reflect::get(&window, &"navigator".into()).unwrap_or_default();
            let modern = js_sys::Reflect::get(&navigator, &"userAgentData".into())
                .ok()
                .filter(|data| data.is_object())
                .and_then(|data| js_sys::Reflect::get(&data, &"platform".into()).ok())
                .and_then(|value| value.as_string())
                .filter(|value| !value.is_empty());
            modern
                .or_else(|| {
                    js_sys::Reflect::get(&navigator, &"platform".into())
                        .ok()
                        .and_then(|value| value.as_string())
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
        .to_lowercase();
    platform.contains("mac") || platform.contains("iphone") || platform.contains("ipad")
}

/// «Войти» из шапки — той же дорогой, что все остальные «Войти»
/// (`settings::open_sign_in`): стек настроек к корню, раздел «Аккаунт» и
/// каретка в поле логина, а где форма свёрнута под входом по QR — на
/// кнопке, которая её открывает. Своего поиска поля по `id` здесь больше
/// нет: свёрнутой формы в разметке нет, и фокус не вставал никуда.
fn sign_in(nav: Nav) {
    crate::settings::open_sign_in(nav);
}

/// Ставит тему на `<html>`.
///
/// «Как в системе» разрешается здесь, а не в CSS: атрибут нужен и на
/// Android — по нему хозяин вебвью красит значки строки состояния
/// (`MainActivity.kt`), а слово «auto» ему ничего не говорит. Тёмная —
/// значение по умолчанию самого `:root`, поэтому `data-theme="dark"`
/// ничего не переопределяет и стоит только ради хозяина.
fn apply_theme(theme: &str, system_dark: bool) {
    let Some(root) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
    else {
        return;
    };
    let resolved = match theme {
        "dark" | "light" | "amoled" => theme,
        _ if system_dark => "dark",
        _ => "light",
    };
    let _ = root.set_attribute("data-theme", resolved);
    mark_os(&root);
}

/// Метка системы на `<html>` — только для гарнитуры: на Android тело
/// набрано Roboto, и вес выделения там свой (`--weight-strong`).
fn mark_os(root: &web_sys::Element) {
    if root.has_attribute("data-os") {
        return;
    }
    // Через `Reflect`: привязка `Navigator` в web-sys не подключена, а
    // ради одной строки тянуть её незачем.
    let android = web_sys::window()
        .and_then(|window| js_sys::Reflect::get(&window, &"navigator".into()).ok())
        .and_then(|navigator| js_sys::Reflect::get(&navigator, &"userAgent".into()).ok())
        .and_then(|agent| agent.as_string())
        .is_some_and(|agent| agent.contains("Android"));
    if android {
        let _ = root.set_attribute("data-os", "android");
    }
}

/// Следит за системным оформлением: `prefers-color-scheme` меняется и у
/// открытого окна.
fn watch_system_theme(system_dark: RwSignal<bool>) {
    let Some(query) = web_sys::window()
        .and_then(|window| window.match_media("(prefers-color-scheme: dark)").ok())
        .flatten()
    else {
        return;
    };
    system_dark.set(query.matches());
    let watched = query.clone();
    let listener = Closure::<dyn FnMut()>::new(move || system_dark.set(watched.matches()));
    query.set_onchange(Some(listener.as_ref().unchecked_ref()));
    // Живёт столько же, сколько окно: снимать слушателя некому и незачем.
    listener.forget();
}

/// Клавиши.
///
/// Cmd+[ — так ходят назад в Safari и Finder на macOS, Alt+← — в Windows.
/// Escape намеренно не занят: он выходит из полного экрана плеера, а экран
/// релиза — не модальное окно.
pub fn handle_key(nav: Nav, commands: Commands, event: &web_sys::KeyboardEvent) {
    let target_is_field = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        .and_then(|element| element.closest("input, textarea, [contenteditable]").ok())
        .flatten()
        .is_some();

    let key = event.key();
    let command = event.meta_key() || event.ctrl_key();

    if command && key == "k" {
        event.prevent_default();
        nav.select(Tab::Search);
        nav.motion.set(Motion::Instant);
        return;
    }
    if key == "/" && !target_is_field {
        event.prevent_default();
        nav.select(Tab::Search);
        nav.motion.set(Motion::Instant);
        return;
    }
    if command && key.eq_ignore_ascii_case("r") {
        event.prevent_default();
        // Cmd+Shift+R — случайный релиз, Cmd+R — обновить выдачу.
        Commands::fire(if event.shift_key() {
            commands.random
        } else {
            commands.refresh
        });
        return;
    }
    // Cmd/Ctrl+, — настройки. На macOS это ещё и пункт меню, а на Windows
    // меню нет вовсе (`src-tauri/src/lib.rs`), и клавиша живёт только здесь.
    if command && key == "," {
        event.prevent_default();
        nav.select(Tab::Settings);
        nav.motion.set(Motion::Instant);
        return;
    }
    if (event.meta_key() && key == "[") || (event.alt_key() && key == "ArrowLeft") {
        if nav.go_back() {
            nav.motion.set(Motion::Instant);
            event.prevent_default();
        }
        return;
    }
    // Cmd+1…9 — прямой переход в раздел, как в браузерных вкладках.
    if command
        && key.len() == 1
        && let Some(index) = key.chars().next().and_then(|c| c.to_digit(10))
        && index >= 1
        && let Some(tab) = TABS.get(index as usize - 1)
    {
        event.prevent_default();
        nav.select(*tab);
        nav.motion.set(Motion::Instant);
    }
}

/// Крючки для самопроверки: обойти экраны иначе нечем.
///
/// Ставятся всегда — проверочная сборка отличается только тем, что страница
/// подключает `probe.js`. Стоимость — несколько функций в `window`.
fn expose_smoke_hooks(nav: Nav, auth: Auth, toasts: Toasts) {
    let Some(window) = web_sys::window() else {
        return;
    };

    // Настоящего входа в прогоне не бывает: он идёт анонимно и ничего не
    // пишет в `secrets.json`. Проверять надо не вход, а шину — что личные
    // экраны от неё перечитываются.
    let auth_changed = Closure::<dyn FnMut()>::new(move || auth.changed());
    let _ = js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__anixAuthChanged"),
        auth_changed.as_ref(),
    );
    auth_changed.forget();

    let set_view = Closure::<dyn FnMut(String)>::new(move |id: String| {
        if let Some(tab) = Tab::from_id(&id) {
            nav.select(tab);
        }
    });
    let _ = js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__anixSetView"),
        set_view.as_ref(),
    );
    set_view.forget();

    // Жест обновления: настоящих касаний на маке не бывает (WebKit там
    // собран без touch-событий), а проверять цепочку «жест → обновление →
    // индикатор» надо там же, где идёт прогон.
    let pull = Closure::<dyn FnMut(f64) -> JsValue>::new(|distance: f64| {
        JsValue::from_str(&crate::screen::simulate_pull(distance))
    });
    let _ = js_sys::Reflect::set(&window, &JsValue::from_str("__anixPull"), pull.as_ref());
    pull.forget();

    // Порог устаревания экрана: десять минут в прогоне не ждут. Ноль —
    // вернуть обычный.
    let stale = Closure::<dyn FnMut(f64)>::new(crate::screen::set_stale_after);
    let _ = js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__anixStaleAfter"),
        stale.as_ref(),
    );
    stale.forget();

    let open_release = Closure::<dyn FnMut(JsValue)>::new(move |value: JsValue| {
        match serde_wasm_bindgen::from_value::<Release>(value) {
            Ok(release) => nav.open_release(release),
            Err(error) => bridge::log("error", &format!("крючок открытия релиза: {error}")),
        }
    });
    let _ = js_sys::Reflect::set(
        &window,
        &JsValue::from_str("__anixOpenRelease"),
        open_release.as_ref(),
    );
    open_release.forget();

    // Тост по тексту: повтор того же тоста не кладётся стопкой, и проверить
    // это можно только очередью настоящего приложения.
    let toast = Closure::<dyn FnMut(String)>::new(move |text: String| toasts.show(text, None));
    let _ = js_sys::Reflect::set(&window, &JsValue::from_str("__anixToast"), toast.as_ref());
    toast.forget();
}

/// Открывает то, куда ведёт ссылка `anixart://`.
///
/// Ссылка несёт только идентификатор, а экрану нужен объект целиком — поэтому
/// сначала запрос, потом переход. Профилю запрос не нужен: экран знает про
/// него всё по номеру. Каналы и статьи не открываем — экранов под них нет,
/// и сказать об этом честнее, чем молча ничего не сделать.
pub fn open_link(nav: Nav, toasts: Toasts, link: bridge::DeepLink) {
    leptos::task::spawn_local(async move {
        match link {
            bridge::DeepLink::Release(id) => match bridge::release(id).await {
                Ok(Some(release)) => nav.open_release(release),
                Ok(None) => toasts.show(format!("Релиза {id} нет"), None),
                Err(error) => toasts.failure("Не открылось", &error),
            },
            bridge::DeepLink::Collection(id) => match bridge::collection(id).await {
                Ok(view) => match view.collection {
                    Some(collection) => nav.open_collection(collection),
                    None => toasts.show("Коллекция закрыта или удалена", None),
                },
                Err(error) => toasts.failure("Не открылось", &error),
            },
            bridge::DeepLink::Profile(id) => nav.open_profile(id),
            bridge::DeepLink::Channel(_) | bridge::DeepLink::Article(_) => {
                toasts.show("Лента и каналы в приложении не поддерживаются", None);
            }
        }
    });
}

/// Ссылки `anixart://`: отложенная со старта и приходящие в работающее окно.
///
/// Ядро шлёт событие, но при холодном старте оно уходит раньше подписки —
/// поэтому первым делом спрашиваем отложенную. Получив ссылку событием,
/// слот тоже очищаем: иначе она открылась бы ещё раз при следующем запуске.
/// Крючок `__anixOpenLink` — для самопроверки: событие ядра снаружи не
/// сымитировать, а путь от ссылки до экрана проверить надо.
fn install_deep_links(nav: Nav, toasts: Toasts) {
    leptos::task::spawn_local(async move {
        if let Ok(Some(link)) = bridge::take_deep_link().await {
            open_link(nav, toasts, link);
        }
    });
    let from_value =
        move |payload: JsValue| match serde_wasm_bindgen::from_value::<bridge::DeepLink>(payload) {
            Ok(link) => open_link(nav, toasts, link),
            Err(error) => bridge::log("error", &format!("ссылка не разобрана: {error}")),
        };
    bridge::on_event_value("anix://deep-link", move |payload| {
        from_value(payload);
        leptos::task::spawn_local(async {
            let _ = bridge::take_deep_link().await;
        });
    });
    if let Some(window) = web_sys::window() {
        let hook = Closure::<dyn FnMut(JsValue)>::new(from_value);
        let _ = js_sys::Reflect::set(&window, &JsValue::from_str("__anixOpenLink"), hook.as_ref());
        hook.forget();
    }
}
