//! Поиск: поле, локальная история запросов, выдача релизов.
//!
//! Истории запросов в API нет — в оригинале она тоже локальная (Room).
//! У нас она в настройках ядра: пережить перезапуск она обязана, а фронт
//! состояние на диск не пишет (ADR-002).
//!
//! Групп выдачи в проекте три (релизы, коллекции, профили) — это три разных
//! эндпоинта. Здесь релизы и люди: коллекции ищутся на своём экране пилюлей
//! из шапки, и рисовать их группу здесь значило бы искать одно и то же
//! дважды.
//!
//! [`PeopleSearch`] экрана поиска не занимает: это выдача пилюли «Поиск
//! людей», и живёт она на экране профиля. Лежит здесь потому, что это
//! поиск, а не профиль, — механика запроса, задержки и догрузки ровно та
//! же, что у релизов выше.

use crate::components::arrive;
use crate::components::more_than;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, FranchiseHit, Profile, ProxyBase, Release};
use crate::components::{
    Avatar, EmptyState, ErrorState, FadeImage, ReleaseCard, ReleaseGrid, SkeletonGrid,
    SkeletonPeople, arrive_on_mount, counted, people_search_request, search_request,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{Nav, Tab as Section};
use crate::screen::ScrollMetrics;
use crate::shell::Commands;

use crate::{PREFETCH_SCREENS, SEARCH_DELAY_MS};

#[component]
pub fn Search() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let field = NodeRef::<leptos::html::Input>::new();

    let query = RwSignal::new(String::new());
    let releases = RwSignal::new(Vec::<Release>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(false);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let history = RwSignal::new(Vec::<String>::new());
    let toasts = expect_context::<crate::components::Toasts>();
    // Франшиза запроса (F6, `docs/ux/`; вид — `docs/ux/V11.md`, № 14):
    // «Наруто» — это 27 релизов, и смотреть их хочется по порядку, а не
    // россыпью выдачи. Какая франшиза относится к запросу, решает сервер:
    // тот же поиск с `API-Version: v2` отдаёт её полем `related`
    // (`bridge::search_franchise`) — так же, как у оригинала. Годы едут
    // отдельным запросом и дописываются в ту же строку.
    let franchise = RwSignal::new(None::<FranchiseHit>);
    let franchise_years = RwSignal::new(None::<(i32, i32)>);
    // Пустой поиск — не пустой экран (F5, `docs/ux/`): «Популярное» той же
    // выдачей, что полка «Обзора». Грузится один раз, при первом показе.
    let popular = RwSignal::new(Vec::<Release>::new());
    let popular_asked = StoredValue::new(false);
    // До ответа (или отказа) на месте полки — её заготовка, а не пустой экран.
    let popular_pending = RwSignal::new(true);
    let active = crate::screen::is_active();
    Effect::new(move |_| {
        if !active.get() || popular_asked.get_value() {
            return;
        }
        popular_asked.set_value(true);
        leptos::task::spawn_local(async move {
            let Some(tab) = bridge::popular_tabs()
                .await
                .ok()
                .and_then(|tabs| tabs.into_iter().next())
            else {
                let _ = popular_pending.try_set(false);
                return;
            };
            if let Ok(found) = bridge::filter_releases(&tab.filter, 0).await {
                let _ = popular.try_set(found.content);
            }
            let _ = popular_pending.try_set(false);
        });
    });
    let commands = expect_context::<Commands>();
    let generation = RwSignal::new(0_u32);
    // Таймер вместе со своим замыканием: держать его живым обязательно.
    let timer = StoredValue::new_local(None::<(i32, wasm_bindgen::closure::Closure<dyn FnMut()>)>);

    let read_history = move || {
        leptos::task::spawn_local(async move {
            if let Ok(saved) = bridge::search_history_local().await {
                let _ = history.try_set(saved);
            }
        });
    };
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            read_history();
        }
    });

    // Годы франшизы: первая и последняя часть. Строка уже стоит — годы
    // дописываются в её подпись и ничего не двигают.
    let look_up_years = move |hit: &FranchiseHit, ticket: u32| {
        let (id, count) = (hit.id, hit.count);
        leptos::task::spawn_local(async move {
            let Ok(years) = bridge::franchise_years(id, count).await else {
                return;
            };
            if generation.try_get_untracked() != Some(ticket) {
                return;
            }
            if let (Some(first), Some(last)) = (years.first, years.last) {
                let _ = franchise_years.try_set(Some((first, last)));
            }
        });
    };

    let load = move |next: i64| {
        let text = query.get_untracked().trim().to_string();
        if text.is_empty() {
            return;
        }
        if loading.get_untracked() || (next > 0 && !has_more.get_untracked()) {
            return;
        }
        loading.set(true);
        failure.set(String::new());
        let ticket = generation.get_untracked();
        leptos::task::spawn_local(async move {
            // Первая страница ждёт и выдачу, и франшизу: оба запроса уходят
            // разом и стоят одного обмена с сервером, зато строка франшизы
            // встаёт вместе с выдачей, а не выскакивает над ней секундой
            // позже, сдвигая сетку. Не ответила франшиза — её просто нет.
            let (answer, hit) = if next == 0 {
                let (answer, hit) = both(
                    bridge::search_releases_any(&text, next),
                    bridge::search_franchise(&text),
                )
                .await;
                (answer, hit.ok().flatten())
            } else {
                (bridge::search_releases_any(&text, next).await, None)
            };
            // Пока ответ шёл, запрос мог смениться: смешивать выдачи нельзя.
            // После `await` — только `try_*` (CLAUDE.md).
            if generation.try_get_untracked() != Some(ticket) {
                return;
            }
            match answer {
                Ok(result) => {
                    if next == 0 {
                        // Франшиза без выдачи не показывается: пустая выдача
                        // объясняется словами, и строка над ними спорила бы.
                        if let Some(hit) = hit.filter(|_| !result.content.is_empty()) {
                            look_up_years(&hit, ticket);
                            let _ = franchise.try_set(Some(hit));
                        }
                        let _ = releases.try_set(result.content);
                    } else {
                        let _ = releases.try_update(|list| list.extend(result.content));
                    }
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

    // Запрос попадает в историю не по каждому набранному символу, а когда
    // человек показал, что это законченный запрос: нажал Enter или открыл
    // что-то из выдачи. Иначе история забивается огрызками «н», «на», «нар».
    let remember = move || {
        let text = query.get_untracked().trim().to_string();
        if text.is_empty() {
            return;
        }
        bridge::remember_search(text);
        read_history();
    };

    // Запрос отложен на `SEARCH_DELAY_MS`: пока он не ушёл, «Ничего не
    // нашлось» было бы неправдой — экран объяснял пустоту, которой ещё не
    // искали (ревью 2026-11-05). Тот же приём, что у поиска людей.
    let pending = RwSignal::new(false);
    let restart = move || {
        let _ = pending.try_set(false);
        generation.update(|value| *value += 1);
        releases.set(Vec::new());
        franchise.set(None);
        franchise_years.set(None);
        page.set(0);
        has_more.set(false);
        loading.set(false);
        load(0);
    };
    expect_context::<Commands>().on_refresh(restart);

    let run = move || {
        restart();
        remember();
    };

    // Просьба снаружи: «Искать во всём каталоге» из пустой выдачи по списку.
    // Экран поиска уже смонтирован и о просителе не знает, поэтому запрос
    // приходит шиной (`components::ask_search`).
    {
        let request = search_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = request.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) || text.trim().is_empty() {
                return ticket;
            }
            query.set(text);
            run();
            ticket
        });
    }

    let schedule = move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        // Прежний таймер снимаем до того, как уронить его замыкание: иначе
        // отменённое замыкание освободится, а сработать успеет.
        timer.update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
        // Замыкание держим у себя, а не отдаём в `setTimeout` и роняем:
        // `once_into_js` возвращает лишь ручку, и её падение освобождает
        // данные. Таймер стрелял по освобождённой памяти — вебвью падал
        // «Unreachable code should not be executed», и ловилось это не
        // каждый прогон.
        pending.set(!query.get_untracked().trim().is_empty());
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(restart);
        if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            SEARCH_DELAY_MS,
        ) {
            timer.set_value(Some((handle, closure)));
        }
    };

    // Догрузка по прокрутке экрана — та же механика, что в каталоге.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            // Упавшую страницу прокрутка не повторяет — только «Повторить».
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && failure.try_with_untracked(String::is_empty) == Some(true)
            {
                load(page.get_untracked());
            }
        });
    }

    // Поле в фокусе при каждом входе, а не только при первом: иначе второй
    // Cmd+K приводит на экран без каретки в поле.
    let active = crate::screen::is_active();
    Effect::new(move |_| {
        if !active.get() {
            return;
        }
        if let Some(input) = field.get() {
            queue_microtask(move || {
                let _ = input.focus();
            });
        }
    });

    // Поле шапки (десктоп): набранное там приходит шиной, а нынешний запрос
    // уходит обратно — его меняют ещё история и «Искать во всём каталоге».
    {
        let typed = crate::components::search_typed_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = typed.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            let cleared = text.trim().is_empty();
            query.set(text);
            if cleared {
                restart();
            } else {
                schedule();
            }
            ticket
        });
        let entered = crate::components::search_entered_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = entered.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            query.set(text);
            run();
            ticket
        });
        let shared = crate::components::search_text();
        Effect::new(move |_| shared.set(query.get()));
    }

    let open_filter = move || {
        nav.select(Section::Catalog);
        Commands::fire(commands.filters);
    };
    let shown_count = move || {
        let shown = releases.with(|value| value.len()) as i64;
        if shown == 0 {
            String::new()
        } else if has_more.get() {
            more_than(shown, "релиз", "релиза", "релизов")
        } else {
            counted(shown, "релиз", "релиза", "релизов")
        }
    };
    let clear_history = move || {
        // Сразу и без вопроса, но с отменой (N6, `docs/ux/`): тост
        // «Очищено · Отменить» возвращает прежние запросы.
        let before = history.get_untracked();
        history.set(Vec::new());
        leptos::task::spawn_local(async move {
            if bridge::clear_search_history().await.is_err() {
                let _ = history.try_set(before);
                toasts.show("Не удалось очистить историю — попробуйте ещё раз", None);
                return;
            }
            let undo = Callback::new(move |()| {
                let before = before.clone();
                leptos::task::spawn_local(async move {
                    if bridge::restore_search_history(before).await.is_ok()
                        && let Ok(saved) = bridge::search_history_local().await
                    {
                        let _ = history.try_set(saved);
                    }
                });
            });
            toasts.show("Недавние запросы очищены", Some(undo));
        });
    };

    view! {
        <div class="stack search">
            // Телефон: пилюля 48 — лупа, поле и крестик очистки внутри;
            // значок фильтра справа, вне пилюли (DESIGN.md версии 2,
            // «Поиск»). Крестик — только когда есть что стирать; свой, а не
            // родной `::-webkit-search-cancel-button`: тот в Android WebView
            // рисуется по-своему. На десктопе запрос набирают в пилюле
            // верхней строки (`shell.rs`), а здесь остаётся строка «сколько
            // нашлось» со значком фильтра справа.
            <div class="search-bar">
                <div class="search-field-wrap">
                    <span class="search-field-icon" aria-hidden="true">
                        <Icon name="magnifying-glass" size=IconSize::Lg />
                    </span>
                    <input
                        class="search-field"
                        node_ref=field
                        type="search"
                        // «Найти» на экранной клавиатуре вместо перевода строки.
                        enterkeyhint="search"
                        placeholder="Поиск аниме"
                        aria-label="Поиск релизов"
                        prop:value=move || query.get()
                        on:input=move |event| {
                            if let Some(input) = event
                                .target()
                                .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                            {
                                query.set(input.value());
                                schedule();
                            }
                        }
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if event.key() == "Enter" {
                                // Enter ищет сразу: ждать полсекунды после явного
                                // намерения незачем.
                                event.prevent_default();
                                run();
                            }
                        }
                    />
                    <Show when=move || !query.with(|value| value.is_empty())>
                        <button
                            class="search-field-clear"
                            type="button"
                            aria-label="Очистить поиск"
                            on:click=move |_| {
                                query.set(String::new());
                                restart();
                                if let Some(input) = field.get_untracked() {
                                    let _ = input.focus();
                                }
                            }
                        >
                            <Icon name="x" size=IconSize::Lg />
                        </button>
                    </Show>
                </div>
                <span class="search-shown search-shown--bar">{shown_count}</span>
                // Искать не по названию, а по признакам — тоже поиск (F5).
                <button
                    class="search-filter"
                    type="button"
                    aria-label="Фильтр каталога"
                    title="Фильтр каталога"
                    on:click=move |_| open_filter()
                >
                    <Icon name="sliders-horizontal" size=IconSize::Lg />
                </button>
            </div>

            <Show when=move || {
                query.get().trim().is_empty() && !history.with(|value| value.is_empty())
            }>
                <section class="search-history">
                    <div class="section-head">
                        <div class="section-head-text">
                            <h2 class="section-title">"Недавние запросы"</h2>
                        </div>
                        <button
                            class="section-action section-action--text"
                            type="button"
                            on:click=move |_| clear_history()
                        >
                            "Очистить"
                        </button>
                    </div>
                    <div class="chip-row">
                        <For
                            each=move || history.get()
                            key=|text| text.clone()
                            children=move |text| {
                                let pick = text.clone();
                                view! {
                                    <button
                                        class="chip chip--button chip--icon"
                                        type="button"
                                        on:click=move |_| {
                                            query.set(pick.clone());
                                            run();
                                        }
                                    >
                                        <Icon name="clock-counter-clockwise" size=IconSize::Md />
                                        {text.clone()}
                                    </button>
                                }
                            }
                        />
                    </div>
                </section>
            </Show>

            <Show when=move || query.get().trim().is_empty()>
                <crate::overview::Shelf
                    title="Популярное"
                    subtitle=""
                    releases=popular
                    loading=popular_pending
                    name="search-popular"
                    on_show_all=Callback::new(move |()| nav.open_popular())
                />
            </Show>

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    title="Поиск не удался"
                    message=failure
                    on_retry=Callback::new(move |()| run())
                />
            </Show>

            <Show when=move || releases.with(|value| value.is_empty()) && (loading.get() || pending.get())>
                <SkeletonGrid />
            </Show>

            <Show when=move || {
                releases.with(|value| value.is_empty()) && !loading.get() && !pending.get()
                    && !query.get().trim().is_empty() && failure.with(|value| value.is_empty())
            }>
                <EmptyState
                    title="Ничего не нашлось"
                    hint="Ни в названии, ни у студии, режиссёра или автора. Попробуйте короче."
                    action="В каталог"
                    on_action=Callback::new(move |()| nav.select(Section::Catalog))
                />
            </Show>

            // Франшиза — одной строкой над выдачей (`docs/ux/V11.md`,
            // № 14): веер постеров, имя, число релизов и годы; нажатие
            // открывает части по порядку выхода.
            <Show when=move || franchise.with(|value| value.is_some()) && !query.get().trim().is_empty()>
                {move || {
                    franchise
                        .get()
                        .map(|hit| {
                            let (id, name, count) = (hit.id, hit.name.clone(), hit.count);
                            let open_name = name.clone();
                            view! {
                                <button
                                    class="search-franchise"
                                    type="button"
                                    data-franchise=""
                                    use:arrive_on_mount
                                    on:click=move |_| {
                                        // Открытая франшиза — тоже
                                        // законченный запрос.
                                        remember();
                                        nav.open_franchise(id, open_name.clone(), count, None);
                                    }
                                >
                                    <FranchiseFan images=hit.images.clone() name=name.clone() />
                                    <span class="search-franchise-text">
                                        <span class="search-franchise-kind">"Франшиза"</span>
                                        <span class="search-franchise-name">{name}</span>
                                        <span class="search-franchise-facts">
                                            {move || franchise_facts(count, franchise_years.get())}
                                        </span>
                                    </span>
                                    <span class="search-franchise-go" aria-hidden="true">
                                        <Icon name="caret-right" size=IconSize::Lg />
                                    </span>
                                </button>
                            }
                        })
                }}
            </Show>

            // Карточка из поиска беднее карточки из каталога: API отдаёт
            // 40 полей против 76. Поэтому части подписей на ней не будет —
            // и это честнее, чем рисовать пустые места.
            // Сколько нашлось: пока выдача продолжается — нижней границей
            // («Более 25 релизов»), общего числа API не отдаёт (`docs/API.md`).
            // На десктопе это число стоит в строке со значком фильтра.
            <Show when=move || !releases.with(|value| value.is_empty())>
                <p class="search-shown search-shown--line">{shown_count}</p>
            </Show>

            // Окно на длинной выдаче — `ReleaseGrid`.
            <ReleaseGrid
                items=releases
                card=move |release| {
                    view! {
                        <ReleaseCard
                            release=release
                            on_open=Callback::new(move |release| {
                                // Запрос, по которому что-то открыли, —
                                // и есть законченный запрос.
                                remember();
                                nav.open_release(release);
                            })
                        />
                    }
                }
            />

            <Show when=move || loading.get() && !releases.with(|value| value.is_empty())>
                <p class="muted" role="status">"Загрузка…"</p>
            </Show>
        </div>
    }
}

/// Найденные люди — выдача пилюли «Поиск людей» из шапки «Профиля».
///
/// Раздел про людей обязан искать людей: прежде пилюля на «Профиле»
/// обещала «Поиск аниме» и уводила на каталог — «поиск на профиле должен
/// искать людей» (замечание пользователя после теста APK). Эндпоинт —
/// `search/profiles/{page}`, тот же `SearchRequest`, что у релизов и
/// коллекций, и токена не требует.
///
/// Выдача живёт на самом экране профиля, а не отдельным экраном: стоило
/// положить экран на стек, и на телефоне каскад убрал бы пилюлю
/// (`.header[data-nested] .search-box`) — продолжать набирать стало бы
/// нечем. Пока запрос непуст, свой профиль спрятан каскадом
/// (`.profile--searching`), но **не размонтирован**: его блоки держат
/// догруженные страницы друзей и оценок (ADR-011).
///
/// Строка результата бедная намеренно: в этой выдаче десять полей —
/// аватар, логин, «в сети» и значок, — и ни счётчиков, ни статуса в ней
/// нет (`docs/API.md`). Рисовать пустые места вместо них нечестно.
#[component]
pub fn PeopleSearch(
    /// Открыть профиль по номеру.
    on_open: Callback<i64>,
    /// Идёт ли поиск: экран профиля прячет по нему своё содержимое.
    active: RwSignal<bool>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let people = RwSignal::new(Vec::<Profile>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(false);
    let loading = RwSignal::new(false);
    // Запрос набран, но ответа ещё нет: полсекунды задержки плюс сама сеть.
    // Отдельно от `loading`, потому что `load` по нему же и отказывается
    // начинать второй запрос, — а тут ждать надо ещё до первого. Без него
    // выдача успевала сказать «Никого не нашлось» **до** запроса: список
    // пуст, `loading` ещё ложь, и объяснение пустоты выскакивало на том
    // самом полусекундном окне.
    let pending = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let generation = RwSignal::new(0_u32);
    // Таймер вместе со своим замыканием: `once_into_js` вернул бы только
    // ручку, и её падение освободило бы данные под уже взведённым таймером.
    let timer = StoredValue::new_local(None::<(i32, wasm_bindgen::closure::Closure<dyn FnMut()>)>);

    let load = move |next: i64| {
        let text = query.get_untracked().trim().to_string();
        if text.is_empty() {
            return;
        }
        if loading.get_untracked() || (next > 0 && !has_more.get_untracked()) {
            return;
        }
        loading.set(true);
        failure.set(String::new());
        let ticket = generation.get_untracked();
        leptos::task::spawn_local(async move {
            let answer = bridge::search_profiles(&text, next).await;
            // Пока ответ шёл, запрос мог смениться: смешивать выдачи нельзя.
            // Дальше — только `try_*`: экран профиля живёт в стеке, и
            // уйти с него успевают раньше, чем отвечает сеть.
            if generation.try_get_untracked() != Some(ticket) {
                return;
            }
            match answer {
                Ok(result) => {
                    if next == 0 {
                        let _ = people.try_set(result.content);
                    } else {
                        let _ = people.try_update(|list| list.extend(result.content));
                    }
                    let _ = has_more.try_set(result.has_more);
                    let _ = page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
            let _ = pending.try_set(false);
        });
    };

    let restart = move || {
        generation.update(|value| *value += 1);
        people.set(Vec::new());
        page.set(0);
        has_more.set(false);
        loading.set(false);
        failure.set(String::new());
        pending.set(!query.get_untracked().trim().is_empty());
        load(0);
    };

    // Запрос идёт с задержкой: печатают быстрее, чем отвечает сеть.
    // Прежний таймер снимаем **до** того, как уронить его замыкание.
    let schedule = move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        timer.update_value(|slot| {
            if let Some((handle, _)) = slot.take() {
                window.clear_timeout_with_handle(handle);
            }
        });
        // Ждём мы уже сейчас, а не с момента запроса: иначе полсекунды
        // задержки экран объясняет пустоту, которой ещё не искали.
        pending.set(true);
        let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(restart);
        if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            SEARCH_DELAY_MS,
        ) {
            timer.set_value(Some((handle, closure)));
        }
    };

    // Просьба от пилюли в шапке. Пустая строка возвращает свой профиль
    // сразу: ждать полсекунды, чтобы показать то, что и так на месте,
    // незачем.
    {
        let request = people_search_request();
        Effect::new(move |seen: Option<u32>| {
            let Some((text, ticket)) = request.get() else {
                return seen.unwrap_or(0);
            };
            if seen == Some(ticket) {
                return ticket;
            }
            let cleared = text.trim().is_empty();
            query.set(text);
            active.set(!cleared);
            if cleared {
                restart();
            } else {
                schedule();
            }
            ticket
        });
    }

    // Догрузка по прокрутке экрана — та же механика, что в каталоге.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && !query.get_untracked().trim().is_empty()
                && failure.try_with_untracked(String::is_empty) == Some(true)
            {
                load(page.get_untracked());
            }
        });
    }

    view! {
        <Show when=move || active.get()>
            <section class="people" aria-label="Найденные люди">
                // Заголовок реактивный, поэтому свой, а не `SectionHeader`:
                // тот берёт подпись раз и навсегда, а здесь она меняется с
                // каждым набранным словом.
                <div class="section-head">
                    <div class="section-head-text">
                        <h3 class="section-title">
                            {move || format!("Люди: «{}»", query.get().trim())}
                        </h3>
                    </div>
                </div>

                <Show when=move || !failure.with(|value| value.is_empty())>
                    <ErrorState
                        title="Поиск не удался"
                        message=failure
                        on_retry=Callback::new(move |()| restart())
                    />
                </Show>

                <Show when=move || people.with(|value| value.is_empty()) && (loading.get() || pending.get())>
                    <SkeletonPeople />
                </Show>

                // Пустота объясняется только после ответа: до него мы ещё
                // ждём, и «никого не нашлось» было бы неправдой.
                <Show when=move || {
                    people.with(|value| value.is_empty())
                        && !loading.get()
                        && !pending.get()
                        && failure.with(|value| value.is_empty())
                }>
                    <EmptyState
                        title="Никого не нашлось"
                        hint="Ищем по логину целиком и по его части. Попробуйте короче \
                              или проверьте раскладку."
                    />
                </Show>

                <ul class="people-list" use:arrive=Signal::derive(move || people.with(|people| !people.is_empty()))>
                    <For
                        each=move || people.get()
                        key=|person| person.id
                        children=move |person| {
                            let id = person.id;
                            view! {
                                <li>
                                    <button
                                        class="person"
                                        type="button"
                                        data-person=id
                                        on:click=move |_| on_open.run(id)
                                    >
                                        <Avatar
                                            name=person.login.clone()
                                            src=person.avatar.clone()
                                            width=96
                                        />
                                        <span class="person-text">
                                            <span class="person-login">
                                                {person.login.clone()}
                                            </span>
                                            // Подпись под логином есть не
                                            // всегда: в этой выдаче статуса
                                            // нет вовсе, и пустое место
                                            // вместо него мы не рисуем.
                                            {person
                                                .status
                                                .clone()
                                                .filter(|text| !text.trim().is_empty())
                                                .map(|text| {
                                                    view! {
                                                        <span class="person-meta">{text}</span>
                                                    }
                                                })}
                                        </span>
                                        {person
                                            .is_online
                                            .then(|| {
                                                view! {
                                                    <span class="person-online">"в сети"</span>
                                                }
                                            })}
                                    </button>
                                </li>
                            }
                        }
                    />
                </ul>

                <crate::components::LoadMore
                    more=Signal::derive(move || has_more.get() && !people.with(|value| value.is_empty()))
                    loading=Signal::derive(move || loading.get() && !people.with(|value| value.is_empty()))
                    on_more=Callback::new(move |()| load(page.get_untracked()))
                />
            </section>
        </Show>
    }
}

/// Веер из трёх постеров франшизы: первый — крупно по центру и поверх,
/// второй и третий — по бокам с наклоном.
///
/// Постеров бывает меньше трёх (или ни одного — тогда буква): боковые
/// просто не рисуются, центральный стоит на месте.
#[component]
fn FranchiseFan(images: Vec<String>, name: String) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let letter = name.chars().next().unwrap_or('?').to_string();
    // Порядок в разметке — порядок слоёв: бока, затем центр поверх них.
    const PLACES: [(usize, &str); 3] = [
        (1, "poster search-fan-poster search-fan-poster--left"),
        (2, "poster search-fan-poster search-fan-poster--right"),
        (0, "poster search-fan-poster search-fan-poster--main"),
    ];
    view! {
        <span class="search-fan" aria-hidden="true">
            {PLACES
                .into_iter()
                .filter_map(|(index, class)| {
                    let image = images.get(index).cloned();
                    // Без постера остаётся только центральная плашка с буквой.
                    if image.is_none() && index != 0 {
                        return None;
                    }
                    let letter = letter.clone();
                    Some(view! {
                        <span class=class>
                            {move || match (proxy.get(), image.clone()) {
                                (Some(base), Some(url)) => {
                                    let src = bridge::image(&Some(base), &url, 160);
                                    view! { <FadeImage src=src /> }.into_any()
                                }
                                _ => {
                                    view! { <span class="poster-letter">{letter.clone()}</span> }
                                        .into_any()
                                }
                            }}
                        </span>
                    })
                })
                .collect_view()}
        </span>
    }
}

/// Подпись строки франшизы: «27 релизов · 2002–2017».
///
/// Годы — когда ядро их узнало; один год на всю франшизу пишется один раз.
fn franchise_facts(count: i64, years: Option<(i32, i32)>) -> String {
    let releases = counted(count, "релиз", "релиза", "релизов");
    match years {
        Some((first, last)) if first == last => format!("{releases} · {first}"),
        Some((first, last)) => format!("{releases} · {first}–{last}"),
        None => releases,
    }
}

/// Ждёт два запроса разом и отдаёт оба ответа.
///
/// Своё, а не `futures::join!`: этого крейта во фронте нет, а нужен он был
/// бы ради одного места. Каждое будущее опрашивается, пока не ответит, и
/// само будит задачу — порядок ответов неважен.
async fn both<A, B>(first: A, second: B) -> (A::Output, B::Output)
where
    A: std::future::Future,
    B: std::future::Future,
{
    use std::task::Poll;
    let mut first = std::pin::pin!(first);
    let mut second = std::pin::pin!(second);
    let (mut left, mut right) = (None, None);
    std::future::poll_fn(move |context| {
        if left.is_none()
            && let Poll::Ready(value) = first.as_mut().poll(context)
        {
            left = Some(value);
        }
        if right.is_none()
            && let Poll::Ready(value) = second.as_mut().poll(context)
        {
            right = Some(value);
        }
        match (left.take(), right.take()) {
            (Some(first), Some(second)) => Poll::Ready((first, second)),
            (first, second) => {
                left = first;
                right = second;
                Poll::Pending
            }
        }
    })
    .await
}

#[cfg(test)]
mod franchise_tests {
    use super::franchise_facts;

    #[test]
    fn facts_name_the_count_and_the_years() {
        assert_eq!(
            franchise_facts(27, Some((2002, 2017))),
            "27 релизов · 2002–2017"
        );
        assert_eq!(franchise_facts(2, Some((2016, 2016))), "2 релиза · 2016");
        assert_eq!(franchise_facts(21, None), "21 релиз");
        // Тире между годами — короткое, без пробелов.
        assert!(franchise_facts(3, Some((1999, 2001))).contains('\u{2013}'));
    }
}
