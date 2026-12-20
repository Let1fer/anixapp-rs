//! Блоки страницы релиза, которым нужны свои данные: франшиза, рекомендации,
//! комментарии и коллекции.
//!
//! Вынесены из `release.rs` не ради красоты: у каждого блока своя загрузка,
//! своё «показать все» и своё пустое состояние, и вместе с экраном они не
//! помещаются в голову.
//!
//! Все четыре блока живут по одному правилу: **пусто — блока нет**. Данные
//! приезжают вместе с релизом (`related_releases`, `recommended_releases`)
//! или отдельным запросом при первом показе; запись в сигнал после `await` —
//! только через `try_set`, экран мог уйти вместе со своими сигналами.

use leptos::prelude::*;

use crate::components::FadeImage;
use crate::components::Rail;

use crate::action_sheet::{Gesture, release_actions};
use crate::bridge::{self, Collection, Comment, ProxyBase, Release, ReleaseScreenData};
use crate::components::{
    Avatar, EmptyState, ErrorState, MenuButton, MenuItem, Micro, ReleaseCard, SectionHeader,
    Toasts, arrive_on_mount, counted, grouped, plural, skeleton,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{Discussion, Nav};
use crate::screen::ScrollMetrics;

/// Сколько комментариев показывать на самой странице релиза. Три — как в
/// оригинале: блок обязан поместиться между рекомендациями и подвалом.
const PREVIEW_COMMENTS: usize = 3;

/// За сколько экранов до конца просим следующую страницу. То же число, что
/// в каталоге и коллекциях: меньше — видно догрузку, больше — лишние запросы.
const PREFETCH_SCREENS: f64 = 1.5;

/// Порядок комментариев: коды моста и подписи меню оригинала
/// (`comments_sort`).
const ORDERS: [(&str, &str); 3] = [
    ("popular", "Сначала популярные"),
    ("newest", "Сначала новые"),
    ("oldest", "Сначала старые"),
];

// ── время и подписи ───────────────────────────────────────────────────────

/// Григорианская дата из числа дней эпохи.
///
/// Алгоритм Говарда Хиннанта (`civil_from_days`): целочисленный, без таблиц
/// и без високосных исключений. Берём его, а не `js_sys::Date`, потому что
/// правило обязано проверяться обычным `#[test]` — в тестах вебвью нет.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Месяц в родительном падеже: «12 сентября», а не «12 сентябрь».
fn month_of(month: u32) -> &'static str {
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
    MONTHS
        .get((month.max(1) as usize) - 1)
        .copied()
        .unwrap_or("")
}

/// Когда это было, по-русски и относительно «сейчас».
///
/// Ближнее время считается человеческими словами, дальнее — датой: «3 дня
/// назад» полезнее «9 сентября», а «9 марта 2019» полезнее «1283 дня назад».
/// Граница — неделя, как в оригинале (`DateUtils.getRelativeTimeSpanString`).
///
/// Год дописывается только у чужого года: «12 сентября» в этом году и
/// «12 сентября 2019» в прошлом.
pub fn ago(timestamp: i64, now: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    let seconds = now - timestamp;
    if seconds < 60 {
        return "только что".into();
    }
    if seconds < 3600 {
        return format!(
            "{} назад",
            counted(seconds / 60, "минуту", "минуты", "минут")
        );
    }
    let days = now.div_euclid(86_400) - timestamp.div_euclid(86_400);
    if days <= 0 {
        return format!("{} назад", counted(seconds / 3600, "час", "часа", "часов"));
    }
    match days {
        1 => "вчера".into(),
        2 => "позавчера".into(),
        3..=6 => format!("{} назад", counted(days, "день", "дня", "дней")),
        _ => {
            let (year, month, day) = civil(timestamp.div_euclid(86_400));
            let (now_year, _, _) = civil(now.div_euclid(86_400));
            if year == now_year {
                format!("{day} {}", month_of(month))
            } else {
                format!("{day} {} {year}", month_of(month))
            }
        }
    }
}

/// «каждую пятницу» — день выхода в винительном падеже.
///
/// Ключи те же, что у расписания (`monday`…`sunday`): их кладёт ядро,
/// переводя число 1..7 из ответа. Падеж считаем здесь: в ядре подписи нет,
/// а «каждый пятница» — не русский язык.
pub fn every_weekday(key: &str) -> Option<&'static str> {
    Some(match key {
        "monday" => "каждый понедельник",
        "tuesday" => "каждый вторник",
        "wednesday" => "каждую среду",
        "thursday" => "каждый четверг",
        "friday" => "каждую пятницу",
        "saturday" => "каждую субботу",
        "sunday" => "каждое воскресенье",
        _ => return None,
    })
}

/// «Четверг» — день выхода в именительном падеже для строки показателей.
pub fn weekday_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "monday" => "Понедельник",
        "tuesday" => "Вторник",
        "wednesday" => "Среда",
        "thursday" => "Четверг",
        "friday" => "Пятница",
        "saturday" => "Суббота",
        "sunday" => "Воскресенье",
        _ => return None,
    })
}

/// Качество бейджем, как в оригинале: не «1080p», а «FHD».
///
/// Ядро отдаёт подпись разрешением (`1080p`, `1440p`, `2160p`) — она честнее,
/// но в строке озвучки рядом с числом серий четыре знака занимают вдвое
/// больше места, чем нужно. Незнакомое значение показываем как есть.
pub fn quality_badge(quality: &str) -> String {
    match quality {
        "1080p" => "FHD".into(),
        "1440p" => "QHD".into(),
        "2160p" => "4K".into(),
        other => other.to_uppercase(),
    }
}

/// Текущее время в секундах эпохи. Вне вебвью его нет — тогда ноль, и
/// относительные даты становятся абсолютными.
pub fn now() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

// ── связанные релизы ──────────────────────────────────────────────────────

/// Сколько строк показывает шкала на странице релиза: текущая часть и две
/// соседние. Столько же отдаёт превью в ответе релиза.
const FRANCHISE_ROWS: usize = 3;

/// «Все 27 частей» — подпись последней строки шкалы.
///
/// Слово склоняется по числу: у оригинала стоит «Все 27 части»
/// (`target/v11-design/screens.md`) — та самая ошибка, ради которой правило
/// вынесено и проверяется.
pub fn all_parts(count: i64) -> String {
    format!(
        "Все {} {}",
        grouped(count),
        plural(count, "часть", "части", "частей")
    )
}

/// Хватает ли превью из ответа релиза, чтобы показать текущую часть с
/// соседями, не спрашивая ядро.
///
/// Превью — всегда **первые три** части франшизы, а не соседи открытого
/// релиза (замер по кассете: у десятой части «Наруто» в нём части 1–3).
/// Оно и есть нужное окно, когда франшиза в нём целиком или когда открытый
/// релиз стоит в нём первым или вторым; в остальных случаях окно —
/// «предыдущая, текущая, следующая» — знает только список франшизы.
fn preview_is_window(preview: &[i64], here: i64, total: i64) -> bool {
    total <= preview.len() as i64 || preview.iter().take(2).any(|id| *id == here)
}

/// Чем линия шкалы занята в строке.
///
/// Линия идёт через строки насквозь; у краёв группы она либо кончается на
/// узле, либо растворяется — туда, где части есть, но не показаны.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    /// Единственная строка: узел без линии.
    Alone,
    /// Первая часть франшизы: линия начинается от узла.
    First,
    /// Первая показанная, но выше есть части: линия растворяется вверх.
    Up,
    /// Строка между соседями: линия насквозь.
    Through,
    /// Последняя строка без «Все N частей»: линия кончается на узле.
    Last,
    /// Последняя показанная под растворяющимся верхом — и вверх, и до узла.
    UpLast,
}

impl Node {
    /// Вид узла строки `index` из `len` показанных. `above` — выше первой
    /// показанной есть части; `below` — под последней стоит строка
    /// «Все N частей» (или продолжение списка), и линия уходит в неё.
    fn of(index: usize, len: usize, above: bool, below: bool) -> Self {
        let first = index == 0;
        let last = index + 1 == len;
        match (first, last, above, below) {
            (true, true, false, false) => Node::Alone,
            (true, true, true, false) => Node::UpLast,
            (true, _, true, _) => Node::Up,
            (true, _, false, _) => Node::First,
            (false, true, _, false) => Node::Last,
            _ => Node::Through,
        }
    }

    /// Имя для каскада и самопроверки (`data-node`).
    fn name(self) -> &'static str {
        match self {
            Node::Alone => "alone",
            Node::First => "first",
            Node::Up => "up",
            Node::Through => "through",
            Node::Last => "last",
            Node::UpLast => "up-last",
        }
    }
}

/// Франшиза шкалой с узлами (`docs/ux/V11.md`, № 1): текущая часть и её
/// соседи строками одной группы, слева — линия с узлами, текущий узел —
/// кольцо с точкой и метка «Вы здесь».
///
/// Превью приезжает вместе с релизом (`related_releases`), но это всегда
/// первые три части франшизы. Когда открытый релиз среди них не первый и не
/// второй, окно «предыдущая, текущая, следующая» спрашиваем у ядра
/// (`franchise_window`) — по **идентификатору франшизы** (`release.related.id`),
/// а не релиза: у них одно пространство номеров, и подстановка не того тихо
/// отдаёт чужую франшизу (`docs/API.md`).
///
/// Полный список — отдельный экран ([`FranchiseScreen`]): последняя строка
/// группы «Все N частей» ведёт на него. Частей три и меньше — строки нет,
/// и линия кончается на последнем узле.
#[component]
pub fn Related(data: RwSignal<ReleaseScreenData>, release_id: i64) -> impl IntoView {
    let nav = expect_context::<Nav>();

    // Запомненными значениями, а не `data.get()`: `data` будит каждая
    // отметка прогресса, и производный сигнал клонировал бы весь ответ и
    // заново сверял строки раз в несколько секунд просмотра.
    let franchise = Memo::new(move |_| {
        data.with(|data| {
            data.release
                .as_ref()
                .and_then(|release| release.related.clone())
                .filter(|franchise| franchise.is_real())
        })
    });

    // Превью: первые части франшизы из ответа релиза. `None` в списке —
    // обратная ссылка Jackson, которую нечем было раскрыть; такие записи
    // просто пропускаем.
    let preview = Memo::new(move |_| {
        data.with(|data| {
            data.release
                .as_ref()
                .map(|release| {
                    release
                        .related_releases
                        .iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let total = Memo::new(move |_| {
        data.with(|data| {
            data.release
                .as_ref()
                .map(|release| release.related_count)
                .unwrap_or_default()
        })
    });
    // Сам релиз строкой среди соседей: карточка без списков, которые
    // тянутся за полным ответом, — и без клона всего ответа.
    let here = Memo::new(move |_| data.with(|data| data.release.clone()));

    // Окно от ядра — когда превью им не является. Пока оно едет, на месте
    // строк стоит заготовка той же высоты: превью показало бы первые три
    // части, а через мгновение сменилось бы соседями текущей.
    let window = RwSignal::new(None::<bridge::FranchiseWindow>);
    let asked = StoredValue::new(false);
    let settled = RwSignal::new(false);
    let needs_window = Memo::new(move |_| {
        franchise.with(|value| value.is_some())
            && total.get() > 1
            && !preview.with(|list| {
                let ids = list.iter().map(|release| release.id).collect::<Vec<_>>();
                preview_is_window(&ids, release_id, total.get())
            })
    });
    Effect::new(move |_| {
        if !needs_window.get() || asked.get_value() {
            return;
        }
        let Some(id) = franchise.get_untracked().map(|franchise| franchise.id) else {
            return;
        };
        asked.set_value(true);
        leptos::task::spawn_local(async move {
            // Не ответило или релиза в списке нет — остаётся превью: начало
            // франшизы без «Вы здесь» честнее пустого места.
            if let Ok(answer) = bridge::franchise_window(id, release_id).await
                && answer.found
            {
                let _ = window.try_set(Some(answer));
            }
            let _ = settled.try_set(true);
        });
    });
    // Ждём с первого же кадра, а не с эффекта: иначе превью успело бы
    // мелькнуть до заготовки.
    let waiting = Memo::new(move |_| needs_window.get() && !settled.get());

    // Строки и место первой из них во франшизе.
    let rows = Memo::new(move |_| {
        if let Some(window) = window.get() {
            return (window.releases, window.start);
        }
        let mut list = preview.get();
        list.truncate(FRANCHISE_ROWS);
        // Франшиза целиком в превью, а открытого релиза в ней нет — такое
        // отдаёт сервер у только что привязанных частей. Дописываем сами:
        // без строки «Вы здесь» шкала не объясняет, где ты в истории.
        // (Когда окно спрашивали и не получили, место релиза неизвестно —
        // тогда не дописываем: «Вы здесь» первой строкой было бы неправдой.)
        if !needs_window.get()
            && !list.iter().any(|release| release.id == release_id)
            && let Some(here) = here.get()
        {
            list.insert(0, here);
        }
        let mut seen = Vec::new();
        list.retain(|release| {
            let fresh = !seen.contains(&release.id);
            seen.push(release.id);
            fresh
        });
        (list, 0)
    });
    let all_count = Memo::new(move |_| {
        let known = window.with(|window| window.as_ref().map(|window| window.total));
        known.unwrap_or_default().max(total.get())
    });
    // «Все N частей» — когда показано не всё.
    let has_more = Memo::new(move |_| all_count.get() > rows.with(|(list, _)| list.len()) as i64);

    let open_all = move || {
        let Some(franchise) = franchise.get_untracked() else {
            return;
        };
        nav.open_franchise(
            franchise.id,
            franchise.name_ru.unwrap_or_default(),
            all_count.get_untracked(),
            Some(release_id),
        );
    };

    view! {
        // Франшиза из одного релиза — не франшиза: строка «Вы здесь» сама
        // по себе ничего не сообщает.
        <Show when=move || { franchise.with(|value| value.is_some()) && total.get() > 1 }>
            <section class="related">
                {move || {
                    let name = franchise
                        .get()
                        .and_then(|franchise| franchise.name_ru)
                        .unwrap_or_default();
                    view! { <SectionHeader title="Связанные релизы" subtitle=name /> }
                }}
                <Show
                    when=move || !waiting.get()
                    fallback=|| view! { <RelatedSkeleton rows=FRANCHISE_ROWS all=true /> }
                >
                    <div class="related-list" use:arrive_on_mount>
                        {move || {
                            let (list, start) = rows.get();
                            let len = list.len();
                            let more = has_more.get();
                            list.into_iter()
                                .enumerate()
                                .map(|(index, release)| {
                                    let open_this = release.clone();
                                    view! {
                                        <RelatedRow
                                            here=release.id == release_id
                                            node=Node::of(index, len, start > 0, more)
                                            release=release
                                            on_open=Callback::new(move |()| {
                                                nav.open_release(open_this.clone())
                                            })
                                        />
                                    }
                                })
                                .collect_view()
                        }}
                        // Последняя строка той же группы: линия входит в неё
                        // и растворяется, а не обрывается под последним узлом.
                        <Show when=move || has_more.get()>
                            <div class="related-row related-row--all">
                                <button
                                    class="related-card related-all"
                                    type="button"
                                    data-related-all=""
                                    on:click=move |_| open_all()
                                >
                                    <span class="related-node related-node--fade" aria-hidden="true"></span>
                                    <span class="related-all-text">
                                        {move || all_parts(all_count.get())}
                                    </span>
                                    <span class="related-go related-go--strong" aria-hidden="true">
                                        <Icon name="caret-right" size=IconSize::Md />
                                    </span>
                                </button>
                            </div>
                        </Show>
                    </div>
                </Show>
            </section>
        </Show>
    }
}

/// Заготовка шкалы: плашки той же высоты, что строки, — чтобы приехавшие
/// части ничего не сдвинули под собой.
#[component]
fn RelatedSkeleton(rows: usize, all: bool) -> impl IntoView {
    const TEXT: [(&str, &str); 3] = [("58%", "34%"), ("82%", "30%"), ("70%", "36%")];
    view! {
        <p class="sr-only" role="status">"Загрузка…"</p>
        <div class="related-list related-list--skeleton" aria-hidden="true" use:skeleton>
            {(0..rows)
                .map(|index| {
                    let (name, facts) = TEXT[index % TEXT.len()];
                    view! {
                        <div class="related-row">
                            <div class="related-card">
                                <span class="poster related-poster skeleton"></span>
                                <span class="related-text">
                                    <span class="skeleton skeleton-line" style=format!("width: {name}")></span>
                                    <span class="skeleton skeleton-line" style=format!("width: {facts}")></span>
                                </span>
                            </div>
                        </div>
                    }
                })
                .collect_view()}
            {all
                .then(|| {
                    view! {
                        <div class="related-row related-row--all">
                            <div class="related-card related-all">
                                <span class="skeleton skeleton-line" style="width: 38%"></span>
                            </div>
                        </div>
                    }
                })}
        </div>
    }
}

/// Одна строка франшизы: узел шкалы, постер, название и «Сериал · 2002».
///
/// Описания в строке нет (DESIGN.md, «Карточка коллекции и связанные
/// релизы»): три строки синопсиса у каждого соседа превращали ленту в
/// стену текста, а отличает соседей год и тип, а не пересказ.
///
/// Текущий релиз строкой не открывается — он уже открыт. Поэтому там не
/// кнопка, а обычный блок с подписью и без стрелки: нажимаемое, которое
/// ничего не делает, хуже ненажимаемого.
#[component]
fn RelatedRow(release: Release, here: bool, node: Node, on_open: Callback<()>) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let title = release.title();
    let letter = release.letter();
    let image = release.image.clone();
    let year = release.year.clone().filter(|year| !year.trim().is_empty());
    let category = release
        .category
        .as_ref()
        .map(|named| named.name.clone())
        .filter(|name| !name.trim().is_empty());
    // «Сериал · 2002»: тип раньше года, как в макете и у оригинала.
    let facts = [category, year]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");

    let poster = move || match (proxy.get(), image.clone()) {
        (Some(base), Some(url)) => {
            let src = bridge::image(&Some(base), &url, 160);
            view! { <FadeImage src=src /> }.into_any()
        }
        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
    };

    let inner = view! {
        // Узел шкалы: линия идёт через строку насквозь (и через зазор между
        // плашками), точка — на её оси. Вид линии — по месту строки.
        <span class="related-node" aria-hidden="true"></span>
        <span class="poster related-poster">{poster}</span>
        <span class="related-text">
            <span class="related-name">{title}</span>
            <span class="related-meta">
                {here.then(|| view! { <Micro label="Вы здесь" tone="here" /> })}
                {(!facts.is_empty()).then(|| view! { <span class="related-facts">{facts}</span> })}
            </span>
        </span>
        {(!here)
            .then(|| {
                view! {
                    <span class="related-go" aria-hidden="true">
                        <Icon name="caret-right" size=IconSize::Md />
                    </span>
                }
            })}
    };

    view! {
        <div
            class="related-row"
            class:related-row--here=here
            data-node=node.name()
            data-anchor=format!("related-{}", release.id)
        >
            {if here {
                view! { <div class="related-card related-card--here">{inner}</div> }.into_any()
            } else {
                // Действия — только у соседей по франшизе: открытый релиз
                // уже здесь, и всё то же самое есть в его панели.
                let gesture = Gesture::new(&release, false);
                view! {
                    <button
                        class="related-card"
                        type="button"
                        on:click=move |_| on_open.run(())
                        use:release_actions=gesture
                    >
                        {inner}
                    </button>
                    {gesture.sheet()}
                }
                    .into_any()
            }}
        </div>
    }
}

/// Все части франшизы по порядку выхода — экран, на который ведут «Все N
/// частей» со страницы релиза и строка франшизы из выдачи поиска.
///
/// Та же шкала, что на релизе, только целиком: линия начинается на первом
/// узле и кончается на последнем, а пока список догружается — уходит вниз.
/// `here` — релиз, с которого пришли: его строка отмечена и не нажимается.
#[component]
pub fn FranchiseScreen(franchise_id: i64, count: i64, here: Option<i64>) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let items = RwSignal::new(Vec::<Release>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let total = RwSignal::new(count);

    let load = move |reset: bool| {
        if loading.get_untracked() || (!reset && !has_more.get_untracked()) {
            return;
        }
        let next = if reset { 0 } else { page.get_untracked() };
        loading.set(true);
        failure.set(String::new());
        leptos::task::spawn_local(async move {
            // После `await` — только `try_*`: с экрана могли уйти.
            match bridge::related(franchise_id, next).await {
                Ok(answer) => {
                    let _ = total.try_update(|total| *total = (*total).max(answer.total_count));
                    let _ = has_more.try_set(answer.has_more && !answer.content.is_empty());
                    let _ = items.try_update(|list| {
                        if reset {
                            list.clear();
                        }
                        // Сервер на стыке страниц изредка повторяет запись.
                        for release in answer.content {
                            if !list.iter().any(|known| known.id == release.id) {
                                list.push(release);
                            }
                        }
                    });
                    let _ = page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                    let _ = has_more.try_set(false);
                }
            }
            let _ = loading.try_set(false);
        });
    };

    // Один раз на жизнь экрана: экраны не размонтируются (ADR-011).
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load(true);
        }
    });

    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && failure.try_with_untracked(String::is_empty) == Some(true)
                && !items.with_untracked(|list| list.is_empty())
            {
                load(false);
            }
        });
    }

    view! {
        <div class="stack franchise" data-franchise-screen="">
            <p class="franchise-count">
                {move || {
                    format!(
                        "{} по порядку выхода",
                        counted(total.get(), "часть", "части", "частей"),
                    )
                }}
            </p>

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    title="Франшиза не загрузилась"
                    message=failure
                    on_retry=Callback::new(move |()| {
                        has_more.set(true);
                        load(items.with_untracked(|list| list.is_empty()));
                    })
                />
            </Show>

            <Show when=move || loading.get() && items.with(|list| list.is_empty())>
                <RelatedSkeleton rows=6 all=false />
            </Show>

            <Show when=move || !items.with(|list| list.is_empty())>
                <div class="related-list" use:arrive_on_mount>
                    <For
                        each=move || {
                            let list = items.get();
                            let len = list.len();
                            let below = has_more.get();
                            list.into_iter()
                                .enumerate()
                                .map(move |(index, release)| {
                                    (Node::of(index, len, false, below), release)
                                })
                                .collect::<Vec<_>>()
                        }
                        // Вид узла — в ключе: с догрузкой последняя строка
                        // перестаёт быть последней, и её линия меняется.
                        key=|(node, release)| (release.id, *node)
                        children=move |(node, release)| {
                            let open_this = release.clone();
                            view! {
                                <RelatedRow
                                    here=here == Some(release.id)
                                    node=node
                                    release=release
                                    on_open=Callback::new(move |()| {
                                        nav.open_release(open_this.clone())
                                    })
                                />
                            }
                        }
                    />
                </div>
            </Show>

            <Show when=move || loading.get() && !items.with(|list| list.is_empty())>
                <p class="muted" role="status">"Загрузка…"</p>
            </Show>
        </div>
    }
}

// ── рекомендуем также ─────────────────────────────────────────────────────

/// «Рекомендуем также» — полка похожих на подкрашенном фоне.
///
/// Отдельного запроса под них в API нет: до 25 записей приезжают прямо в
/// ответе релиза полем `recommended_releases` (`docs/API.md`).
#[component]
pub fn Recommended(data: RwSignal<ReleaseScreenData>) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let releases = Memo::new(move |_| {
        data.with(|data| {
            data.release
                .as_ref()
                .map(|release| {
                    release
                        .recommended_releases
                        .iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });

    view! {
        <Show when=move || !releases.with(|value| value.is_empty())>
            <section class="recommend">
                <SectionHeader title="Рекомендуем также" subtitle="Похожее по мнению зрителей" />
                <Rail keep="recommended">
                    <For
                        each=move || releases.get()
                        key=|release| release.id
                        children=move |release| {
                            view! {
                                <span class="rail-card">
                                    <ReleaseCard
                                        release=release
                                        on_open=Callback::new(move |release| {
                                            nav.open_release(release)
                                        })
                                    />
                                </span>
                            }
                        }
                    />
                </Rail>
            </section>
        </Show>
    }
}

// ── комментарии ───────────────────────────────────────────────────────────

/// Страница комментариев того, кого обсуждают: релиз или коллекцию.
async fn discussion_page(
    of: Discussion,
    page: i64,
    sort: &str,
) -> Result<bridge::Page<Comment>, bridge::Failure> {
    match of {
        Discussion::Release(id) => bridge::release_comments(id, page, sort).await,
        Discussion::Collection(id) => bridge::collection_comments(id, page, sort).await,
    }
}

/// Три популярных комментария на странице релиза или коллекции.
///
/// Только чтение: писать, отвечать и голосовать мы пока не умеем, а кнопка,
/// которая ничего не делает, хуже её отсутствия. Поэтому и поля ввода здесь
/// нет вовсе — в отличие от оригинала.
#[component]
pub fn CommentsBlock(of: Discussion, title: String) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let items = RwSignal::new(Vec::<Comment>::new());
    let loading = RwSignal::new(true);
    let failure = RwSignal::new(String::new());
    let name = StoredValue::new(title);

    // Повторного захода без нужды не бывает: кнопка «Повторить» живёт рядом
    // с сообщением об ошибке, а первое, что делает перезапрос, — гасит его.
    let load = move || {
        loading.set(true);
        failure.set(String::new());
        leptos::task::spawn_local(async move {
            match discussion_page(of, 0, "popular").await {
                Ok(page) => {
                    let _ = items.try_set(
                        page.content
                            .into_iter()
                            .take(PREVIEW_COMMENTS)
                            .collect::<Vec<_>>(),
                    );
                }
                // Отказ сети раньше глотался, и блок просто не появлялся —
                // отличить «здесь не разговаривают» от «не доехало» было
                // нельзя ни человеку, ни проверке.
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
        });
    };

    // Один раз на жизнь экрана: экраны не размонтируются (ADR-011).
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load();
        }
    });

    // Блок стоит всегда — и пустой, и сломанный. В оригинале у пустоты свой
    // элемент списка (`item_no_comments`): «Еще никто не оставлял
    // комментарии» — это ответ, а пропавший блок ответом не был.
    view! {
        <section class="comments-block">
            <SectionHeader
                title="Комментарии"
                subtitle="Популярные"
                action="Показать все"
                on_action=Callback::new(move |()| {
                    nav.open_comments(of, name.get_value())
                })
            />

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState message=failure on_retry=Callback::new(move |()| load()) />
            </Show>

            // Поле — над лентой: написанное встаёт первым, туда, где его
            // видно сразу после «Отправить».
            <crate::comments::Composer
                of=of
                on_sent=Callback::new(move |comment: Comment| {
                    items.update(|list| list.insert(0, comment));
                })
            />

            // Первая страница — заготовкой по форме комментария, а не строкой
            // «Загрузка…» (решение 2026-12-05).
            <Show when=move || loading.get() && failure.with(|value| value.is_empty())>
                <crate::components::SkeletonComments />
            </Show>

            <Show when=move || !items.with(|value| value.is_empty())>
                <div class="comment-list">
                    <For
                        each=move || items.get()
                        key=|comment| comment.id
                        children=move |comment| view! { <CommentCard comment=comment of=of /> }
                    />
                </div>
            </Show>

            <Show when=move || {
                !loading.get() && failure.with(|value| value.is_empty()) && items.with(|value| value.is_empty())
            }>
                <EmptyState
                    compact=true
                    title="Комментариев пока нет"
                    hint="Ещё никто не оставлял комментарии."
                />
            </Show>
        </section>
    }
}

/// Одна карточка комментария: автор, дата, текст, голоса и ветка ответов.
///
/// Спойлер прячется под плашкой, как в оригинале (`item_comment`): текст
/// есть в разметке, но не показан, пока на плашку не нажали. Раскрытие
/// живёт с карточкой — ушёл на соседний экран и вернулся, оно осталось
/// раскрытым (ADR-011).
///
/// Запись (`docs/SOCIAL.md`, §1): голос ▲▼ с откатом по ошибке, «Ответить»
/// открывает поле под карточкой, у своего — «Изменить» и «Удалить» (через
/// подтверждение: удаление необратимо). `root` — корень ветки: ответы у
/// сервера одноуровневые, и ответ на ответ уходит к корню.
/// Возвращает `AnyView`, а не `impl IntoView`: карточка рисует внутри себя
/// ветку ответов теми же карточками, а у рекурсии непрозрачный тип не
/// выводится — компилятор упирается в «recursive opaque type».
#[component]
pub(crate) fn CommentCard(
    comment: Comment,
    of: Discussion,
    #[prop(default = None)] root: Option<i64>,
    /// Можно ли ответить: в профиле у комментария к коллекции её номера
    /// нет, и ответ ушёл бы в никуда — там кнопки нет.
    #[prop(default = true)]
    can_reply: bool,
) -> AnyView {
    let account = expect_context::<crate::shell::Account>().0;
    let toasts = expect_context::<crate::components::Toasts>();
    let replies = RwSignal::new(Vec::<Comment>::new());
    let shown = RwSignal::new(false);
    let revealed = RwSignal::new(!comment.is_spoiler);
    let loading = RwSignal::new(false);

    let id = comment.id;
    let author = comment.profile.clone();
    let author_id = author.as_ref().map(|author| author.id);
    let login = author
        .as_ref()
        .map(|author| author.login.clone())
        .unwrap_or_else(|| "аноним".into());
    let avatar = author.as_ref().and_then(|author| author.avatar.clone());
    let verified = author.as_ref().is_some_and(|author| author.is_verified);
    let sponsor = author.as_ref().is_some_and(|author| author.is_sponsor);
    let badge = author
        .as_ref()
        .and_then(|author| author.badge_name.clone())
        .filter(|name| !name.trim().is_empty());
    let when = ago(comment.timestamp, now());
    let episode = comment.posted_at_episode.filter(|position| *position > 0);

    // Изменяемое — сигналами: голос, правка и удаление меняют карточку на месте.
    let votes = RwSignal::new(comment.vote_count);
    let my_vote = RwSignal::new(comment.vote);
    let message = RwSignal::new(comment.message.trim().to_string());
    let spoiler = RwSignal::new(comment.is_spoiler);
    let edited = RwSignal::new(comment.is_edited);
    let deleted = RwSignal::new(comment.is_deleted);
    let reply_count = RwSignal::new(comment.reply_count);
    let replying = RwSignal::new(false);
    let editing = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let mine = Signal::derive(move || {
        author_id.is_some_and(|author| account.get().is_some_and(|me| me.id == author))
    });
    let root_id = root.unwrap_or(id);
    // Знаки сравнения — до разметки: в `view!` голое `>` закрывает тег.
    let upvoted = Signal::derive(move || votes.get() > 0);
    let downvoted = Signal::derive(move || votes.get() < 0);
    let answered = Signal::derive(move || reply_count.get() > 0 && root.is_none());
    let reply_to = StoredValue::new(crate::comments::Reply {
        root: root_id,
        profile: author_id.unwrap_or(0),
        login: login.clone(),
    });

    let toggle_replies = move || {
        if loading.get_untracked() {
            return;
        }
        if shown.get_untracked() {
            shown.set(false);
            return;
        }
        if !replies.with_untracked(|value| value.is_empty()) {
            shown.set(true);
            return;
        }
        loading.set(true);
        leptos::task::spawn_local(async move {
            if let Ok(page) = bridge::discussion_replies(of, id, 0, "popular").await {
                let _ = replies.try_set(page.content);
                let _ = shown.try_set(true);
            }
            let _ = loading.try_set(false);
        });
    };

    // Голос оптимистично: счёт и стрелка меняются сразу, по ошибке — назад.
    let vote = move |up: bool| {
        if account.with_untracked(|value| value.is_none()) {
            toasts.need_sign_in("Голосовать — после входа в аккаунт");
            return;
        }
        let before = my_vote.get_untracked();
        let after = crate::comments::next_vote(before, up);
        my_vote.set(after);
        votes.update(|count| *count += crate::comments::vote_delta(before, after));
        leptos::task::spawn_local(async move {
            if let Err(error) =
                bridge::vote_comment(of, id, crate::comments::vote_name(after)).await
            {
                let _ = my_vote.try_set(before);
                let _ =
                    votes.try_update(|count| *count -= crate::comments::vote_delta(before, after));
                toasts.failure("Голос не учтён", &error);
            }
        });
    };

    let start_reply = move || {
        if account.with_untracked(|value| value.is_none()) {
            toasts.need_sign_in("Отвечать — после входа в аккаунт");
            return;
        }
        replying.update(|open| *open = !*open);
    };

    let remove = move || {
        confirm.set(false);
        leptos::task::spawn_local(async move {
            match bridge::delete_comment(of, id).await {
                Ok(()) => {
                    let _ = deleted.try_set(true);
                    toasts.show("Комментарий удалён", None);
                }
                Err(error) => toasts.failure("Не удалился", &error),
            }
        });
    };

    // Ответ встаёт в ветку: корню — в свои ответы, ответу — тоже к корню,
    // но здесь его видно сразу под карточкой, где на него и отвечали.
    let sent_reply = move |reply: Comment| {
        replying.set(false);
        replies.update(|list| list.push(reply));
        reply_count.update(|count| *count += 1);
        shown.set(true);
    };

    view! {
        <article class="comment" data-comment=id.to_string()>
            <div class="comment-head">
                <Avatar name=login.clone() src=avatar width=64 />
                <div class="comment-who">
                    <span class="comment-login">{login.clone()}</span>
                    <span class="comment-marks">
                        {verified.then(|| view! { <Micro label="Проверен" /> })}
                        {sponsor.then(|| view! { <Micro label="Спонсор" tone="quality" /> })}
                        {badge.map(|name| view! { <Micro label=name /> })}
                    </span>
                </div>
                // «3 июня 2021, изменён» — фразой, а не через « · »
                // (ревью 2026-10-28, раздел 4).
                <span class="comment-when">
                    {move || match (edited.get(), when.is_empty()) {
                        (true, true) => "изменён".to_string(),
                        (true, false) => format!("{when}, изменён"),
                        (false, _) => when.clone(),
                    }}
                </span>
            </div>

            {episode
                .map(|position| {
                    view! { <p class="comment-at">{crate::comments::posted_caption(position)}</p> }
                })}

            {move || {
                if deleted.get() {
                    view! { <p class="comment-text muted">"Комментарий удалён."</p> }.into_any()
                } else if editing.get() {
                    view! {
                        <crate::comments::EditBox
                            of=of
                            comment_id=id
                            message=message
                            spoiler=spoiler
                            edited=edited
                            on_close=Callback::new(move |()| editing.set(false))
                        />
                    }
                        .into_any()
                } else {
                    view! {
                        <Show
                            when=move || revealed.get() || !spoiler.get()
                            fallback=move || {
                                view! {
                                    <button
                                        class="comment-spoiler"
                                        type="button"
                                        on:click=move |_| revealed.set(true)
                                    >
                                        "Может быть спойлер — показать"
                                    </button>
                                }
                            }
                        >
                            <p class="comment-text">{move || message.get()}</p>
                        </Show>
                    }
                        .into_any()
                }
            }}

            <Show when=move || !deleted.get()>
                <div class="comment-foot">
                    // Голос: ▲ счёт ▼. Счёт цветом по знаку, своя стрелка
                    // подсвечена; повторное нажатие снимает голос.
                    <span class="comment-vote" role="group" aria-label="Голос за комментарий">
                        <button
                            class="comment-vote-button"
                            class:comment-vote-button--on=move || my_vote.get() == 2
                            class:comment-vote-button--up=move || my_vote.get() == 2
                            type="button"
                            aria-label="Плюс"
                            aria-pressed=move || if my_vote.get() == 2 { "true" } else { "false" }
                            on:click=move |_| vote(true)
                        >
                            // Значок 20 в цели 40 (под пальцем — 44).
                            <Icon name="arrow-fat-up" size=IconSize::Md filled=Signal::derive(move || my_vote.get() == 2) />
                        </button>
                        <span
                            class="comment-votes"
                            class:comment-votes--up=upvoted
                            class:comment-votes--down=downvoted
                            aria-label=move || counted(votes.get(), "голос", "голоса", "голосов")
                        >
                            {move || grouped(votes.get())}
                        </span>
                        <button
                            class="comment-vote-button"
                            class:comment-vote-button--on=move || my_vote.get() == 1
                            class:comment-vote-button--down=move || my_vote.get() == 1
                            type="button"
                            aria-label="Минус"
                            aria-pressed=move || if my_vote.get() == 1 { "true" } else { "false" }
                            on:click=move |_| vote(false)
                        >
                            <Icon name="arrow-fat-down" size=IconSize::Md filled=Signal::derive(move || my_vote.get() == 1) />
                        </button>
                    </span>
                    <Show when=move || can_reply>
                        <button class="btn btn--ghost comment-more" type="button" on:click=move |_| start_reply()>
                            "Ответить"
                        </button>
                    </Show>
                    <Show when=move || answered.get()>
                        // На телефоне — своей строкой под голосом и «Ответить».
                        <button
                            class="btn btn--ghost comment-more comment-thread"
                            type="button"
                            aria-expanded=move || if shown.get() { "true" } else { "false" }
                            on:click=move |_| toggle_replies()
                        >
                            {move || {
                                if loading.get() {
                                    "Загрузка…".to_string()
                                } else if shown.get() {
                                    "Скрыть ответы".to_string()
                                } else {
                                    format!(
                                        "Показать {}",
                                        counted(reply_count.get(), "ответ", "ответа", "ответов"),
                                    )
                                }
                            }}
                            // Стрелка сразу за словом — только у свёрнутой
                            // ветки (`docs/ux/V11.md`, № 15).
                            <Show when=move || !shown.get() && !loading.get()>
                                <Icon name="caret-right" size=IconSize::Sm />
                            </Show>
                        </button>
                    </Show>
                    // Редкое — в «⋯» (DESIGN.md, «Комментарии»): на виду
                    // голос, «Ответить» и ответы, а правка и удаление своего
                    // в одном ряду с ними спорили за взгляд у каждой карточки.
                    <Show when=move || mine.get() && !editing.get()>
                        <crate::release::ActionMenu
                            label="Ещё"
                            items=Signal::derive(|| {
                                vec![
                                    MenuItem::new("edit", "Изменить"),
                                    MenuItem::new("delete", "Удалить").danger(),
                                ]
                            })
                            on_pick=Callback::new(move |picked: String| match picked.as_str() {
                                "edit" => editing.set(true),
                                "delete" => confirm.set(true),
                                _ => {}
                            })
                            anchor=format!("comment-{id}")
                            class="btn btn--ghost comment-actions"
                        />
                    </Show>
                </div>
            </Show>

            // Удаление необратимо — спрашиваем рядом с кнопкой, а не окном.
            <Show when=move || confirm.get()>
                <div class="comment-confirm" role="alertdialog" aria-label="Удалить комментарий?">
                    <span>"Удалить комментарий? Вернуть его будет нельзя."</span>
                    <button class="btn btn--danger" type="button" on:click=move |_| remove()>"Удалить"</button>
                    <button class="btn btn--ghost" type="button" on:click=move |_| confirm.set(false)>"Отмена"</button>
                </div>
            </Show>

            <Show when=move || replying.get()>
                <crate::comments::Composer
                    of=of
                    reply=Some(reply_to.get_value())
                    on_sent=Callback::new(move |reply: Comment| sent_reply(reply))
                    on_cancel=Some(Callback::new(move |()| replying.set(false)))
                />
            </Show>

            <Show when=move || shown.get() && !replies.with(|value| value.is_empty())>
                <div class="comment-replies">
                    <For
                        each=move || replies.get()
                        key=|reply| reply.id
                        children=move |reply| view! { <CommentCard comment=reply of=of root=Some(root_id) /> }
                    />
                </div>
            </Show>
        </article>
    }
    .into_any()
}

/// Все комментарии релиза или коллекции: три порядка и догрузка страницами.
///
/// Отдельный экран, а не шторка: комментариев бывает шесть тысяч, и это
/// единственная выдача на релизе, где пагинации можно верить —
/// `total_page_count` там честный (`docs/API.md`).
#[component]
pub fn CommentsScreen(of: Discussion, title: String) -> impl IntoView {
    let items = RwSignal::new(Vec::<Comment>::new());
    let sort = RwSignal::new(ORDERS[0].0.to_string());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let name = StoredValue::new(title);

    // Номер поколения: выдача с начала (первая страница, смена порядка,
    // «Повторить») делает летящий запрос устаревшим. Раньше смена порядка
    // во время загрузки молча терялась — `load` выходил по `loading`, чип
    // показывал новый порядок, а лента оставалась в старом и дописывалась
    // страницами нового.
    let generation = StoredValue::new(0_u32);
    let load = move |reset: bool| {
        if reset {
            generation.update_value(|value| *value += 1);
        } else if loading.get_untracked() || !has_more.get_untracked() {
            return;
        }
        let mine = generation.get_value();
        let next = if reset { 0 } else { page.get_untracked() };
        let order = sort.get_untracked();
        loading.set(true);
        if reset {
            failure.set(String::new());
        }
        leptos::task::spawn_local(async move {
            let answer = discussion_page(of, next, &order).await;
            // Пока ответ шёл, выдачу начали заново — или экран ушёл.
            if generation.try_get_value() != Some(mine) {
                return;
            }
            match answer {
                Ok(answer) => {
                    let _ = items.try_update(|list| {
                        if reset {
                            list.clear();
                        }
                        list.extend(answer.content);
                    });
                    let _ = has_more.try_set(answer.has_more);
                    let _ = page.try_set(next + 1);
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                    let _ = has_more.try_set(false);
                }
            }
            let _ = loading.try_set(false);
        });
    };

    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load(true);
        }
    });

    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            if height > 0.0 && total - top - height < height * PREFETCH_SCREENS {
                load(false);
            }
        });
    }

    view! {
        <div class="stack comments">
            // К чему комментарии — уточнением под названием экрана
            // (DESIGN.md версии 2, «Верхняя панель подэкрана»); порядок —
            // чипом под ним.
            <header class="comments-head">
                <h2 class="comments-of">{move || name.get_value()}</h2>
                <MenuButton
                    kind=crate::components::ButtonKind::Chip
                    label=Signal::derive(move || {
                        ORDERS
                            .iter()
                            .find(|(id, _)| *id == sort.get())
                            .map(|(_, label)| (*label).to_string())
                            .unwrap_or_else(|| "Порядок".into())
                    })
                    items=Signal::derive(move || {
                        ORDERS
                            .iter()
                            .map(|(id, label)| MenuItem::new(id, label))
                            .collect::<Vec<_>>()
                    })
                    on_pick=Callback::new(move |picked: String| {
                        if picked == sort.get_untracked() {
                            return;
                        }
                        sort.set(picked);
                        has_more.set(true);
                        load(true);
                    })
                    selected=Signal::derive(move || Some(sort.get()))
                    anchor="comments-sort"
                />
            </header>

            // Поле — сразу за шапкой, как его и видно на десктопе: порядок
            // Tab и чтения идёт по разметке, и поле в её конце получало
            // фокус после всей ленты, которая ещё и догружается. На телефоне
            // каскад (`order` и `position: sticky`) держит его у низа экрана
            // (DESIGN.md версии 2, «Комментарии») — там оно всегда на виду.
            <div class="comments-compose">
                <crate::comments::Composer
                    of=of
                    on_sent=Callback::new(move |comment: Comment| {
                        items.update(|list| list.insert(0, comment));
                    })
                />
            </div>

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState message=failure on_retry=Callback::new(move |()| load(true)) />
            </Show>

            <div class="comment-list">
                <For
                    each=move || items.get()
                    key=|comment| comment.id
                    children=move |comment| view! { <CommentCard comment=comment of=of /> }
                />
            </div>

            // Первая страница — заготовкой, догрузка — строкой состояния
            // под списком.
            <Show when=move || loading.get() && items.with(|value| value.is_empty())>
                <crate::components::SkeletonComments count=5 />
            </Show>
            <Show when=move || loading.get() && !items.with(|value| value.is_empty())>
                <p class="muted" role="status">"Загрузка…"</p>
            </Show>
            <Show when=move || {
                !loading.get() && items.with(|value| value.is_empty()) && failure.with(|value| value.is_empty())
            }>
                <EmptyState
                    compact=true
                    title="Комментариев пока нет"
                    hint=match of {
                        Discussion::Release(_) => "Этот релиз ещё никто не обсудил.",
                        Discussion::Collection(_) => "Эту коллекцию ещё никто не обсудил.",
                    }
                />
            </Show>
            <Show when=move || !has_more.get() && !items.with(|value| value.is_empty())>
                <p class="muted">"Это конец выдачи."</p>
            </Show>
        </div>
    }
}

// ── коллекции релиза ──────────────────────────────────────────────────────

/// Одна строка: «В коллекциях N» раскрывает полку, «Добавить» — меню своих
/// коллекций. В `release_collections` оригинала это две строки; у нас они
/// стояли двумя пилюлями столбиком и весили больше самого блока.
#[component]
pub fn ReleaseCollections(data: RwSignal<ReleaseScreenData>, release_id: i64) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let account = expect_context::<crate::shell::Account>();
    let nav = expect_context::<Nav>();

    let inside = RwSignal::new(Vec::<Collection>::new());
    let open = RwSignal::new(false);
    let loading = RwSignal::new(false);
    let mine = RwSignal::new(Vec::<Collection>::new());

    let count = Memo::new(move |_| {
        data.with(|data| {
            data.release
                .as_ref()
                .map(|release| release.collection_count)
                .unwrap_or_default()
        })
    });

    let show = move || {
        if loading.get_untracked() {
            return;
        }
        if open.get_untracked() {
            open.set(false);
            return;
        }
        if !inside.with_untracked(|value| value.is_empty()) {
            open.set(true);
            return;
        }
        loading.set(true);
        leptos::task::spawn_local(async move {
            // Ошибка — не «ни в одной коллекции»: рядом бейдж говорит «12».
            match bridge::release_collections(release_id, 0, "popular").await {
                Ok(page) => {
                    let _ = inside.try_set(page.content);
                    let _ = open.try_set(true);
                }
                Err(error) => toasts.failure("Коллекции не загрузились", &error),
            }
            let _ = loading.try_set(false);
        });
    };

    // Свои коллекции запрашиваем только при входе: анонимно ответ —
    // «нужен вход», и просить его на каждом открытии релиза незачем.
    Effect::new(move |_| {
        if account.0.get().is_none() || !mine.with_untracked(|value| value.is_empty()) {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(page) = bridge::profile_collections(None, 0).await {
                let _ = mine.try_set(page.content);
            }
        });
    });
    // Смена входа: чужие коллекции из списка «добавить к себе» убираем сами
    // (ADR-011: экран не размонтируется). Просить новые отсюда не надо —
    // это сделает эффект выше, когда перечитается аккаунт: анонимный запрос
    // стоил бы 401 в логе.
    expect_context::<crate::shell::Auth>().on_change(move || {
        let _ = mine.try_set(Vec::new());
    });

    let add = move |picked: String| {
        let Ok(collection) = picked.parse::<i64>() else {
            return;
        };
        let title = mine
            .get_untracked()
            .into_iter()
            .find(|item| item.id == collection)
            .map(|item| item.title)
            .unwrap_or_else(|| "коллекцию".into());
        leptos::task::spawn_local(async move {
            match bridge::add_release_to_collection(collection, release_id).await {
                Ok(()) => toasts.show(format!("Добавлено в «{title}»"), None),
                Err(error) => toasts.failure("Не получилось", &error),
            }
        });
    };

    view! {
        <section class="in-collections">
            // Одна строка секции (DESIGN-MIGRATION 7.6): заголовок со
            // счётчиком раскрывает полку коллекций, справа — «Добавить».
            // Две пилюли столбиком на телефоне весили больше самого блока.
            // Плашка строки списка (DESIGN.md версии 2, «Строки списка»;
            // макет — `all.html`, ряд 2): значок, «В коллекциях», под ним
            // число, справа «Добавить». Нажатие на строку раскрывает полку.
            <div class="in-collections-head">
                <h2 class="in-collections-title">
                    <button
                        class="in-collections-toggle"
                        type="button"
                        aria-expanded=move || if open.get() { "true" } else { "false" }
                        on:click=move |_| show()
                    >
                        <Icon name="stack" size=IconSize::Lg />
                        <span class="in-collections-text">
                            <span class="in-collections-name">"В коллекциях"</span>
                            <span class="in-collections-count">
                                {move || {
                                    if loading.get() {
                                        "Загрузка…".to_string()
                                    } else {
                                        counted(count.get(), "коллекция", "коллекции", "коллекций")
                                    }
                                }}
                            </span>
                        </span>
                        <span class="in-collections-caret" aria-hidden="true">
                            <Icon name="caret-down" size=IconSize::Md />
                        </span>
                    </button>
                </h2>

                {move || {
                    if account.0.get().is_some() {
                        view! {
                            <MenuButton
                                label="Добавить"
                                items=Signal::derive(move || {
                                    let list = mine.get();
                                    if list.is_empty() {
                                        vec![
                                            MenuItem::new("none", "Своих коллекций пока нет")
                                                .hint("создайте её в разделе «Коллекции»"),
                                        ]
                                    } else {
                                        list.into_iter()
                                            .map(|item| {
                                                MenuItem::new(&item.id.to_string(), &item.title)
                                            })
                                            .collect::<Vec<_>>()
                                    }
                                })
                                on_pick=Callback::new(move |picked: String| add(picked))
                                anchor="release-collection-add"
                            />
                        }
                            .into_any()
                    } else {
                        // Без входа действие не прячется: спрятанное
                        // выглядит так, будто его не бывает вовсе. Нажатие
                        // объясняет тостом с «Войти» — как голос и ответ.
                        view! {
                            <button
                                class="btn btn--secondary"
                                type="button"
                                data-signin="release-collections"
                                on:click=move |_| {
                                    toasts.need_sign_in("Добавлять в коллекции — после входа в аккаунт")
                                }
                            >
                                "Добавить"
                            </button>
                        }
                            .into_any()
                    }
                }}
            </div>

            <Show when=move || open.get() && !inside.with(|value| value.is_empty())>
                <Rail keep="release-collections" kind="collections">
                    <For
                        each=move || inside.get()
                        key=|collection| collection.id
                        children=move |collection| {
                            let open_this = collection.clone();
                            view! {
                                <MiniCollection
                                    collection=collection
                                    on_open=Callback::new(move |()| {
                                        nav.open_collection(open_this.clone())
                                    })
                                />
                            }
                        }
                    />
                </Rail>
            </Show>
            <Show when=move || open.get() && inside.with(|value| value.is_empty()) && !loading.get()>
                <p class="muted">"Этот релиз пока ни в одной коллекции."</p>
            </Show>
        </section>
    }
}

/// Компактная карточка коллекции 16:9 для полки на странице релиза.
///
/// Своя, а не из `collections.rs`: та карточка — «папка» с язычком высотой
/// 207 px, и в ленте под коллекциями релиза она занимает полэкрана.
#[component]
fn MiniCollection(collection: Collection, on_open: Callback<()>) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let title = collection.title.clone();
    let letter = title.chars().next().unwrap_or('?').to_string();
    let image = collection.image.clone();

    view! {
        <button
            class="mini-collection"
            type="button"
            data-anchor=format!("mini-collection-{}", collection.id)
            on:click=move |_| on_open.run(())
        >
            <span class="cover mini-collection-cover">
                {move || match (proxy.get(), image.clone()) {
                    (Some(base), Some(url)) => {
                        let src = bridge::image(&Some(base), &url, 320);
                        view! { <FadeImage src=src /> }.into_any()
                    }
                    _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                }}
            </span>
            <span class="mini-collection-name">{title}</span>
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Node, ago, all_parts, civil, every_weekday, month_of, preview_is_window, quality_badge,
    };

    /// Полдень 12 сентября 2026 года по UTC — точка отсчёта тестов.
    const NOW: i64 = 1_789_214_400;

    #[test]
    fn civil_turns_days_into_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_000), (2022, 1, 8));
        // Високосный день на месте.
        assert_eq!(civil(19_782), (2024, 2, 29));
    }

    #[test]
    fn ago_speaks_in_words_about_the_near_past() {
        assert_eq!(ago(NOW - 10, NOW), "только что");
        assert_eq!(ago(NOW - 60, NOW), "1 минуту назад");
        assert_eq!(ago(NOW - 300, NOW), "5 минут назад");
        assert_eq!(ago(NOW - 7200, NOW), "2 часа назад");
        assert_eq!(ago(NOW - 86_400, NOW), "вчера");
        assert_eq!(ago(NOW - 2 * 86_400, NOW), "позавчера");
        assert_eq!(ago(NOW - 3 * 86_400, NOW), "3 дня назад");
        assert_eq!(ago(NOW - 6 * 86_400, NOW), "6 дней назад");
    }

    #[test]
    fn ago_turns_into_a_date_after_a_week() {
        // Неделя назад — 5 сентября того же года: год не дописываем.
        assert_eq!(ago(NOW - 7 * 86_400, NOW), "5 сентября");
        // Прошлый год — дописываем: «8 августа» без года там врёт.
        assert_eq!(ago(NOW - 400 * 86_400, NOW), "8 августа 2025");
    }

    #[test]
    fn ago_says_nothing_about_an_empty_date() {
        // Ноль в ответе — «не заполнено», а не первое января 1970 года.
        assert_eq!(ago(0, NOW), "");
        assert_eq!(ago(-5, NOW), "");
    }

    #[test]
    fn months_are_in_the_genitive() {
        assert_eq!(month_of(1), "января");
        assert_eq!(month_of(9), "сентября");
        assert_eq!(month_of(12), "декабря");
    }

    #[test]
    fn weekdays_agree_with_every() {
        assert_eq!(every_weekday("friday"), Some("каждую пятницу"));
        assert_eq!(every_weekday("monday"), Some("каждый понедельник"));
        assert_eq!(every_weekday("sunday"), Some("каждое воскресенье"));
        assert_eq!(every_weekday("тыква"), None);
    }

    #[test]
    fn all_parts_declines_the_word_by_the_count() {
        // У оригинала здесь «Все 27 части».
        assert_eq!(all_parts(27), "Все 27 частей");
        assert_eq!(all_parts(4), "Все 4 части");
        assert_eq!(all_parts(5), "Все 5 частей");
        assert_eq!(all_parts(11), "Все 11 частей");
        assert_eq!(all_parts(21), "Все 21 часть");
        assert_eq!(all_parts(112), "Все 112 частей");
        // Разряды — неразрывным пробелом, как у всех чисел.
        assert_eq!(all_parts(1004), "Все 1\u{a0}004 части");
    }

    #[test]
    fn preview_serves_as_the_window_only_near_the_start() {
        // Превью — первые три части. Открыта первая или вторая: окно то же.
        assert!(preview_is_window(&[609, 3547, 18322], 609, 27));
        assert!(preview_is_window(&[609, 3547, 18322], 3547, 27));
        // Третья: её соседи — вторая и четвёртая, четвёртой в превью нет.
        assert!(!preview_is_window(&[609, 3547, 18322], 18322, 27));
        // Десятая часть «Наруто»: в превью её нет вовсе.
        assert!(!preview_is_window(&[609, 3547, 18322], 2763, 27));
        // Франшиза целиком в превью — спрашивать нечего, где бы релиз ни стоял.
        assert!(preview_is_window(&[1, 6694, 12741], 12741, 3));
        assert!(preview_is_window(&[849, 846], 846, 2));
    }

    #[test]
    fn line_ends_on_a_node_or_dissolves_where_parts_are_hidden() {
        // Первая часть из 27: линия от узла вниз, насквозь и в «Все 27 частей».
        assert_eq!(Node::of(0, 3, false, true), Node::First);
        assert_eq!(Node::of(1, 3, false, true), Node::Through);
        assert_eq!(Node::of(2, 3, false, true), Node::Through);
        // Часть в середине: выше есть части — линия растворяется вверх.
        assert_eq!(Node::of(0, 3, true, true), Node::Up);
        // Последние три части: строки «Все…» нет только если показано всё,
        // а тут линия кончается на последнем узле.
        assert_eq!(Node::of(2, 3, false, false), Node::Last);
        // Франшиза из двух частей.
        assert_eq!(Node::of(0, 2, false, false), Node::First);
        assert_eq!(Node::of(1, 2, false, false), Node::Last);
        // Одна строка — узел без линии; с частями выше — только вверх.
        assert_eq!(Node::of(0, 1, false, false), Node::Alone);
        assert_eq!(Node::of(0, 1, true, false), Node::UpLast);
    }

    #[test]
    fn quality_is_shortened_the_way_the_original_does() {
        assert_eq!(quality_badge("1080p"), "FHD");
        assert_eq!(quality_badge("1440p"), "QHD");
        assert_eq!(quality_badge("2160p"), "4K");
        // Незнакомое показываем как есть — выдумывать подпись не из чего.
        assert_eq!(quality_badge("720p"), "720P");
    }
}
