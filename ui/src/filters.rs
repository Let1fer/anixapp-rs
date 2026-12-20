//! Форма фильтра каталога и полоса применённых условий.
//!
//! Восемнадцать условий — много, поэтому форма двухуровневая (переработка
//! 2026-11-08 после «некрасиво и неудобно»): короткие поля открыты сразу
//! чипами, длинные — строками «название — значение ›», за которыми страница
//! с поиском.
//!
//! Как применяются условия, зависит от места (DESIGN.md, «Панель условий
//! каталога»; ADR-018, правка 2026-11-09): в колонке рядом с выдачей — сразу,
//! в шторке ниже 1200 px — кнопкой «Показать». Колонка применяет черновик
//! сама, без кнопки: частые правки (год с клавиатуры) — с задержкой, а
//! устаревшие ответы отбрасывает поколение запросов вкладки.

use std::sync::Arc;

use leptos::prelude::*;

use crate::bridge::{self, Bucket, Dictionaries, Filter, Range, Voiceover};
use crate::catalog::TabState;
use crate::components::{Segmented, Toasts};
use crate::icon::{Icon, IconSize};

/// Как снять условие: вернуть поле к тому, что задаёт сама вкладка.
type ClearField = Arc<dyn Fn(&mut Filter, &Filter) + Send + Sync>;

/// Применённое условие: подпись для чипа и способ его снять.
#[derive(Clone)]
pub struct ConditionChip {
    pub label: String,
    /// Возвращает поле к тому, что задаёт сама вкладка: у «Аниме» это
    /// «страна — Япония», а не «страна не важна».
    ///
    /// `Arc`, а не `Rc`: сигналы Leptos требуют `Send + Sync` даже там, где
    /// потоков нет и не будет.
    pub clear: ClearField,
}

/// Списки профиля, которые можно исключить из выдачи. Коды — из `BookmarkList`.
const PROFILE_LISTS: [(i32, &str); 5] = [
    (1, "Смотрю"),
    (2, "В планах"),
    (3, "Просмотрено"),
    (4, "Отложено"),
    (5, "Брошено"),
];

/// Сколько озвучек показываем без поиска: их 392, и списком это стена.
const VOICEOVERS_SHOWN: usize = 40;

/// Задержка применения правки с клавиатуры в колонке: год набирают по
/// цифре, и запрос на «2», «20», «201» никому не нужен.
const TYPING_DELAY_MS: u32 = 600;

/// Через сколько применять следующую правку черновика в колонке.
///
/// Ноль — сразу (чип, строка выбора); поле года ставит задержку перед тем,
/// как записать черновик. Контекстом, а не свойством: поле живёт на
/// странице формы, тремя уровнями ниже панели.
#[derive(Clone, Copy)]
struct Pace(StoredValue<u32>);

fn label_for(choices: &[bridge::Choice], code: i32) -> String {
    choices
        .iter()
        .find(|choice| choice.value == code)
        .map(|choice| choice.label.clone())
        .unwrap_or_else(|| code.to_string())
}

fn status_code(status: &str) -> i32 {
    match status {
        "finished" => 1,
        "airing" => 2,
        "announced" => 3,
        _ => 0,
    }
}

fn category_code(category: &str) -> i32 {
    match category {
        "series" => 1,
        "movie" => 2,
        "ova" => 3,
        "special" => 6,
        _ => 0,
    }
}

fn range_label(prefix: &str, range: Range, unit: &str) -> String {
    match (range.from, range.to) {
        (Some(from), Some(to)) => format!("{prefix}: {from}–{to}{unit}"),
        (Some(from), None) => format!("{prefix}: от {from}{unit}"),
        (None, Some(to)) => format!("{prefix}: до {to}{unit}"),
        (None, None) => prefix.to_string(),
    }
}

/// Чипы применённых условий: только то, что добавлено поверх самой вкладки.
///
/// Без этой полосы через минуту непонятно, что показано: условий восемнадцать,
/// а панель может быть закрыта.
pub fn condition_chips(
    filter: &Filter,
    base: &Filter,
    dictionaries: &Dictionaries,
) -> Vec<ConditionChip> {
    let mut chips = Vec::new();
    let mut push = |label: String, clear: ClearField| {
        chips.push(ConditionChip { label, clear });
    };

    if filter.status != base.status
        && let Some(status) = &filter.status
    {
        push(
            label_for(&dictionaries.statuses, status_code(status)),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.status = base.status.clone()),
        );
    }
    if filter.category != base.category
        && let Some(category) = &filter.category
    {
        push(
            label_for(&dictionaries.categories, category_code(category)),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.category = base.category.clone()),
        );
    }
    if filter.country != base.country
        && let Some(country) = &filter.country
    {
        push(
            country.clone(),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.country = base.country.clone()),
        );
    }
    if filter.studio != base.studio
        && let Some(studio) = &filter.studio
    {
        push(
            format!("Студия: {studio}"),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.studio = base.studio.clone()),
        );
    }
    if filter.source != base.source
        && let Some(source) = &filter.source
    {
        push(
            format!("Первоисточник: {source}"),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.source = base.source.clone()),
        );
    }
    if filter.season != base.season
        && let Some(season) = filter.season.filter(|value| *value > 0)
    {
        let label = dictionaries
            .seasons
            .get(season as usize)
            .cloned()
            .unwrap_or_else(|| format!("Сезон {season}"));
        push(
            label,
            Arc::new(|filter: &mut Filter, base: &Filter| filter.season = base.season),
        );
    }
    if filter.start_year != base.start_year || filter.end_year != base.end_year {
        let range = Range {
            from: filter.start_year,
            to: filter.end_year,
        };
        if !range.is_empty() {
            push(
                range_label("Год", range, ""),
                Arc::new(|filter: &mut Filter, base: &Filter| {
                    filter.start_year = base.start_year;
                    filter.end_year = base.end_year;
                }),
            );
        }
    }
    if filter.episodes != base.episodes && !filter.episodes.is_empty() {
        push(
            range_label("Серий", filter.episodes, ""),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.episodes = base.episodes),
        );
    }
    if filter.duration != base.duration && !filter.duration.is_empty() {
        push(
            range_label("Серия", filter.duration, " мин"),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.duration = base.duration),
        );
    }
    for genre in &filter.genres {
        if base.genres.contains(genre) {
            continue;
        }
        let name = genre.clone();
        push(
            genre.clone(),
            Arc::new(move |filter: &mut Filter, _: &Filter| {
                filter.genres.retain(|value| value != &name);
            }),
        );
    }
    for rating in &filter.age_ratings {
        if base.age_ratings.contains(rating) {
            continue;
        }
        let code = *rating;
        let label = dictionaries
            .age_ratings
            .get((code - 1).max(0) as usize)
            .cloned()
            .unwrap_or_else(|| code.to_string());
        push(
            label,
            Arc::new(move |filter: &mut Filter, _: &Filter| {
                filter.age_ratings.retain(|value| *value != code);
            }),
        );
    }
    if filter.types != base.types && !filter.types.is_empty() {
        push(
            format!("Озвучек: {}", filter.types.len()),
            Arc::new(|filter: &mut Filter, base: &Filter| filter.types = base.types.clone()),
        );
    }
    if filter.profile_list_exclusions != base.profile_list_exclusions
        && !filter.profile_list_exclusions.is_empty()
    {
        push(
            format!(
                "Кроме моих списков: {}",
                filter.profile_list_exclusions.len()
            ),
            Arc::new(|filter: &mut Filter, base: &Filter| {
                filter.profile_list_exclusions = base.profile_list_exclusions.clone();
            }),
        );
    }
    chips
}

/// Страница фильтра — длинное поле, вынесенное шагом глубже.
///
/// Сводка показывает короткие поля целиком (статус, категория, сезон,
/// возраст — по одному касанию), а у длинных только строку «название —
/// значение ›»: жанров 78, студий 172, озвучек 392, и стеной чипов они
/// заслоняли всю форму (ревью 2026-11-08). Страница живёт внутри панели,
/// а не отдельным экраном: черновик один на всю форму, и шаг назад
/// обязан вернуть к той же сводке на любой ширине — экраном на телефоне,
/// шторкой на среднем окне и колонкой на широком.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// Порядок выдачи. Не условие отбора: он один на весь каталог и в
    /// черновик фильтра не входит — применяется сразу, как выбран.
    Sort,
    Years,
    Genres,
    Country,
    Studio,
    Source,
    Voiceovers,
    Length,
    Lists,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Sort => "Порядок",
            Page::Years => "Годы",
            Page::Genres => "Жанры",
            Page::Country => "Страна",
            Page::Studio => "Студия",
            Page::Source => "Первоисточник",
            Page::Voiceovers => "Озвучки",
            Page::Length => "Серии и длительность",
            Page::Lists => "Мои списки",
        }
    }

    /// Примета строки в разметке: на неё возвращается фокус после шага назад.
    fn id(self) -> &'static str {
        match self {
            Page::Sort => "sort",
            Page::Years => "years",
            Page::Genres => "genres",
            Page::Country => "country",
            Page::Studio => "studio",
            Page::Source => "source",
            Page::Voiceovers => "voiceovers",
            Page::Length => "length",
            Page::Lists => "lists",
        }
    }

    /// Вернуть поле страницы к тому, что задаёт вкладка («Очистить»).
    fn clear(self, filter: &mut Filter, base: &Filter) {
        match self {
            // Порядок — не поле фильтра; его «Очистить» возвращает панель.
            Page::Sort => {}
            Page::Years => {
                filter.start_year = base.start_year;
                filter.end_year = base.end_year;
            }
            Page::Genres => {
                filter.genres = base.genres.clone();
                filter.genres_mode = base.genres_mode.clone();
            }
            Page::Country => filter.country = base.country.clone(),
            Page::Studio => filter.studio = base.studio.clone(),
            Page::Source => filter.source = base.source.clone(),
            Page::Voiceovers => filter.types = base.types.clone(),
            Page::Length => {
                filter.episodes = base.episodes;
                filter.duration = base.duration;
            }
            Page::Lists => filter.profile_list_exclusions = base.profile_list_exclusions.clone(),
        }
    }
}

/// Список через запятую, не длиннее двух имён: «экшен, фэнтези +2».
pub fn join_short(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 | 2 => names.join(", "),
        n => format!("{}, {} +{}", names[0], names[1], n - 2),
    }
}

/// Значение строки «Годы».
pub fn years_summary(from: Option<i32>, to: Option<i32>) -> Option<String> {
    match (from, to) {
        (Some(from), Some(to)) if from == to => Some(from.to_string()),
        (Some(from), Some(to)) => Some(format!("{from} – {to}")),
        (Some(from), None) => Some(format!("с {from}")),
        (None, Some(to)) => Some(format!("по {to}")),
        (None, None) => None,
    }
}

/// Значение строки «Жанры»: режим влияет на смысл, поэтому он в начале,
/// когда это не «со всеми» (обычный случай).
pub fn genres_summary(genres: &[String], mode: &str) -> Option<String> {
    if genres.is_empty() {
        return None;
    }
    let names = join_short(genres);
    Some(match mode {
        "any" => format!("любой: {names}"),
        "exclude" => format!("без: {names}"),
        _ => names,
    })
}

/// Подсказка под режимом жанров: что именно попадёт в выдачу.
fn genres_hint(mode: &str) -> &'static str {
    match mode {
        "any" => "Релизы, где есть хотя бы один из выбранных жанров.",
        "exclude" => "Релизы без выбранных жанров — например, без гарема.",
        _ => "Релизы, где есть все выбранные жанры сразу.",
    }
}

/// Сколько жанров «со всеми» ещё дают выдачу: дальше пересечение почти
/// всегда пусто. Порог — из оригинала, где об этом предупреждают.
const GENRES_ALL_LIMIT: usize = 4;

/// Начиная с какой длины список выбора получает поле поиска.
const SEARCH_FROM: usize = 12;

/// Готовые диапазоны лет: десятилетия и «последние два года».
fn year_presets(last: i32) -> Vec<(String, Option<i32>, Option<i32>)> {
    let last = if last > 0 { last } else { 2026 };
    let decade = last - last.rem_euclid(10);
    let mut presets = vec![("Последние 2 года".to_string(), Some(last - 1), Some(last))];
    for start in [decade, decade - 10, decade - 20, decade - 30] {
        presets.push((format!("{start}-е"), Some(start), Some(start + 9)));
    }
    presets.push((format!("Раньше {}", decade - 30), None, Some(decade - 31)));
    presets
}

/// Подпись диапазона из справочника, если он там есть.
fn bucket_label(options: &[Bucket], range: Range, prefix: &str, unit: &str) -> String {
    options
        .iter()
        .find(|bucket| bucket.from == range.from && bucket.to == range.to)
        .map(|bucket| format!("{prefix} {}", bucket.label.to_lowercase()))
        .unwrap_or_else(|| range_label(prefix, range, unit))
}

/// Панель фильтров.
///
/// Правит копию условий, а не сами условия. В шторке (`live = false`)
/// копию применяет «Показать»; в колонке широкого окна (`live = true`) —
/// сама панель, по каждой правке. «Сбросить» в обоих случаях сбрасывает и
/// применённое.
#[component]
pub fn FilterPanel(
    state: TabState,
    dictionaries: RwSignal<Dictionaries>,
    voiceovers: RwSignal<Vec<Voiceover>>,
    /// Колонка рядом с выдачей: условия применяются сразу.
    #[prop(optional)]
    live: bool,
    /// Порядок выдачи каталога — первая строка условий. Общий на все
    /// вкладки, поэтому приходит сигналом каталога, а не полем черновика.
    sort: RwSignal<i32>,
    /// Выбран другой порядок: каталог запоминает его и перезапрашивает.
    on_sort: Callback<i32>,
    on_apply: Callback<()>,
    /// Условия сброшены и уже применены: выдачу надо перезапросить, но
    /// форму не закрывать — человек, скорее всего, начнёт заново.
    on_reset: Callback<()>,
    /// Список вкладок изменился: «Моя вкладка» появилась или переписалась.
    on_tabs_changed: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    let draft = RwSignal::new(state.filter.get_untracked());
    // Сигнал, а не копия: у «Моей вкладки» базовые условия переписывает
    // сохранение, а состояние вкладки при этом остаётся тем же.
    let base = state.base;
    let saving = RwSignal::new(false);
    let page = RwSignal::new(None::<Page>);
    let panel = NodeRef::<leptos::html::Aside>::new();
    // Прокрутка сводки до шага на страницу: возвращаемся туда же.
    let summary_scroll = StoredValue::new((0, 0));

    // Применённые условия поменялись снаружи — чип над выдачей сняли.
    // Черновик идёт за ними: иначе «Показать» вернуло бы снятое. Только
    // при разнице: в колонке применённое и есть черновик, и лишняя запись
    // перерисовала бы форму под рукой — вместе с фокусом.
    {
        let applied = state.filter;
        Effect::new(move |_| {
            let value = applied.get();
            if draft.get_untracked() != value {
                draft.set(value);
            }
        });
    }

    // Колонка: правка черновика и есть применение. Чип — сразу, ввод года
    // — когда человек перестал печатать (`Pace`). Гонки ответов здесь не
    // решаются: каждое применение начинает новое поколение запросов
    // вкладки, и ответ прежнего отбрасывается (`TabState::load`).
    let pace = Pace(StoredValue::new(0));
    provide_context(pace);
    if live {
        let applied = state.filter;
        let timer =
            StoredValue::new_local(None::<(i32, wasm_bindgen::closure::Closure<dyn FnMut()>)>);
        let cancel = move || {
            timer.update_value(|slot| {
                if let Some((handle, _)) = slot.take()
                    && let Some(window) = web_sys::window()
                {
                    window.clear_timeout_with_handle(handle);
                }
            });
        };
        let commit = move || {
            let (Some(next), Some(now)) = (draft.try_get_untracked(), applied.try_get_untracked())
            else {
                return;
            };
            if next != now {
                applied.set(next);
                on_apply.run(());
            }
        };
        Effect::new(move |_| {
            let wanted = draft.get();
            // Снимаем прежний таймер **до** того, как уронить его замыкание
            // (CLAUDE.md, «Замыкание, отданное в `setTimeout`…»).
            cancel();
            if applied.get_untracked() == wanted {
                return;
            }
            let delay = pace.0.get_value();
            pace.0.set_value(0);
            let window = web_sys::window();
            let Some(window) = window.filter(|_| delay > 0) else {
                commit();
                return;
            };
            let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(commit);
            if let Ok(handle) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                wasm_bindgen::JsCast::unchecked_ref(closure.as_ref()),
                delay as i32,
            ) {
                timer.set_value(Some((handle, closure)));
            }
        });
        on_cleanup(cancel);
    }

    // Справочник озвучек — единственный по сети (392 записи). Тянем при
    // первом открытии панели и держим до конца сессии.
    Effect::new(move |_| {
        if !voiceovers.with(|value| value.is_empty()) {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(loaded) = bridge::voiceover_types().await {
                // Панель могла закрыться вместе с сигналом, пока шёл ответ.
                let _ = voiceovers.try_set(loaded);
            }
        });
    });

    let apply = {
        let state = state.clone();
        move || {
            state.filter.set(draft.get_untracked());
            on_apply.run(());
        }
    };
    let reset = {
        let state = state.clone();
        move || {
            let base = base.get_untracked();
            draft.set(base.clone());
            // Сброс без применения оставлял выдачу прежней, и человек
            // закрывал форму с ощущением, что ничего не сработало.
            if state.filter.get_untracked() != base {
                state.filter.set(base);
                on_reset.run(());
            }
        }
    };
    let pristine = {
        let applied = state.filter;
        Signal::derive(move || {
            base.with(|base| draft.with(|draft| draft == base) && applied.with(|now| now == base))
        })
    };

    // Где прокручивается форма: и в колонке, и в шторке — только своё тело
    // панели. Экран не трогаем: в колонке под ним выдача, и шаг на
    // страницу формы не имеет права увезти её наверх.
    let scrollers = move || -> Vec<web_sys::Element> {
        let Some(panel) = panel.get_untracked() else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if let Ok(Some(body)) = panel.query_selector(".filters-body") {
            found.push(body);
        }
        found
    };

    let open_page = move |next: Page| {
        let scrolled = scrollers();
        summary_scroll.set_value((
            scrolled.first().map(|el| el.scroll_top()).unwrap_or(0),
            scrolled.get(1).map(|el| el.scroll_top()).unwrap_or(0),
        ));
        page.set(Some(next));
        queue_microtask(move || {
            for element in scrollers() {
                element.set_scroll_top(0);
            }
            focus_in(panel, ".filters-page-back");
        });
    };
    let close_page = move || {
        let Some(previous) = page.get_untracked() else {
            return;
        };
        page.set(None);
        queue_microtask(move || {
            let (body, screen) = summary_scroll.get_value();
            let scrolled = scrollers();
            if let Some(element) = scrolled.first() {
                element.set_scroll_top(body);
            }
            if let Some(element) = scrolled.get(1) {
                element.set_scroll_top(screen);
            }
            focus_in(
                panel,
                &format!(".filter-row[data-page=\"{}\"]", previous.id()),
            );
        });
    };

    let toasts = expect_context::<Toasts>();
    let save_as_tab = {
        let state = state.clone();
        move || {
            saving.set(true);
            let name = format!("Моё: {}", state.label.get_untracked());
            let filter = draft.get_untracked();
            leptos::task::spawn_local(async move {
                // Имя берём у вкладки-источника: переименовать её можно
                // потом, кнопкой «⋯» на самой вкладке.
                match bridge::set_my_tab(Some(name.clone()), Some(filter)).await {
                    // Действие и ответ называются одинаково: «Сохранить как
                    // мою вкладку» → «Вкладка сохранена» (`success-feedback`).
                    Ok(()) => toasts.show(format!("Вкладка «{name}» сохранена в каталоге"), None),
                    Err(error) => toasts.show(
                        format!(
                            "Вкладку не сохранить: {}. Попробуйте ещё раз.",
                            error.message
                        ),
                        None,
                    ),
                }
                let _ = saving.try_set(false);
                // `try_run`: панель могли закрыть, пока шёл ответ, а колбэк
                // живёт у её владельца.
                on_tabs_changed.try_run(());
            });
        }
    };

    // Escape на странице — шаг к сводке, а не выход из формы. В шторке
    // (`<dialog>`) его же ловит `cancel` в каталоге, через ту же кнопку.
    let on_key = move |event: web_sys::KeyboardEvent| {
        if event.key() == "Escape" && page.with_untracked(|value| value.is_some()) {
            event.prevent_default();
            event.stop_propagation();
            close_page();
        }
    };

    let summary = move || {
        view! {
            <Summary
                draft=draft
                dictionaries=dictionaries
                voiceovers=voiceovers
                sort=sort
                on_open=Callback::new(open_page)
            />
            // Второстепенное — в конце формы, а не в панели действий
            // (`primary-action`, `progressive-disclosure`): меняет не
            // выдачу, а полосу вкладок каталога.
            // Отдельной карточкой под условиями (DESIGN.md версии 2, «Фильтр»).
            <div class="filters-save">
                <button
                    class="filters-save-row"
                    type="button"
                    disabled=move || saving.get()
                    on:click=move |_| save_as_tab()
                >
                    <Icon name="plus" size=IconSize::Lg />
                    <span class="filters-save-text">
                        <span class="filters-save-title">"Сохранить как мою вкладку"</span>
                        <span class="filters-save-note">"Эти условия станут вкладкой каталога"</span>
                    </span>
                </button>
            </div>
        }
    };

    view! {
        <aside
            class="filters"
            class:filters--page=move || page.with(|value| value.is_some())
            class:filters--live=live
            data-apply=if live { "live" } else { "button" }
            aria-label="Фильтр каталога"
            node_ref=panel
            on:keydown=on_key
        >
            <header class="filters-head">
                {move || match page.get() {
                    None => {
                        view! {
                            <h2 class="section-title">"Фильтр"</h2>
                            <button
                                class="btn btn--ghost filters-close"
                                type="button"
                                aria-label="Закрыть фильтр"
                                on:click=move |_| on_close.run(())
                            >
                                <Icon name="x" size=IconSize::Lg />
                            </button>
                        }
                            .into_any()
                    }
                    Some(current) => {
                        view! {
                            // `data-back-step`: системная «назад» на
                            // Android нажимает эту кнопку раньше, чем
                            // снимает экран (`main.rs`, `close_overlay`).
                            <button
                                class="btn btn--ghost filters-page-back"
                                type="button"
                                data-back-step=""
                                aria-label="Назад к фильтру"
                                on:click=move |_| close_page()
                            >
                                <Icon name="arrow-left" size=IconSize::Lg />
                            </button>
                            <h2 class="section-title filters-page-title">{current.title()}</h2>
                        }
                            .into_any()
                    }
                }}
            </header>

            <div class="filters-body">
                {move || match page.get() {
                    None => summary().into_any(),
                    Some(current) => {
                        view! {
                            <PageBody
                                page=current
                                draft=draft
                                dictionaries=dictionaries
                                voiceovers=voiceovers
                                sort=sort
                                on_sort=on_sort
                            />
                        }
                            .into_any()
                    }
                }}
            </div>

            <footer class="filters-foot">
                {move || match page.get() {
                    // Подвал шторки — «Сбросить» (ghost) и «Показать»
                    // (primary); в колонке показывать нечего, условия уже
                    // применены, и остаётся одно «Сбросить».
                    None => {
                        view! {
                            <button
                                class="btn btn--ghost filters-reset"
                                type="button"
                                disabled=move || pristine.get()
                                on:click=move |_| reset()
                            >
                                "Сбросить"
                            </button>
                            {(!live).then(move || {
                                view! {
                                    <button
                                        class="btn btn--primary btn--lg filters-apply"
                                        type="button"
                                        on:click=move |_| apply()
                                    >
                                        "Показать"
                                    </button>
                                }
                            })}
                        }
                            .into_any()
                    }
                    Some(current) => {
                        // У порядка пустого значения нет: «очистить» его
                        // нельзя, можно вернуть порядок по умолчанию — так
                        // кнопка и названа, и выключена, когда он уже стоит.
                        // В живой колонке (от 1200) сброс страницы зовётся
                        // как на главной — «Сбросить».
                        let by_default = current == Page::Sort;
                        view! {
                            <button
                                class="btn btn--ghost filters-reset"
                                type="button"
                                disabled=move || by_default && sort.get() == 0
                                on:click=move |_| {
                                    if current == Page::Sort {
                                        // Порядок по умолчанию — по дате
                                        // обновления, сначала новые.
                                        if sort.get_untracked() != 0 {
                                            on_sort.run(0);
                                        }
                                    } else {
                                        let base = base.get_untracked();
                                        draft.update(|filter| current.clear(filter, &base))
                                    }
                                }
                            >
                                {if by_default {
                                    "По умолчанию"
                                } else if live {
                                    "Сбросить"
                                } else {
                                    "Очистить"
                                }}
                            </button>
                            // В живой колонке выбор применяется по щелчку —
                            // подтверждать нечего, со страницы уводит стрелка
                            // её заголовка: «Готово» там обещало бы шаг,
                            // которого нет. Порядок применяется сразу и в
                            // шторке, поэтому там «Готово» — тональная кнопка
                            // закрытия страницы, а не главное действие.
                            {(!live).then(move || {
                                view! {
                                    <button
                                        class=if by_default {
                                            "btn btn--secondary filters-done"
                                        } else {
                                            "btn btn--primary btn--lg filters-done"
                                        }
                                        type="button"
                                        on:click=move |_| close_page()
                                    >
                                        "Готово"
                                    </button>
                                }
                            })}
                        }
                            .into_any()
                    }
                }}
            </footer>
        </aside>
    }
}

/// Фокус на элемент внутри панели — после смены страницы.
///
/// Только если фокус уже был в панели или на `body` (его уронила
/// исчезнувшая кнопка): перехватывать его у поля поиска шапки незачем.
fn focus_in(panel: NodeRef<leptos::html::Aside>, selector: &str) {
    use wasm_bindgen::JsCast;
    let Some(panel) = panel.get_untracked() else {
        return;
    };
    let document = web_sys::window().and_then(|window| window.document());
    let active = document
        .as_ref()
        .and_then(|document| document.active_element());
    let inside = match &active {
        Some(element) => {
            panel.contains(Some(element)) || element.tag_name().eq_ignore_ascii_case("body")
        }
        None => true,
    };
    if !inside {
        return;
    }
    if let Ok(Some(target)) = panel.query_selector(selector)
        && let Ok(target) = target.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = target.focus();
    }
}

/// Сводка: короткие поля целиком, длинные — строками.
#[component]
fn Summary(
    draft: RwSignal<Filter>,
    dictionaries: RwSignal<Dictionaries>,
    voiceovers: RwSignal<Vec<Voiceover>>,
    sort: RwSignal<i32>,
    on_open: Callback<Page>,
) -> impl IntoView {
    // «Неважно» в коротких полях нет: невыбранное не подсвечиваем, а
    // повторное касание снимает выбор (ревью 2026-11-08: подсвечено было
    // отсутствие условия, и заданное на этом фоне терялось).
    let single = |current: Option<String>| current.into_iter().collect::<Vec<_>>();

    let row_value = move |page: Page| -> Signal<Option<String>> {
        Signal::derive(move || {
            let filter = draft.get();
            match page {
                // У порядка своя строка (`SortRow`): значение есть всегда.
                Page::Sort => None,
                Page::Years => years_summary(filter.start_year, filter.end_year),
                Page::Genres => genres_summary(&filter.genres, &filter.genres_mode),
                Page::Country => filter.country.clone(),
                Page::Studio => filter.studio.clone(),
                Page::Source => filter.source.clone(),
                Page::Voiceovers => {
                    if filter.types.is_empty() {
                        return None;
                    }
                    let known = voiceovers.get();
                    let names: Vec<String> = filter
                        .types
                        .iter()
                        .map(|id| {
                            known
                                .iter()
                                .find(|voiceover| voiceover.id == *id)
                                .map(|voiceover| voiceover.name.clone())
                                .unwrap_or_else(|| format!("№{id}"))
                        })
                        .collect();
                    Some(join_short(&names))
                }
                Page::Length => {
                    let dictionaries = dictionaries.get();
                    let mut parts = Vec::new();
                    if !filter.episodes.is_empty() {
                        parts.push(bucket_label(
                            &dictionaries.episodes,
                            filter.episodes,
                            "серий",
                            "",
                        ));
                    }
                    if !filter.duration.is_empty() {
                        parts.push(bucket_label(
                            &dictionaries.duration,
                            filter.duration,
                            "серия",
                            " мин",
                        ));
                    }
                    (!parts.is_empty()).then(|| parts.join(", "))
                }
                Page::Lists => {
                    let names: Vec<String> = PROFILE_LISTS
                        .iter()
                        .filter(|(code, _)| filter.profile_list_exclusions.contains(code))
                        .map(|(_, label)| format!("«{label}»"))
                        .collect();
                    (!names.is_empty()).then(|| format!("без {}", join_short(&names)))
                }
            }
        })
    };
    let row_count = move |page: Page| -> Signal<usize> {
        Signal::derive(move || {
            let filter = draft.get();
            match page {
                Page::Genres => filter.genres.len(),
                Page::Voiceovers => filter.types.len(),
                _ => 0,
            }
        })
    };
    let row = move |page: Page, empty: &'static str| {
        view! {
            <FilterRow
                page=page
                value=row_value(page)
                count=row_count(page)
                empty=empty
                on_open=on_open
            />
        }
    };

    view! {
        <div class="filter-group">
            <ShortField label="Статус">
                <Chips
                    label="Статус выхода"
                    items=Signal::derive(|| {
                        [("finished", "Вышел"), ("airing", "Выходит"), ("announced", "Анонс")]
                            .map(|(id, label)| (id.to_string(), label.to_string()))
                            .to_vec()
                    })
                    selected=Signal::derive(move || single(draft.get().status))
                    on_toggle=Callback::new(move |id: String| {
                        draft
                            .update(|filter| {
                                filter.status = (filter.status.as_deref() != Some(id.as_str()))
                                    .then_some(id);
                            })
                    })
                />
            </ShortField>
            <ShortField label="Категория">
                <Chips
                    label="Вид произведения"
                    items=Signal::derive(|| {
                        [
                            ("series", "Сериал"),
                            ("movie", "Фильм"),
                            ("ova", "OVA"),
                            ("special", "Спешл"),
                        ]
                            .map(|(id, label)| (id.to_string(), label.to_string()))
                            .to_vec()
                    })
                    selected=Signal::derive(move || single(draft.get().category))
                    on_toggle=Callback::new(move |id: String| {
                        draft
                            .update(|filter| {
                                filter.category = (filter.category.as_deref() != Some(id.as_str()))
                                    .then_some(id);
                            })
                    })
                />
            </ShortField>
            <ShortField label="Сезон">
                <Chips
                    label="Сезон"
                    // Нулевой элемент справочника — «любой»: его роль
                    // играет отсутствие выбора.
                    items=Signal::derive(move || {
                        dictionaries
                            .get()
                            .seasons
                            .into_iter()
                            .enumerate()
                            .skip(1)
                            .map(|(index, name)| (index.to_string(), name))
                            .collect::<Vec<_>>()
                    })
                    selected=Signal::derive(move || {
                        draft.get().season.filter(|code| *code > 0).map(|code| code.to_string())
                            .into_iter()
                            .collect::<Vec<_>>()
                    })
                    on_toggle=Callback::new(move |id: String| {
                        let code = id.parse::<i32>().unwrap_or(0);
                        draft
                            .update(|filter| {
                                filter.season = (filter.season != Some(code) && code > 0)
                                    .then_some(code);
                            })
                    })
                />
            </ShortField>
            <ShortField label="Возраст">
                <Chips
                    label="Возрастной рейтинг"
                    // Код рейтинга — индекс в справочнике плюс один.
                    items=Signal::derive(move || {
                        dictionaries
                            .get()
                            .age_ratings
                            .into_iter()
                            .enumerate()
                            .map(|(index, name)| ((index + 1).to_string(), name))
                            .collect::<Vec<_>>()
                    })
                    selected=Signal::derive(move || {
                        draft.get().age_ratings.iter().map(|code| code.to_string()).collect()
                    })
                    on_toggle=Callback::new(move |id: String| {
                        if let Ok(code) = id.parse::<i32>() {
                            draft.update(|filter| toggle_code(&mut filter.age_ratings, code));
                        }
                    })
                />
            </ShortField>
        </div>

        <div class="filter-rows">
            <SortRow sort=sort dictionaries=dictionaries on_open=on_open />
            {row(Page::Years, "Любые")}
            {row(Page::Genres, "Любые")}
            {row(Page::Country, "Любая")}
            {row(Page::Studio, "Любая")}
            {row(Page::Source, "Любой")}
            {row(Page::Voiceovers, "Любые")}
            {row(Page::Length, "Любые")}
            {row(Page::Lists, "Не исключать")}
        </div>
    }
}

/// Подпись порядка выдачи для строки фильтра: измерение, а при обратном
/// направлении — подпись словаря целиком («По году, сначала старые»).
fn sort_summary(code: i32, sorts: &[bridge::Choice]) -> String {
    let label = sorts
        .iter()
        .find(|choice| choice.value == code)
        .map(|choice| choice.label.as_str())
        .unwrap_or("");
    if label.is_empty() {
        return "По умолчанию".to_string();
    }
    if code >= 4 {
        label.to_string()
    } else {
        crate::catalog::measure_of(label).to_string()
    }
}

/// Первая строка условий: «Порядок — По дате обновления ›» (DESIGN.md,
/// «Вкладки и фильтр»). Та же разметка, что у `FilterRow`; отдельно — потому
/// что значение есть всегда, а «заданным» оно выглядит только когда порядок
/// не тот, что по умолчанию.
#[component]
fn SortRow(
    sort: RwSignal<i32>,
    dictionaries: RwSignal<Dictionaries>,
    on_open: Callback<Page>,
) -> impl IntoView {
    let value =
        Signal::derive(move || dictionaries.with(|dict| sort_summary(sort.get(), &dict.sorts)));
    view! {
        <button
            class="filter-row"
            type="button"
            data-page=Page::Sort.id()
            aria-label=move || format!("Порядок: {}", value.get())
            on:click=move |_| on_open.run(Page::Sort)
        >
            <span class="filter-row-title">"Порядок"</span>
            <span class="filter-row-value" class:filter-row-value--set=move || sort.get() != 0>
                {move || value.get()}
            </span>
            <span class="filter-row-mark" aria-hidden="true">
                <Icon name="caret-right" size=IconSize::Lg />
            </span>
        </button>
    }
}

/// Страница «Порядок»: четыре измерения и два направления. Выбор
/// применяется сразу — и в колонке, и в шторке: порядок не входит в
/// черновик условий, он общий на весь каталог.
#[component]
fn SortPage(
    sort: RwSignal<i32>,
    dictionaries: RwSignal<Dictionaries>,
    on_sort: Callback<i32>,
) -> impl IntoView {
    let measures = Signal::derive(move || {
        dictionaries.with(|dict| {
            dict.sorts
                .iter()
                .filter(|choice| (0..4).contains(&choice.value))
                .map(|choice| {
                    (
                        choice.value,
                        crate::catalog::measure_of(&choice.label).to_string(),
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    // Направление — словами словаря ядра («Сначала новые»), если они есть.
    let side = move |up: bool| {
        let code = sort.get().rem_euclid(4) + if up { 4 } else { 0 };
        let found = dictionaries.with(|dict| {
            dict.sorts
                .iter()
                .find(|choice| choice.value == code)
                .map(|choice| crate::catalog::direction_of(&choice.label).to_string())
                .unwrap_or_default()
        });
        if found.is_empty() {
            if up {
                "По возрастанию"
            } else {
                "По убыванию"
            }
            .to_string()
        } else {
            crate::catalog::upper_first(&found)
        }
    };
    let direction = move |up: bool| {
        view! {
            <button
                class="filter-option"
                class:filter-option--on=move || (sort.get() >= 4) == up
                type="button"
                data-sort-direction=if up { "up" } else { "down" }
                aria-pressed=move || if (sort.get() >= 4) == up { "true" } else { "false" }
                on:click=move |_| {
                    let code = sort.get_untracked().rem_euclid(4) + if up { 4 } else { 0 };
                    if code != sort.get_untracked() {
                        on_sort.run(code);
                    }
                }
            >
                <span class="filter-option-label">{move || side(up)}</span>
                <span class="filter-option-mark" aria-hidden="true">
                    <Show when=move || (sort.get() >= 4) == up>
                        <Icon name="check" size=IconSize::Md />
                    </Show>
                </span>
            </button>
        }
    };
    view! {
        <div class="filter-group">
            <div class="filter-options" role="group" aria-label="Порядок выдачи" data-sort-measures="">
                <For
                    each=move || measures.get()
                    key=|(code, _)| *code
                    children=move |(code, label)| {
                        view! {
                            <OptionRow
                                label=label
                                on=Signal::derive(move || sort.get().rem_euclid(4) == code)
                                on_click=Callback::new(move |()| {
                                    // Направление сохраняется: человек выбрал,
                                    // по чему сортировать, а не в какую сторону.
                                    let next = code + if sort.get_untracked() >= 4 { 4 } else { 0 };
                                    if next != sort.get_untracked() {
                                        on_sort.run(next);
                                    }
                                })
                            />
                        }
                    }
                />
            </div>
        </div>
        <div class="filter-group">
            <div class="filter-options" role="group" aria-label="Направление" data-sort-directions="">
                {direction(false)}
                {direction(true)}
            </div>
        </div>
    }
}

/// Короткое поле сводки: подпись и чипы под ней.
#[component]
fn ShortField(#[prop(into)] label: String, children: Children) -> impl IntoView {
    view! {
        <div class="filter-field">
            <span class="filter-field-label" aria-hidden="true">{label}</span>
            {children()}
        </div>
    }
}

/// Строка-сводка длинного поля: «Жанры (3) — экшен, фэнтези +1 ›».
#[component]
fn FilterRow(
    page: Page,
    value: Signal<Option<String>>,
    count: Signal<usize>,
    empty: &'static str,
    on_open: Callback<Page>,
) -> impl IntoView {
    let title = page.title();
    view! {
        <button
            class="filter-row"
            type="button"
            data-page=page.id()
            // Имя строки несёт значение: диктор читает «Жанры: экшен,
            // фэнтези», а не голое «Жанры» (ревью доступности).
            aria-label=move || {
                format!("{title}: {}", value.get().unwrap_or_else(|| empty.to_string()))
            }
            on:click=move |_| on_open.run(page)
        >
            <span class="filter-row-title">
                {title}
                <Show when=move || { count.get() > 0 }>
                    <span class="filter-row-count">{move || count.get()}</span>
                </Show>
            </span>
            <span class="filter-row-value" class:filter-row-value--set=move || value.with(|value| value.is_some())>
                {move || value.get().unwrap_or_else(|| empty.to_string())}
            </span>
            <span class="filter-row-mark" aria-hidden="true">
                <Icon name="caret-right" size=IconSize::Lg />
            </span>
        </button>
    }
}

/// Чипы выбора: один вид на все короткие поля.
///
/// `aria-pressed` у каждого — и у одиночного выбора тоже: повторное
/// касание снимает выбор, а радиокнопку снять нельзя.
#[component]
fn Chips(
    #[prop(into)] label: String,
    items: Signal<Vec<(String, String)>>,
    selected: Signal<Vec<String>>,
    on_toggle: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="filter-chips" role="group" aria-label=label>
            <For
                each=move || items.get()
                key=|(id, label)| format!("{id}\u{1f}{label}")
                children=move |(id, label)| {
                    let is_on = {
                        let id = id.clone();
                        Signal::derive(move || selected.get().contains(&id))
                    };
                    view! {
                        <button
                            class="chip chip--button filter-chip"
                            class:chip--selected=move || is_on.get()
                            type="button"
                            aria-pressed=move || if is_on.get() { "true" } else { "false" }
                            on:click=move |_| on_toggle.run(id.clone())
                        >
                            // Выбранный чип — с галочкой слева (DESIGN.md, «Чип»).
                            <Show when=move || is_on.get()>
                                <Icon name="check" size=IconSize::Md />
                            </Show>
                            {label}
                        </button>
                    }
                }
            />
        </div>
    }
}

/// Содержимое страницы.
#[component]
fn PageBody(
    page: Page,
    draft: RwSignal<Filter>,
    dictionaries: RwSignal<Dictionaries>,
    voiceovers: RwSignal<Vec<Voiceover>>,
    sort: RwSignal<i32>,
    on_sort: Callback<i32>,
) -> impl IntoView {
    match page {
        Page::Sort => {
            view! { <SortPage sort=sort dictionaries=dictionaries on_sort=on_sort /> }.into_any()
        }
        Page::Years => view! { <YearsPage draft=draft dictionaries=dictionaries /> }.into_any(),
        Page::Genres => view! { <GenresPage draft=draft dictionaries=dictionaries /> }.into_any(),
        Page::Country => view! {
            <OptionList
                label="Страна"
                search="Найти страну"
                any="Любая"
                options=Signal::derive(move || dictionaries.with(|dict| dict.countries.clone()))
                value=Signal::derive(move || draft.get().country)
                on_pick=Callback::new(move |value| draft.update(|filter| filter.country = value))
            />
        }
        .into_any(),
        Page::Studio => view! {
            <OptionList
                label="Студия"
                search="Найти студию"
                any="Любая"
                options=Signal::derive(move || dictionaries.with(|dict| dict.studios.clone()))
                value=Signal::derive(move || draft.get().studio)
                on_pick=Callback::new(move |value| draft.update(|filter| filter.studio = value))
            />
        }
        .into_any(),
        Page::Source => view! {
            <OptionList
                label="Первоисточник"
                search="Найти первоисточник"
                any="Любой"
                options=Signal::derive(move || dictionaries.with(|dict| dict.sources.clone()))
                value=Signal::derive(move || draft.get().source)
                on_pick=Callback::new(move |value| draft.update(|filter| filter.source = value))
            />
        }
        .into_any(),
        Page::Voiceovers => {
            view! { <VoiceoverPage voiceovers=voiceovers draft=draft /> }.into_any()
        }
        Page::Length => view! {
            <div class="filter-group">
                <ShortField label="Число серий">
                    <Chips
                        label="Число серий"
                        items=Signal::derive(move || dictionaries.with(|dict| bucket_items(&dict.episodes)))
                        selected=Signal::derive(move || range_key(draft.get().episodes))
                        on_toggle=Callback::new(move |id: String| {
                            let range = parse_range(&id);
                            draft
                                .update(|filter| {
                                    filter.episodes = if filter.episodes == range {
                                        Range::default()
                                    } else {
                                        range
                                    };
                                })
                        })
                    />
                </ShortField>
                <ShortField label="Длительность серии">
                    <Chips
                        label="Длительность серии"
                        items=Signal::derive(move || dictionaries.with(|dict| bucket_items(&dict.duration)))
                        selected=Signal::derive(move || range_key(draft.get().duration))
                        on_toggle=Callback::new(move |id: String| {
                            let range = parse_range(&id);
                            draft
                                .update(|filter| {
                                    filter.duration = if filter.duration == range {
                                        Range::default()
                                    } else {
                                        range
                                    };
                                })
                        })
                    />
                </ShortField>
            </div>
        }
        .into_any(),
        Page::Lists => view! {
            <div class="filter-group">
                <p class="filter-hint">
                    "Убрать из выдачи то, что уже лежит в ваших списках."
                </p>
                <Chips
                    label="Исключить списки"
                    items=Signal::derive(|| {
                        PROFILE_LISTS
                            .iter()
                            .map(|(code, label)| (code.to_string(), label.to_string()))
                            .collect::<Vec<_>>()
                    })
                    selected=Signal::derive(move || {
                        draft
                            .get()
                            .profile_list_exclusions
                            .iter()
                            .map(|code| code.to_string())
                            .collect()
                    })
                    on_toggle=Callback::new(move |id: String| {
                        if let Ok(code) = id.parse::<i32>() {
                            draft
                                .update(|filter| {
                                    toggle_code(&mut filter.profile_list_exclusions, code)
                                });
                        }
                    })
                />
            </div>
        }
        .into_any(),
    }
}

/// Диапазон ключом для чипа: «13:25», «:30», «100:».
fn range_key_of(range: Range) -> String {
    format!(
        "{}:{}",
        range.from.map(|v| v.to_string()).unwrap_or_default(),
        range.to.map(|v| v.to_string()).unwrap_or_default()
    )
}

fn range_key(range: Range) -> Vec<String> {
    if range.is_empty() {
        Vec::new()
    } else {
        vec![range_key_of(range)]
    }
}

fn parse_range(key: &str) -> Range {
    let (from, to) = key.split_once(':').unwrap_or((key, ""));
    Range {
        from: from.parse().ok(),
        to: to.parse().ok(),
    }
}

fn bucket_items(options: &[Bucket]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|bucket| {
            (
                range_key_of(Range {
                    from: bucket.from,
                    to: bucket.to,
                }),
                bucket.label.clone(),
            )
        })
        .collect()
}

/// Годы: два поля и готовые диапазоны.
#[component]
fn YearsPage(draft: RwSignal<Filter>, dictionaries: RwSignal<Dictionaries>) -> impl IntoView {
    let pace = expect_context::<Pace>();
    let presets = Signal::derive(move || year_presets(dictionaries.with(|dict| dict.years.1)));
    view! {
        <div class="filter-group">
            <div class="filter-years">
                <label class="filter-year">
                    <span class="filter-field-label">"От"</span>
                    <input
                        class="input input--year"
                        type="number"
                        inputmode="numeric"
                        placeholder="любой"
                        prop:value=move || {
                            draft.get().start_year.map(|y| y.to_string()).unwrap_or_default()
                        }
                        on:input=move |event| {
                            if let Some(value) = typed_year(&event) {
                                pace.0.set_value(TYPING_DELAY_MS);
                                draft.update(|filter| filter.start_year = value);
                            }
                        }
                        on:change=move |event| {
                            let value = event_number(&event);
                            draft.update(|filter| filter.start_year = value);
                        }
                    />
                </label>
                <label class="filter-year">
                    <span class="filter-field-label">"До"</span>
                    <input
                        class="input input--year"
                        type="number"
                        inputmode="numeric"
                        placeholder="любой"
                        prop:value=move || {
                            draft.get().end_year.map(|y| y.to_string()).unwrap_or_default()
                        }
                        on:input=move |event| {
                            if let Some(value) = typed_year(&event) {
                                pace.0.set_value(TYPING_DELAY_MS);
                                draft.update(|filter| filter.end_year = value);
                            }
                        }
                        on:change=move |event| {
                            let value = event_number(&event);
                            draft.update(|filter| filter.end_year = value);
                        }
                    />
                </label>
            </div>
            <ShortField label="Быстрый выбор">
                <Chips
                    label="Готовые диапазоны лет"
                    items=Signal::derive(move || {
                        presets
                            .get()
                            .into_iter()
                            .map(|(label, from, to)| {
                                (range_key_of(Range { from, to }), label)
                            })
                            .collect::<Vec<_>>()
                    })
                    selected=Signal::derive(move || {
                        let filter = draft.get();
                        range_key(Range {
                            from: filter.start_year,
                            to: filter.end_year,
                        })
                    })
                    on_toggle=Callback::new(move |id: String| {
                        let range = parse_range(&id);
                        draft
                            .update(|filter| {
                                let same = filter.start_year == range.from
                                    && filter.end_year == range.to;
                                filter.start_year = if same { None } else { range.from };
                                filter.end_year = if same { None } else { range.to };
                            })
                    })
                />
            </ShortField>
        </div>
    }
}

/// Жанры: режим с подсказкой, поиск, выбранное сверху.
#[component]
fn GenresPage(draft: RwSignal<Filter>, dictionaries: RwSignal<Dictionaries>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let mode = Signal::derive(move || {
        let mode = draft.get().genres_mode;
        if mode.is_empty() {
            "all".to_string()
        } else {
            mode
        }
    });
    let matches = move |names: Vec<String>| -> Vec<(String, String)> {
        let needle = query.get().trim().to_lowercase();
        names
            .into_iter()
            .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle))
            .map(|name| (name.clone(), name))
            .collect()
    };
    let selected = Signal::derive(move || draft.get().genres);
    let toggle_genre = Callback::new(move |value: String| {
        draft.update(|filter| toggle(&mut filter.genres, value))
    });
    let group = move |title: &'static str, pick: fn(&Dictionaries) -> Vec<String>| {
        let items = Signal::derive(move || dictionaries.with(|dict| matches(pick(dict))));
        view! {
            <Show when=move || !items.with(|value| value.is_empty())>
                <ShortField label=title>
                    <Chips label=title items=items selected=selected on_toggle=toggle_genre />
                </ShortField>
            </Show>
        }
    };

    view! {
        <div class="filter-group">
            <Segmented
                items=Signal::derive(|| {
                    [("all", "Со всеми"), ("any", "С любым"), ("exclude", "Без них")]
                        .map(|(id, label)| (id.to_string(), label.to_string()))
                        .to_vec()
                })
                active=mode
                on_select=Callback::new(move |id: String| {
                    draft.update(|filter| filter.genres_mode = id)
                })
                label="Как сопоставлять жанры"
            />
            <p class="filter-hint" aria-live="polite">{move || genres_hint(&mode.get())}</p>
            <Show when=move || {
                mode.get() == "all" && draft.get().genres.len() > GENRES_ALL_LIMIT
            }>
                <p class="filter-warning" role="status">
                    "Чем больше жанров «со всеми», тем меньше выдача — она может оказаться пустой."
                </p>
            </Show>
            <SearchBox label="Найти жанр" query=query />
            <Show when=move || !draft.get().genres.is_empty()>
                <ShortField label="Выбрано">
                    <Chips
                        label="Выбранные жанры"
                        items=Signal::derive(move || {
                            draft.get().genres.into_iter().map(|name| (name.clone(), name)).collect()
                        })
                        selected=selected
                        on_toggle=toggle_genre
                    />
                </ShortField>
            </Show>
            {group("Жанр", |d| d.genres.clone())}
            {group("Аудитория", |d| d.audiences.clone())}
            {group("Тематика", |d| d.themes.clone())}
        </div>
    }
}

/// Поле поиска по списку выбора.
#[component]
fn SearchBox(#[prop(into)] label: String, query: RwSignal<String>) -> impl IntoView {
    view! {
        <input
            class="input filter-search"
            type="search"
            placeholder=format!("{label}…")
            aria-label=label
            prop:value=move || query.get()
            on:input=move |event| query.set(event_value(&event))
        />
    }
}

/// Один вариант из длинного справочника: строки с галочкой.
///
/// Списком, а не родным `<select>`: тот на каждой платформе свой, а в
/// Android WebView открывается системным окном без поиска.
#[component]
fn OptionList(
    #[prop(into)] label: String,
    /// Подпись поля поиска: «Найти студию».
    search: &'static str,
    any: &'static str,
    options: Signal<Vec<String>>,
    value: Signal<Option<String>>,
    on_pick: Callback<Option<String>>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let shown = Signal::derive(move || {
        let needle = query.get().trim().to_lowercase();
        options
            .get()
            .into_iter()
            .filter(|name| needle.is_empty() || name.to_lowercase().contains(&needle))
            .collect::<Vec<_>>()
    });
    view! {
        <div class="filter-group">
            <Show when=move || { options.with(|value| value.len()) >= SEARCH_FROM }>
                <SearchBox label=search query=query />
            </Show>
            <div class="filter-options" role="group" aria-label=label>
                <Show when=move || query.get().trim().is_empty()>
                    <OptionRow
                        label=any.to_string()
                        on=Signal::derive(move || value.with(|value| value.is_none()))
                        on_click=Callback::new(move |()| on_pick.run(None))
                    />
                </Show>
                <For
                    each=move || shown.get()
                    key=|name| name.clone()
                    children=move |name| {
                        let on = {
                            let name = name.clone();
                            Signal::derive(move || value.get().as_deref() == Some(name.as_str()))
                        };
                        let pick = name.clone();
                        view! {
                            <OptionRow
                                label=name
                                on=on
                                on_click=Callback::new(move |()| on_pick.run(Some(pick.clone())))
                            />
                        }
                    }
                />
                <Show when=move || shown.with(|value| value.is_empty()) && !options.with(|value| value.is_empty())>
                    <p class="muted">"Ничего не нашлось — проверьте написание."</p>
                </Show>
                <Show when=move || options.with(|value| value.is_empty())>
                    <p class="muted" role="status">"Загружаем справочник…"</p>
                </Show>
            </div>
        </div>
    }
}

/// Строка выбора с галочкой справа.
#[component]
pub(crate) fn OptionRow(label: String, on: Signal<bool>, on_click: Callback<()>) -> impl IntoView {
    view! {
        <button
            class="filter-option"
            class:filter-option--on=move || on.get()
            type="button"
            aria-pressed=move || if on.get() { "true" } else { "false" }
            on:click=move |_| on_click.run(())
        >
            <span class="filter-option-label">{label}</span>
            <span class="filter-option-mark" aria-hidden="true">
                <Show when=move || on.get()>
                    <Icon name="check" size=IconSize::Md />
                </Show>
            </span>
        </button>
    }
}

/// Озвучки: 392 записи — поиск и выбранные сверху.
#[component]
fn VoiceoverPage(voiceovers: RwSignal<Vec<Voiceover>>, draft: RwSignal<Filter>) -> impl IntoView {
    let query = RwSignal::new(String::new());

    let shown = Signal::derive(move || {
        let needle = query.get().trim().to_lowercase();
        let chosen = draft.get().types;
        let all = voiceovers.get();
        // Выбранные всегда на виду: иначе снять условие можно только поиском.
        let mut result: Vec<Voiceover> = all
            .iter()
            .filter(|voiceover| chosen.contains(&voiceover.id))
            .cloned()
            .collect();
        result.extend(
            all.iter()
                .filter(|voiceover| !chosen.contains(&voiceover.id))
                .filter(|voiceover| {
                    needle.is_empty() || voiceover.name.to_lowercase().contains(&needle)
                })
                .take(VOICEOVERS_SHOWN)
                .cloned(),
        );
        result
    });

    view! {
        <div class="filter-group">
            <SearchBox label="Найти озвучку" query=query />
            <div class="filter-options" role="group" aria-label="Озвучки">
                <For
                    each=move || shown.get()
                    key=|voiceover| voiceover.id
                    children=move |voiceover| {
                        let id = voiceover.id;
                        view! {
                            <OptionRow
                                label=voiceover.name.clone()
                                on=Signal::derive(move || draft.get().types.contains(&id))
                                on_click=Callback::new(move |()| {
                                    draft
                                        .update(|filter| {
                                            match filter.types.iter().position(|value| *value == id) {
                                                Some(index) => {
                                                    filter.types.remove(index);
                                                }
                                                None => filter.types.push(id),
                                            }
                                        })
                                })
                            />
                        }
                    }
                />
            </div>
            <Show when=move || voiceovers.with(|value| value.is_empty())>
                <p class="muted" role="status">"Загружаем справочник…"</p>
            </Show>
            <Show when=move || {
                let total = voiceovers.with(|value| value.len());
                total > VOICEOVERS_SHOWN && query.get().trim().is_empty()
            }>
                <p class="muted">
                    {move || {
                        format!(
                            "Показаны {VOICEOVERS_SHOWN} из {}. Остальные — поиском выше.",
                            voiceovers.with(|value| value.len()),
                        )
                    }}
                </p>
            </Show>
        </div>
    }
}

fn toggle(values: &mut Vec<String>, value: String) {
    match values.iter().position(|item| item == &value) {
        Some(index) => {
            values.remove(index);
        }
        None => values.push(value),
    }
}

fn toggle_code(values: &mut Vec<i32>, code: i32) {
    match values.iter().position(|item| *item == code) {
        Some(index) => {
            values.remove(index);
        }
        None => values.push(code),
    }
}

fn event_value(event: &web_sys::Event) -> String {
    use wasm_bindgen::JsCast;
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|input| input.value())
        .unwrap_or_default()
}

/// Год по мере набора: готовый — четыре цифры — или пустое поле.
///
/// `None` — «ещё печатают»: «20» годом не считаем и черновик не трогаем,
/// иначе колонка успела бы спросить выдачу за двадцатый год. Набранное
/// не до конца дождётся `change` (уход из поля, Enter).
fn typed_year(event: &web_sys::Event) -> Option<Option<i32>> {
    year_of(&event_value(event))
}

fn year_of(text: &str) -> Option<Option<i32>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
        return text.parse().ok().map(Some);
    }
    None
}

fn event_number(event: &web_sys::Event) -> Option<i32> {
    event_value(event).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn short_join_keeps_two_names() {
        assert_eq!(join_short(&names(&[])), "");
        assert_eq!(join_short(&names(&["экшен"])), "экшен");
        assert_eq!(join_short(&names(&["экшен", "фэнтези"])), "экшен, фэнтези");
        assert_eq!(
            join_short(&names(&["экшен", "фэнтези", "драма", "спорт"])),
            "экшен, фэнтези +2"
        );
    }

    #[test]
    fn years_read_as_range() {
        assert_eq!(years_summary(None, None), None);
        assert_eq!(
            years_summary(Some(2015), Some(2024)).as_deref(),
            Some("2015 – 2024")
        );
        assert_eq!(
            years_summary(Some(2020), Some(2020)).as_deref(),
            Some("2020")
        );
        assert_eq!(years_summary(Some(2015), None).as_deref(), Some("с 2015"));
        assert_eq!(years_summary(None, Some(1999)).as_deref(), Some("по 1999"));
    }

    #[test]
    fn genres_name_the_mode() {
        let genres = names(&["гарем"]);
        assert_eq!(genres_summary(&[], "exclude"), None);
        assert_eq!(genres_summary(&genres, "").as_deref(), Some("гарем"));
        assert_eq!(genres_summary(&genres, "all").as_deref(), Some("гарем"));
        assert_eq!(
            genres_summary(&genres, "any").as_deref(),
            Some("любой: гарем")
        );
        assert_eq!(
            genres_summary(&genres, "exclude").as_deref(),
            Some("без: гарем")
        );
    }

    #[test]
    fn year_presets_follow_the_last_year() {
        let presets = year_presets(2026);
        assert_eq!(
            presets[0],
            ("Последние 2 года".to_string(), Some(2025), Some(2026))
        );
        assert_eq!(presets[1], ("2020-е".to_string(), Some(2020), Some(2029)));
        assert_eq!(presets[4], ("1990-е".to_string(), Some(1990), Some(1999)));
        assert_eq!(presets[5], ("Раньше 1990".to_string(), None, Some(1989)));
    }

    #[test]
    fn range_keys_round_trip() {
        for range in [
            Range {
                from: Some(13),
                to: Some(25),
            },
            Range {
                from: None,
                to: Some(30),
            },
            Range {
                from: Some(100),
                to: None,
            },
        ] {
            assert_eq!(parse_range(&range_key_of(range)), range);
        }
        assert!(range_key(Range::default()).is_empty());
    }

    #[test]
    fn typed_year_waits_for_four_digits() {
        assert_eq!(year_of(""), Some(None));
        assert_eq!(year_of("2"), None);
        assert_eq!(year_of("201"), None);
        assert_eq!(year_of("2015"), Some(Some(2015)));
        assert_eq!(year_of("20150"), None);
    }
}
