//! Экран «Популярное»: четыре вкладки поверх `POST /filter` с `sort = 3`.
//!
//! В оригинале это `fragment_top_tabs` — свой экран с заголовком
//! `title_popular` и полосой из четырёх вкладок (`TopFragment`): Онгоинги,
//! Завершённые, Фильмы, OVA. Открывается он поверх стека, из плитки
//! супер-меню «Обзора», а не переключает раздел — так же сделано и у нас
//! (`Screen::Popular`).
//!
//! Условия вкладок приходят из ядра (`popular_tabs`), а не зашиты здесь:
//! «у OVA `category_id` равен трём» и «у онгоингов серии ограничены
//! сверху» — знание про API, и живёт оно в одном месте (ADR-002).
//!
//! Экран вложенный: «назад» уничтожает его вместе со всеми сигналами, а
//! начатые запросы продолжают идти. Поэтому каждая запись после `await` —
//! только `try_set` (CLAUDE.md), и чтение в `load` тоже осторожное: его
//! зовёт эффект прокрутки.

use leptos::prelude::*;

use crate::bridge::{self, CatalogTab, Release};
use crate::components::{EmptyState, ErrorState, ReleaseCard, ReleaseGrid, SkeletonGrid, TabStrip};
use crate::nav::{self, Nav};
use crate::screen::ScrollMetrics;
use crate::shell::Commands;

/// Запас предзагрузки — две высоты экрана, как в каталоге и на полке.
const PREFETCH_SCREENS: f64 = 2.0;

/// Состояние одной вкладки: своя выдача, своя страница, своя ошибка.
///
/// Вкладки живут все сразу, показана одна: пересоздавать их нельзя — при
/// возврате на вкладку якорь прокрутки нужен уже в момент показа, а заново
/// отрисованного содержимого в этот момент ещё нет.
#[derive(Clone)]
struct TabState {
    tab: CatalogTab,
    releases: RwSignal<Vec<Release>>,
    page: RwSignal<i64>,
    has_more: RwSignal<bool>,
    loading: RwSignal<bool>,
    failure: RwSignal<String>,
    /// Просили ли первую страницу. Без этого повторный показ вкладки
    /// запрашивал бы её заново.
    requested: RwSignal<bool>,
    /// Номер поколения ответов: перезагрузка делает летящие запросы
    /// устаревшими — их страницу нельзя дописывать в новую выдачу (порядок
    /// переворачивался, а следующая догрузка приносила те же релизы снова).
    generation: StoredValue<u32>,
}

impl TabState {
    fn new(tab: CatalogTab) -> Self {
        Self {
            tab,
            releases: RwSignal::new(Vec::new()),
            page: RwSignal::new(0),
            has_more: RwSignal::new(true),
            loading: RwSignal::new(false),
            failure: RwSignal::new(String::new()),
            requested: RwSignal::new(false),
            generation: StoredValue::new(0),
        }
    }

    /// Запрашивает следующую страницу.
    fn load(&self) {
        // Читаем через `try_`: `load` зовут эффекты прокрутки, а экран мог
        // уйти «назад» вместе со своими сигналами.
        let (Some(busy), Some(more), Some(asked)) = (
            self.loading.try_get_untracked(),
            self.has_more.try_get_untracked(),
            self.requested.try_get_untracked(),
        ) else {
            return;
        };
        if busy || (!more && asked) {
            return;
        }
        let _ = self.requested.try_set(true);
        let _ = self.loading.try_set(true);
        let _ = self.failure.try_set(String::new());

        let next = self.page.get_untracked();
        let filter = self.tab.filter.clone();
        let generation = self.generation.get_value();
        let state = self.clone();
        leptos::task::spawn_local(async move {
            let answer = bridge::filter_releases(&filter, next).await;
            // Пока ответ шёл, выдачу начали заново — или экран ушёл.
            if state.generation.try_get_value() != Some(generation) {
                return;
            }
            match answer {
                Ok(result) => {
                    // Дописываем вниз и не подменяем показанное: в WebKit
                    // нет scroll anchoring.
                    let _ = state
                        .releases
                        .try_update(|list| list.extend(result.content));
                    let _ = state.has_more.try_set(result.has_more);
                    let _ = state.page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = state.failure.try_set(error.human());
                }
            }
            let _ = state.loading.try_set(false);
        });
    }

    /// Начинает выдачу заново — «Повторить» и обновление жестом.
    fn reload(&self) {
        let _ = self.generation.try_update_value(|value| *value += 1);
        let _ = self.releases.try_set(Vec::new());
        let _ = self.page.try_set(0);
        let _ = self.has_more.try_set(true);
        let _ = self.loading.try_set(false);
        let _ = self.failure.try_set(String::new());
        let _ = self.requested.try_set(false);
        self.load();
    }
}

/// Ключ, под которым хранится прокрутка вкладки.
///
/// Вкладки живут внутри одного экрана, поэтому позиция каждой снимается тем
/// же механизмом, что и позиция экрана, — просто под своим ключом. Номер
/// экземпляра в ключ не нужен: у экрана «Популярное» свой ключ в стеке, а
/// эти лежат рядом с ним.
fn scroll_key(tab: &str) -> String {
    format!("popular:{tab}")
}

#[component]
pub fn PopularScreen() -> impl IntoView {
    let tabs = RwSignal::new(Vec::<TabState>::new());
    let active = RwSignal::new(String::new());
    let failure = RwSignal::new(String::new());

    let load_tabs = move || {
        leptos::task::spawn_local(async move {
            match bridge::popular_tabs().await {
                Ok(loaded) => {
                    let first = loaded.first().map(|tab| tab.id.clone()).unwrap_or_default();
                    let states: Vec<TabState> = loaded.into_iter().map(TabState::new).collect();
                    let _ = tabs.try_set(states);
                    // Выбираем первую только если ещё ничего не выбрано:
                    // список постоянный, но повторный заход не должен
                    // сбрасывать вкладку.
                    if active.try_get_untracked().is_some_and(|id| id.is_empty()) {
                        let _ = active.try_set(first);
                    }
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
        });
    };

    // Один раз на жизнь экрана: вкладки постоянные, перезапрашивать нечего.
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load_tabs();
        }
    });

    let current = move || {
        let id = active.get();
        tabs.with(|list| list.iter().find(|state| state.tab.id == id).cloned())
    };

    // Первая страница показанной вкладки. Соседние не трогаем: четыре
    // запроса на открытие экрана — это три лишних.
    Effect::new(move |_| {
        if let Some(state) = current()
            && !state.requested.get()
        {
            state.load();
        }
    });

    // Обновление жестом и `⌘R` перезапрашивают показанную вкладку.
    {
        let reload = move || {
            if let Some(state) = current() {
                state.reload();
            } else {
                load_tabs();
            }
        };
        expect_context::<Commands>().on_refresh(reload);
    }

    // Догрузка по прокрутке самого экрана: считаем расстояние до конца,
    // а не факт видимости маркера.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && let Some(state) = current()
                // Упавшую страницу прокрутка не повторяет — только кнопка.
                && state.failure.with_untracked(String::is_empty)
            {
                state.load();
            }
        });
    }

    // Возврат позиции вкладки — микрозадачей после обновления разметки, а не
    // `requestAnimationFrame`: кадры не идут, пока окно перекрыто, а
    // самопроверка гоняет приложение именно так.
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
        active.set(id);
    };

    view! {
        <div class="stack popular">
            <TabStrip
                label="Разделы «Популярного»"
                active=active
                count=Signal::derive(move || tabs.with(|value| value.len()))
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
                        view! {
                            <button
                                class="tab"
                                role="tab"
                                type="button"
                                aria-selected=move || if selected.get() { "true" } else { "false" }
                                tabindex=move || if selected.get() { "0" } else { "-1" }
                                on:click=move |_| select(pick.clone())
                            >
                                {state.tab.label.clone()}
                            </button>
                        }
                    }
                />
            </TabStrip>

            // Не загрузился сам список вкладок: сети нет вовсе. Выдачу
            // при этом не показать ничем, поэтому кнопка здесь, а не в панели.
            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    message=failure
                    on_retry=Callback::new(move |()| load_tabs())
                />
            </Show>

            // Панели всех вкладок смонтированы разом, показана одна:
            // якорь прокрутки нужен уже в момент возврата на вкладку.
            <For
                each=move || tabs.get()
                key=|state| state.tab.id.clone()
                children=move |state| {
                    let id = state.tab.id.clone();
                    let shown = Signal::derive(move || active.get() == id);
                    view! {
                        <div class="popular-panel" hidden=move || !shown.get()>
                            <Results state=state />
                        </div>
                    }
                }
            />
        </div>
    }
}

/// Выдача одной вкладки: ошибка, скелетон, сетка, догрузка, конец.
///
/// Четыре состояния списка из DESIGN.md — каждое обязано быть на экране
/// с выдачей, и «Повторить» здесь не тупик, а выход.
#[component]
fn Results(state: TabState) -> impl IntoView {
    let nav = expect_context::<Nav>();

    let releases = state.releases;
    let loading = state.loading;
    let failure = state.failure;
    let has_more = state.has_more;
    // Просили ли уже первую страницу. Без этого пустое состояние успевает
    // мигнуть до запроса: эффект, который его начинает, отрабатывает уже
    // после первой отрисовки.
    let requested = state.requested;
    let subtitle = state.tab.subtitle.clone();
    // Через `StoredValue`: обработчики внутри `Show` обязаны быть `Fn`,
    // а замыкание, забирающее состояние с собой, — только `FnOnce`.
    let state = StoredValue::new(state);
    let load = move || state.with_value(TabState::load);

    view! {
        <p class="popular-note">{subtitle}</p>

        <Show when=move || !failure.with(|value| value.is_empty())>
            <ErrorState message=failure on_retry=Callback::new(move |()| load()) />
        </Show>

        <Show when=move || releases.with(|value| value.is_empty()) && loading.get()>
            <SkeletonGrid />
        </Show>

        // Условий, которые можно снять, здесь нет: вкладку задаёт сам
        // раздел. Поэтому пустота объясняется, а не предлагает сброс.
        <Show when=move || {
            requested.get() && releases.with(|value| value.is_empty()) && !loading.get()
                && failure.with(|value| value.is_empty())
        }>
            <EmptyState
                title="Ничего не нашлось"
                hint="В этой вкладке сейчас пусто. Попробуйте соседнюю — \
                      «Популярное» считает сервер, и раздел мог опустеть."
            />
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


        // Догрузка идёт по прокрутке, но кнопка нужна: колесо на
        // «Популярном» докрутить до конца можно не всегда — например,
        // когда экран открыт узким окном и выдача едва длиннее его.
        <crate::components::LoadMore
            more=Signal::derive(move || has_more.get() && !releases.with(|value| value.is_empty()))
            loading=Signal::derive(move || loading.get() && !releases.with(|value| value.is_empty()))
            on_more=Callback::new(move |()| load())
        />

        <Show when=move || !has_more.get() && !releases.with(|value| value.is_empty())>
            <p class="muted">"Это конец выдачи."</p>
        </Show>
    }
}
