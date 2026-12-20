//! Коллекции: три вкладки со списком и страница одной коллекции.
//!
//! Приватная и удалённая коллекции — отдельные состояния экрана, а не текст
//! ошибки: API отвечает на них кодами 3 и 4, и разница видна пользователю.
//!
//! Кнопки «убрать релиз из коллекции» здесь нет намеренно: API умеет только
//! переслать весь список целиком, и мгновенное действие было бы скрытым
//! чтением-правкой-записью чужого списка.

use crate::components::FadeImage;
use crate::components::arrive;
use crate::components::more_than;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, Collection, Release};
use crate::components::hero;
use crate::components::{
    Avatar, ButtonKind, CollapsibleText, EmptyState, ErrorState, LISTS, MenuButton, MenuItem,
    ReleaseCard, ReleaseGrid, SkeletonCollections, SkeletonGrid, Toasts, collection_search_request,
    counted, grouped, plural,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{self, Discussion, Nav};
use crate::release::{ActionMenu, copy_to_clipboard};
use crate::screen::ScrollMetrics;
use crate::shell::{Auth, Commands};

use crate::PREFETCH_SCREENS;
use crate::SEARCH_DELAY_MS;

/// Вкладки раздела.
///
/// Своих коллекций здесь больше нет: они переехали вкладкой «Коллекции» в
/// «Списки», где и остальное личное. Двух «моих» в приложении быть не
/// должно — искать их пришлось бы в двух местах.
/// Вкладка одна: избранные коллекции живут во вкладке «Коллекции» раздела
/// «Списки» вместе со своими (F10, `docs/ux/`, решение владельца 2026-11-20):
/// всё личное — там, здесь только общие.
const TABS: [(&str, &str); 1] = [("all", "Все")];

/// Порядок выдачи — шесть пунктов меню `collections_sort` оригинала.
///
/// Прежний набор («по обновлению», «по обсуждаемости», «по алфавиту») был
/// выдуман: таких сортировок у API нет, а коды совпадали по номерам — то
/// есть запросы уходили валидные, но значили не то, что написано в подписи
/// (`docs/API.md`, замер 2026-09-12). Популярность здесь — это **отбор**
/// с горизонтом времени, а не порядок: `sort=4` отдаёт 235 коллекций
/// против 149 790 у `sort=1`.
const SORTS: [(&str, &str); 6] = [
    ("leaders", "Лидеры рейтинга"),
    ("popular_year", "Популярные за год"),
    ("popular_season", "Популярные за сезон"),
    ("popular_week", "Популярные за неделю"),
    ("recent", "Недавно добавленные"),
    ("random", "Случайные"),
];

#[derive(Clone, Copy)]
struct TabState {
    id: &'static str,
    items: RwSignal<Vec<Collection>>,
    page: RwSignal<i64>,
    has_more: RwSignal<bool>,
    total: RwSignal<i64>,
    loading: RwSignal<bool>,
    failure: RwSignal<String>,
    needs_sign_in: RwSignal<bool>,
    requested: RwSignal<bool>,
    generation: RwSignal<u32>,
}

impl TabState {
    fn new(id: &'static str) -> Self {
        Self {
            id,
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

    fn load(&self, sort: String) {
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
            let answer = bridge::collections(next, &sort).await;
            // После `await` — только `try_`: раздел живёт ещё и вложенным
            // экраном поверх «Обзора» (`Screen::Collections`), а тот при
            // «назад» уничтожается вместе со своими сигналами. Обычная
            // запись валит фронт — `RuntimeError: unreachable` в вебвью.
            let Some(current) = state.generation.try_get_untracked() else {
                return;
            };
            if generation != current {
                return;
            }
            match answer {
                Ok(result) => {
                    let _ = state.items.try_update(|list| list.extend(result.content));
                    let _ = state.has_more.try_set(result.has_more);
                    // У коллекций пагинация честная, в отличие от `/filter`:
                    // счётчик выдачи показывать можно.
                    let _ = state.total.try_set(result.total_count);
                    let _ = state.page.try_set(next + 1);
                }
                Err(error) if error.kind == "not_signed_in" => {
                    let _ = state.needs_sign_in.try_set(true);
                }
                Err(error) => {
                    let _ = state.failure.try_set(error.human());
                }
            }
            let _ = state.loading.try_set(false);
        });
    }

    fn reload(&self, sort: String) {
        self.forget();
        self.load(sort);
    }

    /// Забывает выдачу вкладки, ничего не прося взамен: смене входа
    /// перезапрашивать сразу имеет смысл только показанную вкладку,
    /// остальные попросят себя сами при открытии.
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
    format!("collections:{tab}")
}

#[component]
pub fn Collections() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let tabs = StoredValue::new(TABS.map(|(id, _)| TabState::new(id)).to_vec());
    let active = RwSignal::new(TABS[0].0.to_string());
    // По умолчанию — то же, что показывает оригинал.
    let sort = RwSignal::new("leaders".to_string());

    let current = move || {
        let id = active.get();
        tabs.with_value(|list| list.iter().find(|state| state.id == id).copied())
    };

    // Поиск коллекций. Запрос приходит из пилюли шапки: в оригинале
    // (`fragment_tabs`) шапка ищет там, где стоишь, а раздел про шапку
    // ничего не знает — отсюда шина. Выдача своя, а не отобранная вкладка:
    // `search/collections/{page}` — отдельный эндпоинт со своими страницами.
    let query = RwSignal::new(String::new());
    let found = RwSignal::new(Vec::<Collection>::new());
    let found_page = RwSignal::new(0_i64);
    let found_more = RwSignal::new(false);
    let searching = RwSignal::new(false);
    let search_failure = RwSignal::new(String::new());
    let search_generation = RwSignal::new(0_u32);
    let searched = Signal::derive(move || !query.get().trim().is_empty());

    let search_load = move |next: i64| {
        // Через `try_`: поиск заводит таймер, а вложенный экран коллекций
        // при «назад» уничтожается — таймер выстрелит уже без него.
        let Some(text) = query.try_get_untracked() else {
            return;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if searching.get_untracked() || (next > 0 && !found_more.get_untracked()) {
            return;
        }
        searching.set(true);
        search_failure.set(String::new());
        let ticket = search_generation.get_untracked();
        leptos::task::spawn_local(async move {
            let answer = bridge::search_collections(&text, next).await;
            // Пока ответ шёл, запрос мог смениться: смешивать выдачи нельзя.
            // А экран — уйти совсем: тогда и сверять не с чем.
            let Some(current) = search_generation.try_get_untracked() else {
                return;
            };
            if ticket != current {
                return;
            }
            match answer {
                Ok(result) => {
                    if next == 0 {
                        let _ = found.try_set(result.content);
                    } else {
                        let _ = found.try_update(|list| list.extend(result.content));
                    }
                    let _ = found_more.try_set(result.has_more);
                    let _ = found_page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = search_failure.try_set(error.human());
                }
            }
            let _ = searching.try_set(false);
        });
    };

    let search_pending = RwSignal::new(false);
    let search_restart = move || {
        // Зовётся в том числе из таймера, который переживает свой экран.
        if search_generation.try_update(|value| *value += 1).is_none() {
            return;
        }
        let _ = search_pending.try_set(false);
        let _ = found.try_set(Vec::new());
        let _ = found_page.try_set(0);
        let _ = found_more.try_set(false);
        let _ = searching.try_set(false);
        let _ = search_failure.try_set(String::new());
        search_load(0);
    };

    // Запрос идёт с задержкой: печатают быстрее, чем отвечает сеть, и без
    // неё «наруто» уходило бы шестью запросами. Таймер держим вместе с его
    // замыканием и снимаем прежний **до** того, как уронить это замыкание:
    // иначе отменённое освободится, а сработать успеет (CLAUDE.md).
    let search_timer =
        StoredValue::new_local(None::<(i32, wasm_bindgen::closure::Closure<dyn FnMut()>)>);
    let schedule_search = move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        search_timer.update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
        // Пока запрос отложен, ни «Ничего не нашлось», ни «Показано 0».
        search_pending.set(true);
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(search_restart);
        if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            SEARCH_DELAY_MS,
        ) {
            search_timer.set_value(Some((handle, closure)));
        }
    };

    // Отложенный запрос снимаем вместе с экраном: вложенный экран коллекций
    // при «назад» уничтожается, а `Closure` в `StoredValue` уходит вместе с
    // ним — таймер выстрелил бы по освобождённой памяти (CLAUDE.md).
    on_cleanup(move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        let _ = search_timer.try_update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
    });

    {
        let request = collection_search_request();
        // Раздел живёт сразу двумя экранами: корнем своей вкладки и вложенным
        // поверх «Обзора» (`Screen::Collections`). Экраны не размонтируются
        // (ADR-011), и оба подписаны на одну шину — без этого признака
        // набранное в пилюле уходило бы двумя запросами, а показывал бы
        // выдачу только один.
        let shown = crate::screen::is_active();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = request.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            if !shown.get_untracked() {
                return ticket;
            }
            let cleared = text.trim().is_empty();
            query.set(text);
            // Снятый отбор возвращает вкладку сразу: ждать полсекунды,
            // чтобы показать то, что и так загружено, незачем.
            if cleared {
                search_restart();
            } else {
                schedule_search();
            }
            ticket
        });
    }

    Effect::new(move |_| {
        if let Some(state) = current()
            && !state.requested.get()
        {
            state.load(sort.get_untracked());
        }
    });
    expect_context::<Commands>().on_refresh(move || {
        if let Some(state) = current() {
            state.reload(sort.get_untracked());
        }
    });

    // Вход или выход: «Избранные» — чужие, а «Все» после входа умеют
    // показать, что уже отмечено. Сбрасываем обе, перезапрашиваем показанную.
    expect_context::<Auth>().on_change(move || {
        tabs.with_value(|list| {
            for state in list {
                state.forget();
            }
        });
        if let Some(state) = current() {
            state.reload(sort.get_untracked());
        }
    });

    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && let Some(state) = current()
                // Упавшую страницу прокрутка не повторяет: каждое событие
                // снимало бы плашку ошибки и слало тот же запрос. Повтор —
                // кнопкой плашки.
                && state.failure.try_with_untracked(String::is_empty) == Some(true)
            {
                state.load(sort.get_untracked());
            }
        });
    }

    // Догрузка найденного — та же механика, что у вкладок, но своя выдача.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && searched.get_untracked()
                && search_failure.try_with_untracked(String::is_empty) == Some(true)
            {
                search_load(found_page.get_untracked());
            }
        });
    }

    // Позиция вкладки — микрозадачей после разметки (см. `catalog`).
    Effect::new(move |_| {
        let id = active.get();
        queue_microtask(move || {
            if let Some(screen) = nav::active_screen() {
                nav::restore(&scroll_key(&id), &screen);
            }
        });
    });

    view! {
        <div class="stack collections">

            // Шапка вкладки устроена как в «Списках»: слева сколько
            // записей, справа порядок. Раньше они были зеркальны — счётчик
            // и сортировка менялись сторонами при переходе между разделами,
            // и глазу приходилось искать их заново.
            //
            // При поиске её нет: «149 817 всего» относится ко вкладке, а не
            // к найденному, и рядом с двумя десятками совпадений это просто
            // неправда. Сколько нашлось, говорит своя строка ниже.
            <Show when=move || !searched.get()>
            <div class="collections-head">
                <div class="collections-head-actions">
                    // Порядок задаёт только «Все»: у избранных его нет.
                    <Show when=move || { active.get() == "all" }>
                        <MenuButton
                            kind=ButtonKind::Chip
                            label=Signal::derive(move || {
                                SORTS
                                    .iter()
                                    .find(|(id, _)| *id == sort.get())
                                    .map(|(_, label)| (*label).to_string())
                                    .unwrap_or_else(|| "Порядок".into())
                            })
                            items=Signal::derive(|| {
                                SORTS.iter().map(|(id, label)| MenuItem::new(id, label)).collect()
                            })
                            on_pick=Callback::new(move |id: String| {
                                sort.set(id.clone());
                                if let Some(state) = current() {
                                    state.reload(id);
                                }
                            })
                            selected=Signal::derive(move || Some(sort.get()))
                            anchor="collections-sort"
                        />
                    </Show>
                </div>
                <span class="collections-count">
                    {move || {
                        current()
                            .filter(|state| state.total.get() > 0)
                            .map(|state| format!("{} всего", grouped(state.total.get())))
                            .unwrap_or_default()
                    }}
                </span>
            </div>
            </Show>

            // Найденное подменяет выдачу вкладки: искали здесь — смотрим
            // здесь же, а не на третьем экране.
            <Show when=move || searched.get()>
                <div class="collections-found" class:collections-found--pending=move || search_pending.get()>
                    <span class="muted">
                        {move || {
                            let shown = found.with(|value| value.len()) as i64;
                            if found_more.get() {
                                more_than(shown, "коллекция", "коллекции", "коллекций")
                            } else {
                                counted(shown, "коллекция", "коллекции", "коллекций")
                            }
                        }}
                    </span>
                </div>

                <Show when=move || !search_failure.with(|value| value.is_empty())>
                    <ErrorState
                        title="Поиск не удался"
                        message=search_failure
                        on_retry=Callback::new(move |()| search_restart())
                    />
                </Show>

                <Show when=move || found.with(|value| value.is_empty()) && (searching.get() || search_pending.get())>
                    <SkeletonCollections />
                </Show>

                <Show when=move || {
                    found.with(|value| value.is_empty()) && !searching.get() && !search_pending.get()
                        && search_failure.with(|value| value.is_empty())
                }>
                    <EmptyState
                        title="Ничего не нашлось"
                        hint="Ни одной коллекции с таким названием. Попробуйте короче."
                    />
                </Show>

                <div class="collection-grid" use:arrive=Signal::derive(move || found.with(|found| !found.is_empty()))>
                    <For
                        each=move || found.get()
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

                <Show when=move || searching.get() && !found.with(|value| value.is_empty())>
                    <p class="muted" role="status">"Загрузка…"</p>
                </Show>
            </Show>

            <Show when=move || !searched.get()>
            {move || {
                current()
                    .map(|state| {
                        view! {
                            <Show when=move || state.needs_sign_in.get()>
                                <EmptyState
                                    title="Нужен вход"
                                    hint="Войдите, чтобы сохранять коллекции в избранное."
                                    action="Войти"
                                    on_action=Callback::new(move |()| crate::settings::open_sign_in(nav))
                                />
                            </Show>

                            <Show when=move || !state.failure.with(|value| value.is_empty())>
                                <ErrorState
                                    message=state.failure
                                    on_retry=Callback::new(move |()| state.reload(sort.get_untracked()))
                                />
                            </Show>

                            <Show when=move || state.items.with(|value| value.is_empty()) && state.loading.get()>
                                <SkeletonCollections />
                            </Show>

                            <Show when=move || {
                                state.items.with(|value| value.is_empty()) && !state.loading.get()
                                    && !state.needs_sign_in.get() && state.failure.with(|value| value.is_empty())
                            }>
                                // Пустота — приглашение к действию, а не
                                // констатация: пустые бывают почти всегда
                                // «Избранные», и сказать надо, как туда
                                // попадают, и дать дорогу к тому, что есть.
                                <EmptyState
                                    title="Коллекций пока нет"
                                    hint="Сервер не вернул ни одной. Загляните позже."
                                />
                            </Show>

                            <div class="collection-grid" use:arrive=Signal::derive(move || state.items.with(|items| !items.is_empty()))>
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

                            <Show when=move || {
                                state.loading.get() && !state.items.with(|value| value.is_empty())
                            }>
                                <p class="muted" role="status">"Загрузка…"</p>
                            </Show>
                        }
                    })
            }}
            </Show>
        </div>
    }
}

/// Карточка коллекции — папка: язычок, обложка 16:9, название поверх.
///
/// Метафора из оригинала (`item_collection`, 368×207): над обложкой полоска
/// шириной чуть меньше карточки, на самой обложке — градиент, название и
/// чипы счётчиков в правом верхнем углу. Название живёт на обложке, а не
/// под ней: так сразу видно, к чему оно относится, и подпись автора внизу
/// перестаёт спорить с ним за место.
///
/// Чипы в углу обложки — те же три, что в оригинале: замок закрытой,
/// число комментариев, число избранных.
#[component]
pub fn CollectionCard(collection: Collection, on_open: Callback<Collection>) -> impl IntoView {
    let proxy = expect_context::<bridge::ProxyBase>().0;
    let open = collection.clone();
    let title = collection.title.clone();
    let letter = title.chars().next().unwrap_or('?').to_string();
    let image = collection.image.clone();
    let creator = collection
        .creator
        .as_ref()
        .map(|creator| creator.login.clone())
        .unwrap_or_default();
    let favorites = collection.favorites_count;
    let comments = collection.comment_count;
    let private = collection.is_private;
    // Число релизов в выдаче списка сервер не кладёт — только на странице
    // самой коллекции. Значит и подписи здесь чаще всего не будет: пустое
    // место честнее выдуманного нуля.
    let releases = collection
        .release_count
        .filter(|count| *count > 0)
        .map(|count| counted(count, "релиз", "релиза", "релизов"));

    view! {
        <button
            class="collection-card"
            type="button"
            data-anchor=format!("collection-{}", collection.id)
            on:click=move |_| on_open.run(open.clone())
        >
            <span class="collection-folder">
                <span class="cover">
                    {move || match (proxy.get(), image.clone()) {
                        (Some(base), Some(url)) => {
                            let src = bridge::image(&Some(base), &url, 480);
                            view! { <FadeImage src=src /> }
                                .into_any()
                        }
                        _ => {
                            view! { <span class="poster-letter">{letter.clone()}</span> }.into_any()
                        }
                    }}
                    <Show when=move || { private || comments > 0 || favorites > 0 }>
                        <span class="collection-chips">
                            {private
                                .then(|| {
                                    view! {
                                        <span class="collection-chip" title="Закрытая коллекция">
                                            <Icon name="lock-simple" size=IconSize::Xs />
                                            <span class="sr-only">"Закрытая коллекция"</span>
                                        </span>
                                    }
                                })}
                            {(comments > 0)
                                .then(|| {
                                    view! {
                                        <span class="collection-chip">
                                            <Icon name="chat-circle" size=IconSize::Xs />
                                            {grouped(comments)}
                                        </span>
                                    }
                                })}
                            {(favorites > 0)
                                .then(|| {
                                    view! {
                                        <span class="collection-chip collection-chip--star">
                                            <Icon name="star" filled=true size=IconSize::Xs />
                                            {grouped(favorites)}
                                        </span>
                                    }
                                })}
                        </span>
                    </Show>
                    <span class="collection-name">{title}</span>
                </span>
            </span>
            <span class="card-meta">
                <span class="card-facts">
                    {(!creator.is_empty()).then(|| view! { <span>{creator}</span> })}
                    {releases
                        .clone()
                        .map(|text| {
                            view! {
                                <>
                                    <span class="card-dot" aria-hidden="true">"·"</span>
                                    <span>{text}</span>
                                </>
                            }
                        })}
                </span>
            </span>
        </button>
    }
}

/// Месяцы в родительном падеже: «12 мая», а не «12 май».
const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

/// Секунда в сутках — ими считаются «сегодня» и «вчера».
const DAY: i64 = 86_400;

/// «Сейчас» в местном времени, секундами эпохи.
///
/// Сдвиг зоны знает только вебвью, и чистой функции его взять неоткуда:
/// поэтому он прибавляется здесь, а `created_line` получает уже сдвинутое.
fn local_now() -> i64 {
    let date = js_sys::Date::new_0();
    (date.get_time() / 1000.0) as i64 - (date.get_timezone_offset() as i64) * 60
}

/// День человеческим языком: «сегодня», «вчера», «12 мая», «12 мая 2024».
///
/// Год называется только тогда, когда он не нынешний: в «обновлена 3 мая
/// 2026» лишнее слово, а в «создана 12 мая 2024» — главное.
/// Ноль и отрицательное — «не заполнено»: так API говорит об отсутствии даты.
fn day_label(at: i64, now: i64) -> Option<String> {
    if at <= 0 {
        return None;
    }
    let day = at.div_euclid(DAY);
    let today = now.div_euclid(DAY);
    match today - day {
        0 => Some("сегодня".to_string()),
        1 => Some("вчера".to_string()),
        _ => {
            let (year, month, date) = civil(day);
            let name = MONTHS[month as usize - 1];
            let (this_year, _, _) = civil(today);
            Some(if year == this_year {
                format!("{date} {name}")
            } else {
                format!("{date} {name} {year}")
            })
        }
    }
}

/// День для ячейки показателей: там на телефоне треть ширины строки, и
/// «24 августа 2025» обрезалось с обеих сторон. В прошлом году число уже не
/// нужно — хватает месяца и года («авг. 2025»); в нынешнем — как в
/// `day_label`.
fn cell_day_label(at: i64, now: i64) -> Option<String> {
    let label = day_label(at, now)?;
    let (year, month, _) = civil(at.div_euclid(DAY));
    let (this_year, _, _) = civil(now.div_euclid(DAY));
    if year == this_year || at.div_euclid(DAY) >= now.div_euclid(DAY) - 1 {
        return Some(label);
    }
    Some(format!("{} {year}", SHORT_MONTHS[month as usize - 1]))
}

/// Сокращения месяцев по академической норме: «май», «июнь», «июль» —
/// целиком, остальные — до первых согласных с точкой.
const SHORT_MONTHS: [&str; 12] = [
    "янв.",
    "февр.",
    "март",
    "апр.",
    "май",
    "июнь",
    "июль",
    "авг.",
    "сент.",
    "окт.",
    "нояб.",
    "дек.",
];

/// Год, месяц и число по номеру дня от эпохи.
///
/// Алгоритм Говарда Хиннанта (`civil_from_days`): без таблиц и без ветвлений
/// на високосность. Календарной библиотеки во фронте нет намеренно — ради
/// одной подписи тянуть `chrono` в wasm незачем.
fn civil(days: i64) -> (i64, u32, u32) {
    // Эпоха сдвигается на 1 марта 0000: тогда високосный день оказывается
    // последним в году и перестаёт мешать.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let date = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, date)
}

/// «создана 12 мая 2024» — под названием на телефоне и в «О коллекции».
///
/// Обновление переехало в строку показателей (`stats_cells`), поэтому
/// здесь осталась одна дата. Пусто — дата не заполнена, и строки нет.
fn created_line(created: i64, now: i64) -> String {
    day_label(created, now)
        .map(|day| format!("создана {day}"))
        .unwrap_or_default()
}

/// Ячейка строки показателей — как у релиза: значение и подпись под ним.
#[derive(Debug, Clone, PartialEq)]
struct StatCell {
    value: String,
    label: &'static str,
    /// Звезда после значения: «11 617 ★».
    star: bool,
}

/// Что известно о размере коллекции к моменту показа.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Size {
    /// Сколько релизов назвал сервер; ноль — не назвал.
    total: i64,
    /// Сколько уже загружено.
    shown: i64,
    /// Есть ли ещё страницы.
    has_more: bool,
}

/// Строка показателей коллекции: релизы, избранное, обновление
/// (`docs/ux/V11.md`, № 11).
///
/// Число релизов — названное сервером; пока он молчит, говорим про
/// загруженное и ставим «+», если страницы ещё идут: выдуманного итога в
/// шапке быть не должно. Ничего не загружено — ячейки нет вовсе.
fn stats_cells(size: Size, favorites: i64, updated: i64, now: i64) -> Vec<StatCell> {
    let mut cells = Vec::with_capacity(3);
    if size.total > 0 {
        cells.push(StatCell {
            value: grouped(size.total),
            label: plural(size.total, "релиз", "релиза", "релизов"),
            star: false,
        });
    } else if size.shown > 0 {
        cells.push(StatCell {
            value: if size.has_more {
                format!("{}+", grouped(size.shown))
            } else {
                grouped(size.shown)
            },
            // После «25+» слово стоит как после «более»: во множественном.
            label: if size.has_more {
                "релизов"
            } else {
                plural(size.shown, "релиз", "релиза", "релизов")
            },
            star: false,
        });
    }
    cells.push(StatCell {
        value: grouped(favorites.max(0)),
        label: "в избранном",
        star: true,
    });
    if let Some(day) = cell_day_label(updated, now) {
        cells.push(StatCell {
            value: capitalized(&day),
            label: "обновлена",
            star: false,
        });
    }
    cells
}

/// «вчера» → «Вчера»: значение ячейки стоит своей строкой.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Подпись под «Случайный релиз»: «Просмотрено 34 из 100»
/// (`collection_watched_caption` оригинала 11).
///
/// Без общего числа сказать нечего. Просмотренного не бывает больше, чем
/// релизов: счётчики сервера обновляются порознь, и «101 из 100» — их
/// рассинхрон, а не достижение.
fn watched_caption(watched: i64, total: i64) -> Option<String> {
    (total > 0).then(|| {
        format!(
            "Просмотрено {} из {}",
            grouped(watched.clamp(0, total)),
            grouped(total)
        )
    })
}

/// Подпись плитки отзывов: «Отзывы · 159», а от тысячи — одно число.
///
/// Плитка — треть ряда: на 360 это 104 px, и «Отзывы · 19 940» в неё не
/// влезает. Ноль — слово без числа.
fn reviews_label(count: i64) -> String {
    match count {
        i64::MIN..=0 => "Отзывы".to_string(),
        1..=999 => format!("Отзывы · {count}"),
        _ => grouped(count),
    }
}

/// Ссылка на коллекцию, которую не стыдно отправить: веб-адрес оригинала
/// (`CollectionMoreBottomFragment`: база и `collection/<id>`), как у релиза
/// (`release::release_link`).
fn collection_link(id: i64) -> String {
    format!("https://anixart-app.com/collection/{id}")
}

/// Одна панель у страницы: уже 1280 «О коллекции» стоит под шапкой, а не
/// своей панелью справа. Тот же порог, что у релиза.
const SINGLE_PANE_QUERY: &str = "(max-width: 1279px)";

/// Страница одной коллекции.
///
/// Собрана из частей страницы релиза и носит их классы (`docs/ux/V11.md`,
/// № 11): обложка с размытым продолжением, название, строка показателей,
/// главная кнопка и плитки. Своё — только то, чем коллекция отличается:
/// лежачая обложка и панель «О коллекции».
#[component]
pub fn CollectionScreen(collection: Collection) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let toasts = expect_context::<Toasts>();
    let proxy = expect_context::<bridge::ProxyBase>().0;
    let account = expect_context::<crate::shell::Account>().0;
    let id = collection.id;

    let state = RwSignal::new(String::from("found"));
    let releases = RwSignal::new(Vec::<Release>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let favorite = RwSignal::new(collection.is_favorite);
    // Поля, которые уточняет ответ страницы, живут сигналами: `StoredValue`
    // не реактивен, и подмена карточки сама по себе ничего не перерисует.
    let private = RwSignal::new(collection.is_private);
    let comments = RwSignal::new(collection.comment_count);
    // Сколько релизов в коллекции. Ноль — сервер не сказал: в выдаче списка
    // этого поля нет, а на странице его называет первая страница релизов
    // (`total_count` — у коллекций он честный, `docs/API.md`).
    let total = RwSignal::new(collection.release_count.unwrap_or(0));
    let created = RwSignal::new(collection.creation_date);
    let updated = RwSignal::new(collection.last_update_date);
    // Счётчик избранного меняется вместе с плиткой — оптимистично, как и
    // сама плитка: отклик обязан быть мгновенным, откат — по ошибке.
    let favorites = RwSignal::new(collection.favorites_count);
    // Релизы коллекции в списках вошедшего — готовое от ядра.
    let mine = RwSignal::new(collection.mine.clone());
    // Автор — тоже сигналом: в выдаче поиска у него нет аватара (а иногда
    // и его самого), ответ страницы приносит.
    let creator = RwSignal::new(collection.creator.clone());
    let rolling = RwSignal::new(false);
    let narrow = crate::catalog::media_signal(SINGLE_PANE_QUERY);

    let card = StoredValue::new(collection);

    let load = move || {
        // Читать тоже надо осторожно: `load` зовётся из задачи, которая
        // могла пережить экран. `try_get_untracked` отдаёт `None`, когда
        // сигнала больше нет, — тогда и грузить некуда.
        let (Some(busy), Some(more)) = (loading.try_get_untracked(), has_more.try_get_untracked())
        else {
            return;
        };
        if busy || !more {
            return;
        }
        let _ = loading.try_set(true);
        let Some(next) = page.try_get_untracked() else {
            return;
        };
        leptos::task::spawn_local(async move {
            // `try_*`, а не `set`: пока шёл запрос, с экрана могли уйти
            // «назад», и тогда сигналы уже уничтожены вместе с ним —
            // обычная запись в такой падает.
            match bridge::collection_releases(id, next).await {
                Ok(result) => {
                    if result.total_count > 0 {
                        let _ = total.try_set(result.total_count);
                    }
                    let _ = releases.try_update(|list| list.extend(result.content));
                    let _ = has_more.try_set(result.has_more);
                    let _ = page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
        });
    };

    // Состояние коллекции перечитываем у ядра: карточка из списка не
    // знает, не стала ли коллекция приватной или удалённой. `first` —
    // открытие экрана: только оно запускает первую страницу релизов.
    let refresh = move |first: bool| {
        leptos::task::spawn_local(async move {
            match bridge::collection(id).await {
                Ok(view) => {
                    // `try_set` отдаёт значение обратно, если писать
                    // некуда: экрана нет, и продолжать незачем.
                    if state.try_set(view.state.clone()).is_some() {
                        return;
                    }
                    if let Some(fresh) = view.collection {
                        let _ = favorite.try_set(fresh.is_favorite);
                        let _ = favorites.try_set(fresh.favorites_count);
                        let _ = private.try_set(fresh.is_private);
                        let _ = comments.try_set(fresh.comment_count);
                        // Страница коллекции числа релизов не называет
                        // (кассета, `collection/56`) — тогда прежнее не
                        // затираем: его могла назвать выдача списка.
                        if let Some(count) = fresh.release_count.filter(|count| *count > 0) {
                            let _ = total.try_set(count);
                        }
                        let _ = created.try_set(fresh.creation_date);
                        let _ = updated.try_set(fresh.last_update_date);
                        let _ = mine.try_set(fresh.mine.clone());
                        let _ = creator.try_set(fresh.creator.clone());
                        let _ = card.try_set_value(fresh);
                    }
                    if first && view.state == "found" {
                        load();
                    }
                }
                Err(error) => {
                    // Перечитывание после смены входа выдачу не роняет:
                    // релизы на месте, не приехало только личное.
                    if first {
                        let _ = failure.try_set(error.human());
                    }
                }
            }
        });
    };
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            refresh(true);
        }
    });
    // Вход или выход: сводка «В ваших списках», «Просмотрено» и избранное —
    // прежнего аккаунта. Экран не размонтируется (ADR-011), поэтому убираем
    // личное сами и перечитываем страницу.
    expect_context::<Auth>().on_change(move || {
        let _ = mine.try_set(None);
        refresh(false);
    });

    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            // Упавшую страницу прокрутка не повторяет — только «Повторить».
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && failure.try_with_untracked(String::is_empty) == Some(true)
            {
                load();
            }
        });
    }

    let toggle_favorite = move || {
        // Без входа — приглашение войти, а не отказ сервера, как у релиза.
        if account.get_untracked().is_none() {
            toasts.need_sign_in("Избранное — после входа в аккаунт");
            return;
        }
        let want = !favorite.get_untracked();
        // Оптимистично: отклик обязан быть мгновенным, откат — по ошибке.
        favorite.set(want);
        favorites.update(|count| *count = (*count + if want { 1 } else { -1 }).max(0));
        leptos::task::spawn_local(async move {
            let done = if want {
                bridge::add_favorite_collection(id).await
            } else {
                bridge::remove_favorite_collection(id).await
            };
            if let Err(error) = done {
                let _ = favorite.try_set(!want);
                let _ = favorites
                    .try_update(|count| *count = (*count + if want { -1 } else { 1 }).max(0));
                toasts.failure("Не получилось", &error);
            }
        });
    };

    // «Случайный релиз» — отдельный эндпоинт. Он умеет промахнуться
    // (сервер выбирает запись, которой уже нет): один повтор зашит в ядре,
    // а пустой ответ значит «не нашлось», а не сбой (`docs/API.md`).
    let open_random = move || {
        if rolling.get_untracked() {
            return;
        }
        rolling.set(true);
        leptos::task::spawn_local(async move {
            let answer = bridge::random_from_collection(id).await;
            // `try_set` отдаёт значение обратно, когда писать некуда: экран
            // ушёл. `Nav` живёт с приложением, и без этой проверки релиз
            // сам открывался поверх экрана, на который человек уже перешёл.
            if rolling.try_set(false).is_some() {
                return;
            }
            match answer {
                Ok(Some(release)) => nav.open_release(release),
                Ok(None) => toasts.show("В коллекции пусто", None),
                Err(error) => toasts.failure("Не получилось", &error),
            }
        });
    };

    let open_comments = move || {
        let (id, title) = card.with_value(|card| (card.id, card.title.clone()));
        nav.open_comments(Discussion::Collection(id), title);
    };

    // Буфера обмена может не быть вовсе — тогда честно говорим об этом.
    let copy_link = move || {
        let link = collection_link(id);
        leptos::task::spawn_local(async move {
            if copy_to_clipboard(&link).await {
                toasts.show("Ссылка скопирована", None);
            } else {
                toasts.show("Буфер обмена недоступен", None);
            }
        });
    };

    // Сколько релизов — для заголовка сетки. Пока сервер молчит, а страницы
    // ещё идут, говорим про загруженное: выдуманного итога быть не должно.
    let count_label = move || {
        let known = total.get();
        if known > 0 {
            return counted(known, "релиз", "релиза", "релизов");
        }
        let shown = releases.with(|value| value.len()) as i64;
        // Пока не приехало ничего, сказать нечего: «0 релизов» на странице,
        // которая ещё грузится, — выдуманный итог.
        if shown == 0 {
            return String::new();
        }
        if has_more.get() {
            more_than(shown, "релиз", "релиза", "релизов")
        } else {
            counted(shown, "релиз", "релиза", "релизов")
        }
    };

    let created_text = Memo::new(move |_| created_line(created.get(), local_now()));
    let login = move || {
        creator.with(|creator| {
            creator
                .as_ref()
                .map(|creator| creator.login.clone())
                .unwrap_or_default()
        })
    };
    // «Просмотрено N из M» — личное: без входа подписи нет.
    let watched = Memo::new(move |_| {
        account.get()?;
        watched_caption(
            mine.with(|mine| mine.as_ref().map_or(0, |mine| mine.watched)),
            total.get(),
        )
    });

    // «О коллекции»: описание, автор, дата, «В ваших списках». Уже 1280 —
    // под шапкой в той же панели, от 1280 — своей панелью справа, как
    // «Серии» у релиза. Блок один, место ему выбирает `narrow`.
    let about = move || {
        view! {
            <Show when=move || private.get()>
                <p class="collection-private">
                    <Icon name="lock-simple" size=IconSize::Xs />
                    "Это закрытая коллекция: её видно только владельцу."
                </p>
            </Show>

            <Show when=move || {
                card.with_value(|card| card.description.clone())
                    .is_some_and(|text| !text.trim().is_empty())
            }>
                <CollapsibleText prefix="collection" text=Signal::derive(move || {
                    card.with_value(|card| card.description.clone())
                        .unwrap_or_default()
                }) />
            </Show>

            <Show when=move || creator.with(Option::is_some)>
                // Кнопка, а не строка: отсюда открывается чужой
                // профиль. Номер автора бывает пустым у старых
                // ответов — тогда честно говорим, что открыть нечем.
                <button
                    class="collection-author"
                    type="button"
                    data-author="collection"
                    on:click=move |_| {
                        let author = creator
                            .with_untracked(|creator| creator.as_ref().map(|creator| creator.id));
                        match author {
                            Some(id) if id > 0 => nav.open_profile(id),
                            _ => toasts.show("У автора нет номера профиля", None),
                        }
                    }
                >
                    // Плашка строки списка: аватар, имя, стрелка. Аватар
                    // есть в ответе страницы; в выдаче поиска его нет —
                    // до ответа стоит буква.
                    {move || {
                        let login = login();
                        let avatar = creator.with(|creator| {
                            creator.as_ref().and_then(|creator| creator.avatar.clone())
                        });
                        view! {
                            <Avatar name=login.clone() src=avatar width=80 />
                            <span class="collection-author-name">{login}</span>
                        }
                    }}
                    <Icon name="caret-right" size=IconSize::Lg />
                </button>
            </Show>

            // Дата создания: на телефоне она стоит под названием, от 720 —
            // здесь (каскад показывает одну из двух).
            <Show when=move || !created_text.with(|value| value.is_empty())>
                <p class="collection-created collection-dates">{move || created_text.get()}</p>
            </Show>

            // «В ваших списках»: доли считает ядро по счётчикам страницы
            // коллекции. Без входа и у нетронутой коллекции сводки нет —
            // и блока нет.
            <Show when=move || {
                account.get().is_some()
                    && mine.with(|mine| mine.as_ref().is_some_and(|mine| mine.in_lists > 0))
            }>
                <section class="in-lists collection-lists">
                    <div class="section-head">
                        <div class="section-head-text">
                            <h3 class="section-title">"В ваших списках"</h3>
                        </div>
                    </div>
                    <div class="in-lists-bar">
                        {move || {
                            mine.with(|mine| mine.as_ref().map(|mine| mine.lists.clone()))
                                .unwrap_or_default()
                                .into_iter()
                                .map(|share| {
                                    let label = list_label(&share.list);
                                    view! {
                                        <span
                                            class=format!(
                                                "in-lists-part in-lists-part--{}",
                                                share.list.replace('_', "-"),
                                            )
                                            style=format!("width: {:.4}%", share.percent)
                                            title=format!("{label}: {}", grouped(share.count))
                                        ></span>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                    <dl class="legend">
                        {move || {
                            mine.with(|mine| mine.as_ref().map(|mine| mine.lists.clone()))
                                .unwrap_or_default()
                                .into_iter()
                                .map(|share| {
                                    view! {
                                        <div class="legend-row">
                                            <span
                                                class=format!(
                                                    "legend-dot legend-dot--{}",
                                                    share.list.replace('_', "-"),
                                                )
                                                aria-hidden="true"
                                            ></span>
                                            <dt class="legend-name">{list_label(&share.list)}</dt>
                                            <dd class="legend-count">{grouped(share.count)}</dd>
                                        </div>
                                    }
                                })
                                .collect_view()
                        }}
                    </dl>
                </section>
            </Show>
        }
    };

    view! {
        <div class="stack collection">
            <Show when=move || { state.get() == "private" }>
                <EmptyState
                    title="Коллекция закрыта"
                    hint="Владелец сделал её приватной."
                />
            </Show>
            <Show when=move || { state.get() == "deleted" }>
                <EmptyState
                    title="Коллекция удалена"
                    hint="Её больше нет — открывать нечего."
                />
            </Show>
            <Show when=move || { state.get() == "missing" }>
                <EmptyState
                    title="Коллекция не найдена"
                    hint="Возможно, ссылка устарела или коллекцию удалили."
                />
            </Show>

            <Show when=move || { state.get() == "found" }>
                // Адрес обложки — переменной на всю страницу, как у релиза:
                // размытые слои (`.release-backdrop`, `.release-blur`) берут
                // ту же картинку фоном (`docs/ux/V11.md`, № 4).
                <div
                    class="collection-body"
                    style={
                        let image = card.with_value(|card| card.image.clone());
                        move || match (proxy.get(), image.clone()) {
                            (Some(base), Some(url)) => {
                                let src = bridge::image(&Some(base), &url, 320);
                                format!("--release-cover:url(\"{src}\")")
                            }
                            _ => String::new(),
                        }
                    }
                >
                    <div class="release-content collection-main">
                        <span class="release-backdrop" aria-hidden="true">
                            <span></span>
                        </span>
                        <header class="release-hero collection-hero">
                            // Обложка: на телефоне — во всю ширину под
                            // названием, на десктопе — лежачая 272×153 слева.
                            <span
                                class="poster poster--large collection-cover"
                                use:hero=card.with_value(|card| card.title.clone())
                            >
                                {
                                    let image = card.with_value(|card| card.image.clone());
                                    let letter = card
                                        .with_value(|card| {
                                            card.title.chars().next().unwrap_or('?').to_string()
                                        });
                                    move || match (proxy.get(), image.clone()) {
                                        (Some(base), Some(url)) => {
                                            let base = Some(base);
                                            let src = bridge::image(&base, &url, 720);
                                            let set = bridge::image_set(&base, &url, &[480, 720]);
                                            view! {
                                                <FadeImage
                                                    src=src
                                                    srcset=set
                                                    sizes="(max-width: 719px) 100vw, 272px"
                                                    lazy=false
                                                    priority=true
                                                />
                                            }
                                                .into_any()
                                        }
                                        _ => {
                                            view! { <span class="poster-letter">{letter.clone()}</span> }
                                                .into_any()
                                        }
                                    }
                                }
                                // Телефон: обложка продолжается под
                                // показателями и главной кнопкой, размытие
                                // нарастает слоями — приём релиза.
                                <span class="release-blur" aria-hidden="true">
                                    <span></span>
                                    <span></span>
                                    <span></span>
                                </span>
                            </span>

                            <div class="release-headline">
                                <div class="release-heading">
                                    <div class="release-name">
                                        <h2 class="release-title collection-title">
                                            {move || card.with_value(|card| card.title.clone())}
                                        </h2>
                                        <ActionMenu
                                            label="Действия над коллекцией"
                                            items=Signal::derive(|| {
                                                vec![
                                                    MenuItem::new("link", "Скопировать ссылку"),
                                                    MenuItem::new("comments", "Все комментарии"),
                                                ]
                                            })
                                            on_pick=Callback::new(move |picked: String| {
                                                match picked.as_str() {
                                                    "link" => copy_link(),
                                                    "comments" => open_comments(),
                                                    _ => {}
                                                }
                                            })
                                            anchor="collection-more"
                                            class="btn btn--ghost release-more"
                                            icon=IconSize::Lg
                                        />
                                    </div>
                                    // Телефон: «Коллекция · автор» и дата
                                    // создания под названием. От 720 обе
                                    // живут в «О коллекции».
                                    <div class="release-original collection-byline">
                                        <span class="release-latin">
                                            {move || {
                                                let login = login();
                                                if login.is_empty() {
                                                    "Коллекция".to_string()
                                                } else {
                                                    format!("Коллекция · {login}")
                                                }
                                            }}
                                        </span>
                                        <Show when=move || !created_text.with(|value| value.is_empty())>
                                            <span class="release-kind">
                                                <span class="release-kind-text collection-dates">
                                                    {move || created_text.get()}
                                                </span>
                                            </span>
                                        </Show>
                                    </div>
                                </div>

                                // Строка показателей — та же, что у релиза:
                                // релизы, избранное, обновление.
                                <div class="release-stats" role="list">
                                    {move || {
                                        let size = Size {
                                            total: total.get(),
                                            shown: releases.with(|value| value.len()) as i64,
                                            has_more: has_more.get(),
                                        };
                                        stats_cells(size, favorites.get(), updated.get(), local_now())
                                            .into_iter()
                                            .map(|cell| {
                                                view! {
                                                    <div class="release-stat" role="listitem">
                                                        <span class="release-stat-value">
                                                            {cell.value}
                                                            {cell.star.then(|| view! {
                                                                <Icon name="star" filled=true size=IconSize::Sm />
                                                            })}
                                                        </span>
                                                        <span class="release-stat-label">{cell.label}</span>
                                                    </div>
                                                }
                                            })
                                            .collect_view()
                                    }}
                                </div>

                                // Главная кнопка 56 и три плитки действий:
                                // на телефоне плитки под кнопкой, на десктопе —
                                // в одну строку с ней.
                                <div class="release-actions">
                                    <div class="release-action">
                                        <button
                                            class="btn btn--primary btn--lg collection-random"
                                            type="button"
                                            data-random="collection"
                                            disabled=move || rolling.get()
                                            on:click=move |_| open_random()
                                        >
                                            <Icon name="shuffle" size=IconSize::Md />
                                            <span class="btn-label">"Случайный релиз"</span>
                                        </button>
                                    </div>

                                    {move || {
                                        watched
                                            .get()
                                            .map(|text| view! { <p class="collection-watched">{text}</p> })
                                    }}

                                    <div class="release-panel">
                                        // «В избранное» — как у релиза: подпись
                                        // словами, включённое — залитое сердце.
                                        // Число стоит в строке показателей.
                                        <button
                                            class="release-tile release-chip release-tile--favorite"
                                            class:release-chip--on=move || favorite.get()
                                            type="button"
                                            data-favorite="collection"
                                            aria-pressed=move || if favorite.get() { "true" } else { "false" }
                                            aria-label=move || {
                                                format!("В избранное · в избранном у {}", grouped(favorites.get()))
                                            }
                                            title=move || {
                                                if favorite.get() { "Убрать из избранного" } else { "В избранное" }
                                            }
                                            on:click=move |_| toggle_favorite()
                                        >
                                            <Icon name="heart" filled=favorite size=IconSize::Tile />
                                            <span class="release-tile-label">
                                                {move || if favorite.get() { "В избранном" } else { "В избранное" }}
                                            </span>
                                        </button>

                                        // Комментарии ведут на экран всех
                                        // комментариев. Блока предпросмотра под
                                        // сеткой нет намеренно: сетка догружается
                                        // при прокрутке, и блок уезжал бы вниз
                                        // без конца.
                                        <button
                                            class="release-tile release-chip"
                                            type="button"
                                            data-comments="collection"
                                            data-count=move || comments.get().to_string()
                                            aria-label=move || {
                                                let count = comments.get();
                                                if count > 0 {
                                                    format!("Комментарии: {}", grouped(count))
                                                } else {
                                                    "Комментарии".to_string()
                                                }
                                            }
                                            title="Комментарии"
                                            on:click=move |_| open_comments()
                                        >
                                            <Icon name="chat-circle" size=IconSize::Tile />
                                            <span class="release-tile-label">
                                                {move || reviews_label(comments.get())}
                                            </span>
                                        </button>

                                        // «Поделиться» копирует веб-ссылку:
                                        // системной шторки «поделиться» в
                                        // вебвью нет ни на маке, ни на Android.
                                        <button
                                            class="release-tile release-chip"
                                            type="button"
                                            data-share="collection"
                                            title="Скопировать ссылку"
                                            on:click=move |_| copy_link()
                                        >
                                            <Icon name="share" size=IconSize::Tile />
                                            <span class="release-tile-label">"Поделиться"</span>
                                        </button>
                                    </div>
                                </div>
                            </div>
                        </header>

                        {move || {
                            narrow
                                .get()
                                .then(|| view! { <div class="collection-notes">{about()}</div> })
                        }}

                        // Заголовок сетки: сколько релизов.
                        <section class="collection-stats">
                            <Show when=move || { !count_label().is_empty() }>
                                <h3 class="section-title">{move || count_label()}</h3>
                            </Show>
                        </section>

                        <Show when=move || !failure.with(|value| value.is_empty())>
                            <ErrorState
                                message=failure
                                on_retry=Callback::new(move |()| {
                                    failure.set(String::new());
                                    load();
                                })
                            />
                        </Show>

                        <Show when=move || releases.with(|value| value.is_empty()) && loading.get()>
                            <SkeletonGrid />
                        </Show>

                        // Окно на длинной выдаче — `ReleaseGrid`.
                        <ReleaseGrid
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

                        <Show when=move || loading.get() && !releases.with(|value| value.is_empty())>
                            <p class="muted" role="status">"Загрузка…"</p>
                        </Show>
                    </div>

                    // От 1280 — панель «О коллекции» шириной 400.
                    {move || {
                        (!narrow.get())
                            .then(|| {
                                view! {
                                    <aside class="collection-side" aria-label="О коллекции">
                                        <div class="section-head">
                                            <div class="section-head-text">
                                                <h3 class="section-title">"О коллекции"</h3>
                                            </div>
                                        </div>
                                        <div class="collection-notes">{about()}</div>
                                    </aside>
                                }
                            })
                    }}
                </div>
            </Show>
        </div>
    }
}

/// Имя списка по его коду из сводки ядра: «Смотрю», «В планах»…
fn list_label(list: &str) -> &'static str {
    LISTS
        .iter()
        .find(|(id, _)| *id == list)
        .map_or("", |(_, label)| *label)
}

#[cfg(test)]
mod tests {
    use super::{
        Size, civil, collection_link, created_line, day_label, list_label, reviews_label,
        stats_cells, watched_caption,
    };

    /// 2024-05-12 00:00 UTC.
    const MAY_12_2024: i64 = 1_715_472_000;
    /// 2026-09-12 12:00 UTC.
    const SEP_12_2026: i64 = 1_789_214_400;

    #[test]
    fn civil_knows_the_calendar() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(MAY_12_2024 / 86_400), (2024, 5, 12));
        // Високосный день: 2024 год делится на 4 и не делится на 100.
        assert_eq!(civil(19_782), (2024, 2, 29));
        // 2000 — исключение из исключения: делится на 400, значит високосный.
        assert_eq!(civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn day_label_speaks_about_near_days_by_name() {
        assert_eq!(
            day_label(SEP_12_2026, SEP_12_2026).as_deref(),
            Some("сегодня")
        );
        // Разные часы тех же суток — всё ещё «сегодня».
        assert_eq!(
            day_label(SEP_12_2026 - 11 * 3_600, SEP_12_2026).as_deref(),
            Some("сегодня")
        );
        assert_eq!(
            day_label(SEP_12_2026 - 86_400, SEP_12_2026).as_deref(),
            Some("вчера")
        );
        // Позавчера уже называется числом.
        assert_eq!(
            day_label(SEP_12_2026 - 2 * 86_400, SEP_12_2026).as_deref(),
            Some("10 сентября")
        );
    }

    #[test]
    fn day_label_names_the_year_only_when_it_differs() {
        assert_eq!(
            day_label(MAY_12_2024, SEP_12_2026).as_deref(),
            Some("12 мая 2024")
        );
        // Нынешний год не называется: он и так нынешний.
        assert_eq!(
            day_label(SEP_12_2026 - 30 * 86_400, SEP_12_2026).as_deref(),
            Some("13 августа")
        );
        // Ноль — это «не заполнено», а не 1 января 1970 года.
        assert_eq!(day_label(0, SEP_12_2026), None);
        assert_eq!(day_label(-5, SEP_12_2026), None);
    }

    #[test]
    fn created_line_names_the_day_or_stays_empty() {
        assert_eq!(
            created_line(MAY_12_2024, SEP_12_2026),
            "создана 12 мая 2024"
        );
        assert_eq!(
            created_line(SEP_12_2026 - 86_400, SEP_12_2026),
            "создана вчера"
        );
        // Даты нет — строки тоже нет, и место под неё не занимается.
        assert_eq!(created_line(0, SEP_12_2026), "");
    }

    fn cells(size: Size, favorites: i64, updated: i64) -> Vec<(String, &'static str, bool)> {
        stats_cells(size, favorites, updated, SEP_12_2026)
            .into_iter()
            .map(|cell| (cell.value, cell.label, cell.star))
            .collect()
    }

    #[test]
    fn stats_name_releases_favorites_and_the_update() {
        let size = Size {
            total: 100,
            shown: 25,
            has_more: true,
        };
        assert_eq!(
            cells(size, 11_617, SEP_12_2026 - 30 * 86_400),
            vec![
                ("100".to_string(), "релизов", false),
                ("11\u{a0}617".to_string(), "в избранном", true),
                ("13 августа".to_string(), "обновлена", false),
            ]
        );
        // Слово склоняется по числу, а «вчера» в ячейке — с прописной.
        let size = Size {
            total: 42,
            shown: 25,
            has_more: true,
        };
        let row = cells(size, 0, SEP_12_2026 - 86_400);
        assert_eq!(row[0], ("42".to_string(), "релиза", false));
        assert_eq!(row[1], ("0".to_string(), "в избранном", true));
        assert_eq!(row[2], ("Вчера".to_string(), "обновлена", false));
        // Прошлый год: месяц и год, без числа — иначе ячейка не вмещает.
        let row = cells(size, 0, SEP_12_2026 - 400 * 86_400);
        assert_eq!(row[2], ("Авг. 2025".to_string(), "обновлена", false));
    }

    #[test]
    fn stats_do_not_invent_a_total() {
        // Сервер числа не назвал, страницы ещё идут — «25+», а не «25».
        let size = Size {
            total: 0,
            shown: 25,
            has_more: true,
        };
        assert_eq!(cells(size, 5, 0)[0], ("25+".to_string(), "релизов", false));
        // Загружено всё — это и есть итог.
        let size = Size {
            total: 0,
            shown: 21,
            has_more: false,
        };
        assert_eq!(cells(size, 5, 0)[0], ("21".to_string(), "релиз", false));
        // Ничего не приехало — ячейки релизов нет, даты без даты тоже.
        let size = Size {
            total: 0,
            shown: 0,
            has_more: true,
        };
        assert_eq!(
            cells(size, 5, 0),
            vec![("5".to_string(), "в избранном", true)]
        );
    }

    #[test]
    fn watched_caption_needs_a_total() {
        assert_eq!(
            watched_caption(34, 100).as_deref(),
            Some("Просмотрено 34 из 100")
        );
        assert_eq!(
            watched_caption(0, 42).as_deref(),
            Some("Просмотрено 0 из 42")
        );
        assert_eq!(
            watched_caption(1_200, 1_500).as_deref(),
            Some("Просмотрено 1\u{a0}200 из 1\u{a0}500")
        );
        // Счётчики сервера расходятся — больше, чем есть, не просмотреть.
        assert_eq!(
            watched_caption(101, 100).as_deref(),
            Some("Просмотрено 100 из 100")
        );
        assert_eq!(watched_caption(3, 0), None);
    }

    #[test]
    fn reviews_label_keeps_the_word_while_it_fits() {
        assert_eq!(reviews_label(0), "Отзывы");
        assert_eq!(reviews_label(159), "Отзывы · 159");
        assert_eq!(reviews_label(999), "Отзывы · 999");
        assert_eq!(reviews_label(19_940), "19\u{a0}940");
    }

    #[test]
    fn collection_link_is_a_web_address() {
        assert_eq!(
            collection_link(510),
            "https://anixart-app.com/collection/510"
        );
    }

    #[test]
    fn list_label_knows_the_five_lists() {
        assert_eq!(list_label("watching"), "Смотрю");
        assert_eq!(list_label("on_hold"), "Отложено");
        assert_eq!(list_label("нет такого"), "");
    }
}
