//! Блоки экрана профиля: даты словами, вкусы, динамика, оценки, друзья.
//!
//! Отдельным модулем, потому что профиль собирается из семи блоков, и в
//! одном файле они перестают читаться. Чистые правила — относительные
//! даты, доли, склонения — живут здесь же и проверяются обычными
//! `#[test]`: в окне их проверять нечем и незачем (ADR-012).

use leptos::prelude::*;

use crate::action_sheet::{Gesture, release_actions};
use crate::bridge::{self, Friend, ProxyBase, Release, Taste, WatchDay};
use crate::components::FadeImage;
use crate::components::arrive_on_mount;
use crate::components::{Avatar, EmptyState, ErrorState, LoadMore, counted};
use crate::icon::{Icon, IconSize};
use crate::nav::Nav;

// ── даты словами ──────────────────────────────────────────────────────────

/// Секунды эпохи «сейчас». Часы берём у системы один раз на отрисовку:
/// профиль не тикает, а точность до минуты нам и не нужна.
pub fn now() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

/// Месяцы в родительном падеже: дата читается как «12 марта 2024».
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

/// Год, месяц и день по секундам эпохи.
///
/// Алгоритм Хиннанта (`civil_from_days`): високосные годы и столетия
/// считаются арифметикой, без таблиц. Часового пояса у нас нет — API
/// отдаёт UTC, и разница в несколько часов на «вчера» не влияет.
fn civil(seconds: i64) -> (i64, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Год регистрации: «на проекте с 2021». Ноль означает «не заполнено».
pub fn joined(register_date: i64) -> Option<String> {
    (register_date > 0).then(|| format!("на проекте с {}", civil(register_date).0))
}

/// Полная дата словами: «12 марта 2024».
pub fn date_words(seconds: i64) -> String {
    let (year, month, day) = civil(seconds);
    format!("{day} {} {year}", MONTHS[(month - 1) as usize])
}

/// Когда это было, словами. Ближе недели — относительно, дальше — датой:
/// «47 дней назад» человек всё равно пересчитывает в календарь сам.
pub fn ago(now: i64, then: i64) -> String {
    let diff = now - then;
    if diff < 60 {
        // Отрицательная разница — не будущее, а разошедшиеся часы.
        return "только что".into();
    }
    if diff < 3_600 {
        return format!("{} назад", counted(diff / 60, "минуту", "минуты", "минут"));
    }
    if diff < 86_400 {
        return format!("{} назад", counted(diff / 3_600, "час", "часа", "часов"));
    }
    if diff < 172_800 {
        return "вчера".into();
    }
    if diff < 604_800 {
        return format!("{} назад", counted(diff / 86_400, "день", "дня", "дней"));
    }
    date_words(then)
}

/// «в сети» или «был(а) в сети вчера». `None` — время не заполнено.
///
/// Форма «был(а)» — из оригинала: пола в профиле нет, и выбирать за
/// человека нечем.
pub fn last_seen(now: i64, last_activity: i64, online: bool) -> Option<String> {
    if online {
        return Some("в сети".into());
    }
    (last_activity > 0).then(|| format!("был(а) в сети {}", ago(now, last_activity)))
}

/// Вкусы одной строкой: «экшен 12 %, фэнтези 8 %».
///
/// Доли до ста не складываются — это доли от всех просмотров, а жанров у
/// релиза несколько (`docs/API.md`). Поэтому и «прочее» дорисовывать
/// нечем: больше пяти позиций строка не держит, остальное отбрасываем.
pub fn taste_line(items: &[Taste]) -> Option<String> {
    let line = items
        .iter()
        .filter(|taste| !taste.name.trim().is_empty())
        .take(5)
        .map(|taste| format!("{} {}\u{a0}%", taste.name, taste.percentage))
        .collect::<Vec<_>>()
        .join(", ");
    (!line.is_empty()).then_some(line)
}

/// Есть ли у вкусов хоть одна строка — тем же правилом, что [`Tastes`].
pub fn has_tastes(genres: &[Taste], audiences: &[Taste], themes: &[Taste]) -> bool {
    [genres, audiences, themes]
        .into_iter()
        .any(|items| taste_line(items).is_some())
}

// ── плашка приватности ────────────────────────────────────────────────────

/// «Пользователь скрыл …» вместо нулей.
///
/// Скрытое владельцем — его выбор, а не запрет сервера: нули на месте
/// статистики врут дважды — и про данные, и про причину.
#[component]
pub fn PrivacyNote(#[prop(into)] what: String, mine: bool) -> impl IntoView {
    let text = if mine {
        format!("Вы скрыли {what} от других")
    } else {
        format!("Пользователь скрыл {what}")
    };
    view! {
        <p class="profile-privacy">
            <Icon name="lock-simple" />
            <span>{text}</span>
        </p>
    }
}

// ── вкусы ─────────────────────────────────────────────────────────────────

/// Любимые жанры, аудитория и тематика. Считает их сервер.
///
/// Пятиугольник (2026-11-22, вариант Р3 из макетов): API отдаёт три
/// жанра, одну аудиторию и одну тематику (замер по кассете — так у
/// каждого профиля со вкусами), это и есть пять осей. У вершины — название
/// и доля. Масштаб честный: от нуля до наибольшей доли профиля; доли до ста
/// не складываются (`taste_line`), поэтому круг «целого» рисовать нечем.
/// Меньше трёх осей — фигуры нет, вкусы идут чипами.
#[component]
pub fn Tastes(genres: Vec<Taste>, audiences: Vec<Taste>, themes: Vec<Taste>) -> impl IntoView {
    let axes = taste_axes(&genres, &audiences, &themes);
    if axes.is_empty() {
        return ().into_any();
    }
    if axes.len() < 3 {
        return view! {
            <div class="chip-row tastes-chips">
                {axes
                    .into_iter()
                    .map(|taste| view! { <span class="chip">{format!("{} {}\u{a0}%", taste.name, taste.percentage)}</span> })
                    .collect_view()}
            </div>
        }
        .into_any();
    }
    let count = axes.len();
    let top = f64::from(
        axes.iter()
            .map(|taste| taste.percentage)
            .max()
            .unwrap_or(1)
            .max(1),
    );
    let ring = |share: f64| {
        (0..count)
            .map(|index| point(radar_vertex(index, count, RADAR_RADIUS * share)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let shape = axes
        .iter()
        .enumerate()
        .map(|(index, taste)| {
            let share = f64::from(taste.percentage.max(0)) / top;
            radar_vertex(index, count, RADAR_RADIUS * share)
        })
        .collect::<Vec<_>>();
    let outline = shape
        .iter()
        .map(|vertex| point(*vertex))
        .collect::<Vec<_>>()
        .join(" ");
    let label = axes
        .iter()
        .map(|taste| format!("{} {}\u{a0}%", taste.name, taste.percentage))
        .collect::<Vec<_>>()
        .join(", ");
    view! {
        <svg class="tastes-radar" viewBox="-140 -74 280 152" role="img" aria-label=label>
            {[1.0, 0.66, 0.33]
                .into_iter()
                .map(|share| view! { <polygon class="tastes-radar-web" points=ring(share) /> })
                .collect_view()}
            {(0..count)
                .map(|index| {
                    let (x, y) = radar_vertex(index, count, RADAR_RADIUS);
                    view! { <line class="tastes-radar-spoke" x1="0" y1="0" x2=format!("{x:.1}") y2=format!("{y:.1}") /> }
                })
                .collect_view()}
            <polygon class="tastes-radar-shape" points=outline />
            {shape
                .iter()
                .map(|(x, y)| view! { <circle class="tastes-radar-dot" cx=format!("{x:.1}") cy=format!("{y:.1}") r="2.5" /> })
                .collect_view()}
            {axes
                .into_iter()
                .enumerate()
                .map(|(index, taste)| {
                    let (x, y) = radar_vertex(index, count, RADAR_RADIUS + 10.0);
                    let anchor = radar_anchor(x);
                    let share = format!("{}\u{a0}%", taste.percentage);
                    // Верхняя вершина — одной строкой над фигурой; остальные
                    // — название и доля под ним: в строку подпись боковой
                    // вершины не помещалась в карточку.
                    if index == 0 {
                        view! {
                            <text class="tastes-radar-name" x=format!("{x:.1}") y={format!("{:.1}", y - 4.0)} text-anchor=anchor>
                                {taste.name}
                                <tspan class="tastes-radar-share" dx="5">{share}</tspan>
                            </text>
                        }
                        .into_any()
                    } else {
                        let top = if y > 0.0 { y + 10.0 } else { y + 2.0 };
                        view! {
                            <text class="tastes-radar-name" x=format!("{x:.1}") y=format!("{top:.1}") text-anchor=anchor>
                                {taste.name}
                                <tspan class="tastes-radar-share" x=format!("{x:.1}") dy="14">{share}</tspan>
                            </text>
                        }
                        .into_any()
                    }
                })
                .collect_view()}
        </svg>
    }
    .into_any()
}

/// Радиус фигуры вкусов в единицах её `viewBox`.
const RADAR_RADIUS: f64 = 46.0;

/// Оси фигуры вкусов: до трёх жанров, аудитория, тематика — с именем.
pub fn taste_axes(genres: &[Taste], audiences: &[Taste], themes: &[Taste]) -> Vec<Taste> {
    let named = |items: &[Taste], limit: usize| {
        items
            .iter()
            .filter(|taste| !taste.name.trim().is_empty())
            .take(limit)
            .cloned()
            .collect::<Vec<_>>()
    };
    let mut axes = named(genres, 3);
    axes.extend(named(audiences, 1));
    axes.extend(named(themes, 1));
    axes
}

/// Вершина правильного многоугольника: первая — вверху, дальше по часовой.
pub fn radar_vertex(index: usize, count: usize, radius: f64) -> (f64, f64) {
    let angle =
        -std::f64::consts::FRAC_PI_2 + index as f64 * std::f64::consts::TAU / count.max(1) as f64;
    (radius * angle.cos(), radius * angle.sin())
}

/// Куда выровнена подпись вершины: над осью — по центру, справа — от
/// начала, слева — к концу.
pub fn radar_anchor(x: f64) -> &'static str {
    if x.abs() < 6.0 {
        "middle"
    } else if x > 0.0 {
        "start"
    } else {
        "end"
    }
}

fn point((x, y): (f64, f64)) -> String {
    format!("{x:.1},{y:.1}")
}

// ── динамика просмотра ────────────────────────────────────────────────────

/// Дата дня динамики.
///
/// Замер 2026-10-28 (`/profile/887339`, 31 запись): метка времени у каждой
/// записи — 21:06 UTC, то есть 00:06 по Москве, а `day` равен числу
/// месяца **московской** даты. По UTC вышло бы на день раньше: «30» стояло
/// бы под 29 июля. Поэтому дату считаем от метки плюс три часа — она и
/// совпадает с `day`.
fn dynamics_date(day: &WatchDay) -> (i64, u32, u32) {
    civil(day.timestamp + 3 * 3_600)
}

/// «30 июля»; год — только если период его пересекает.
fn short_date((year, month, day): (i64, u32, u32), with_year: bool) -> String {
    let month = MONTHS[(month - 1) as usize];
    if with_year {
        format!("{day} {month} {year}")
    } else {
        format!("{day} {month}")
    }
}

/// Края периода динамики: первая и последняя дата словами.
///
/// Что это за период, API не говорит: записей до 31, по одной на число
/// месяца, и покрывают они не подряд идущие дни, а что успел записать
/// сервер — в замере 31 запись легли на 87 дней с пропусками. Поэтому
/// подписываем честно — «с какого по какое», а не «за месяц».
pub fn dynamics_period(days: &[WatchDay]) -> Option<(String, String)> {
    let first = days
        .iter()
        .filter(|day| day.timestamp > 0)
        .min_by_key(|day| day.timestamp)?;
    let last = days
        .iter()
        .filter(|day| day.timestamp > 0)
        .max_by_key(|day| day.timestamp)?;
    let (from, to) = (dynamics_date(first), dynamics_date(last));
    let with_year = from.0 != to.0;
    Some((short_date(from, with_year), short_date(to, with_year)))
}

/// Подзаголовок блока: единица времени и период (`time-scale-clarity`).
pub fn dynamics_caption(days: &[WatchDay]) -> String {
    match dynamics_period(days) {
        Some((from, to)) if from != to => format!("Серий за день, с {from} по {to}"),
        Some((day, _)) => format!("Серий за {day}"),
        None => "Серий за день".into(),
    }
}

/// Столбики «сколько серий в день», высота по максимуму — как
/// `item_watch_dynamics` оригинала, но подписи другие.
///
/// Число стоит только над непустым днём (`direct-labeling`): ряд
/// «0 0 6 0 0 0 0 0 0 0 0 0» был шумом, в котором терялась единственная
/// шестёрка. Пустой день — ровная полоска у оси, а не ноль текстом. Под
/// осью — только края периода: числа месяца под каждым столбиком читались
/// как подряд идущие дни, а они идут с пропусками (`dynamics_period`), и
/// на телефоне тридцать подписей не помещаются (`axis-readability`).
/// Точное значение каждого дня — в подсказке и для читалки.
///
/// Порядок — по времени: число месяца само по себе порядка не задаёт.
#[component]
pub fn Dynamics(days: Vec<WatchDay>) -> impl IntoView {
    let mut days = days;
    days.sort_by_key(|day| day.timestamp);
    let max = days.iter().map(|day| day.count).max().unwrap_or(0).max(1);
    let total: i64 = days.iter().map(|day| i64::from(day.count)).sum();
    let period = dynamics_period(&days);
    let summary = match &period {
        Some((from, to)) => format!(
            "Просмотрено серий по дням с {from} по {to}, всего {}",
            counted(total, "серия", "серии", "серий")
        ),
        None => "Просмотрено серий по дням".into(),
    };
    view! {
        <div class="dynamics" data-keep-scroll="profile-dynamics">
            <div class="dynamics-plot">
                <ol class="dynamics-days" aria-label=summary>
                    {days
                        .into_iter()
                        .map(|day| {
                            let share = f64::from(day.count) * 100.0 / f64::from(max);
                            let empty = day.count <= 0;
                            let date = short_date(dynamics_date(&day), false);
                            let said = format!(
                                "{date}: {}",
                                counted(i64::from(day.count), "серия", "серии", "серий")
                            );
                            let tip = said.clone();
                            view! {
                                <li
                                    class="dynamics-day"
                                    data-count=day.count.to_string()
                                    title=tip
                                >
                                    <span class="dynamics-count" aria-hidden="true">
                                        {(!empty).then(|| day.count.to_string())}
                                    </span>
                                    <span class="dynamics-track" aria-hidden="true">
                                        <span
                                            class="dynamics-bar"
                                            class:dynamics-bar--empty=empty
                                            style=(!empty).then(|| format!("height: {share}%"))
                                        ></span>
                                    </span>
                                    <span class="sr-only">{said}</span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ol>
                {period
                    .map(|(from, to)| {
                        view! {
                            <div class="dynamics-axis" aria-hidden="true">
                                <span>{from}</span>
                                <span>{to}</span>
                            </div>
                        }
                    })}
            </div>
        </div>
    }
}

// ── оценки ────────────────────────────────────────────────────────────────

/// Поставленная оценка звёздами. Не кнопки: чужую оценку не меняют.
#[component]
fn Stars(score: u8) -> impl IntoView {
    view! {
        <span class="rated-stars" role="img" aria-label=format!("Оценка {score} из 5")>
            {(1..=5_u8)
                .map(|step| {
                    view! { <Icon name="star" filled={step <= score} size=IconSize::Xs /> }
                })
                .collect_view()}
        </span>
    }
}

/// Оценённые релизы строками: постер, название, звёзды и когда.
#[component]
pub fn VoteRows(items: Vec<Release>, on_open: Callback<Release>) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let stamp = now();
    view! {
        <ul class="rated-list">
            {items
                .into_iter()
                .map(|release| {
                    let open = release.clone();
                    let title = release.title();
                    let letter = release.letter();
                    let image = release.image.clone();
                    let score = release.own_vote();
                    let voted_at = release.voted_at;
                    let gesture = Gesture::new(&release, false);
                    view! {
                        <li>
                            <button
                                class="rated"
                                type="button"
                                on:click=move |_| on_open.run(open.clone())
                                use:release_actions=gesture
                            >
                                <span class="poster rated-poster">
                                    {move || match (proxy.get(), image.clone()) {
                                        (Some(base), Some(url)) => {
                                            let src = bridge::image(&Some(base), &url, 120);
                                            view! {
                                                <FadeImage src=src />
                                            }
                                                .into_any()
                                        }
                                        _ => {
                                            view! {
                                                <span class="poster-letter">{letter.clone()}</span>
                                            }
                                                .into_any()
                                        }
                                    }}
                                </span>
                                <span class="rated-text">
                                    <span class="rated-title">{title}</span>
                                    <span class="rated-meta">
                                        {score.map(|score| view! { <Stars score=score /> })}
                                        {(voted_at > 0)
                                            .then(|| {
                                                view! {
                                                    <span class="rated-when">{ago(stamp, voted_at)}</span>
                                                }
                                            })}
                                    </span>
                                </span>
                            </button>
                            {gesture.sheet()}
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

// ── друзья ────────────────────────────────────────────────────────────────

/// Друзья в шапке профиля: веер из трёх аватаров и «14 друзей ›».
///
/// Кнопка ничего не раскрывает на месте (до 2026-11-22 список вырастал
/// прямо в шапке и расталкивал её): она открывает вкладку «Друзья», где
/// список живёт сеткой во всю ширину содержимого — [`FriendsList`].
#[component]
pub fn Friends(preview: Vec<Friend>, count: i64, on_show: Callback<()>) -> impl IntoView {
    view! {
        <button class="friends-head" type="button" on:click=move |_| on_show.run(())>
            <span class="friends-fan" aria-hidden="true">
                {preview
                    .into_iter()
                    .take(3)
                    .map(|friend| {
                        view! { <Avatar name=friend.login src=friend.avatar width=96 /> }
                    })
                    .collect_view()}
            </span>
            <span class="friends-count">{counted(count, "друг", "друга", "друзей")}</span>
            <span class="friends-toggle" aria-hidden="true">
                <Icon name="caret-right" />
            </span>
        </button>
    }
}

/// Вкладка «Друзья»: люди сеткой карточек, догрузка по кнопке.
///
/// Первая страница приходит при первом показе вкладки. Нужен номер
/// профиля: у чужого он в `Screen::Profile`, у своего — в ответе
/// (`Profile.id`).
#[component]
pub fn FriendsList(
    profile_id: i64,
    /// Сколько друзей всего (счётчик профиля): все показаны — догружать
    /// нечего, что бы ни говорил `has_more` последней страницы.
    count: i64,
    on_open: Callback<i64>,
) -> impl IntoView {
    let items = RwSignal::new(Vec::<Friend>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());

    let load = move || {
        if loading.get_untracked() || !has_more.get_untracked() {
            return;
        }
        loading.set(true);
        failure.set(String::new());
        let next = page.get_untracked();
        leptos::task::spawn_local(async move {
            match bridge::profile_friends(profile_id, next).await {
                Ok(result) => {
                    let _ = items.try_update(|list| list.extend(result.content));
                    let _ = has_more.try_set(result.has_more);
                    let _ = page.try_set(next + 1);
                }
                // `has_more` не трогаем: иначе «Повторить» и «Показать ещё»
                // пропадали вместе, и до перезахода повторить было нечем.
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
        });
    };
    load();

    view! {
        <ul class="friend-list friend-grid">
            <For
                each=move || items.get()
                key=|friend| friend.id
                children=move |friend| {
                    let id = friend.id;
                    view! {
                        <li>
                            <button class="friend" type="button" on:click=move |_| on_open.run(id)>
                                <Avatar name=friend.login.clone() src=friend.avatar.clone() width=96 />
                                <span class="friend-text">
                                    <span class="friend-login">{friend.login.clone()}</span>
                                    <span class="friend-meta">
                                        {counted(friend.friend_count, "друг", "друга", "друзей")}
                                    </span>
                                </span>
                                {friend
                                    .is_online
                                    .then(|| view! { <span class="friend-online">"в сети"</span> })}
                            </button>
                        </li>
                    }
                }
            />
        </ul>
        <Show when=move || !failure.with(|value| value.is_empty())>
            <ErrorState
                message=failure
                on_retry=Callback::new(move |()| {
                    failure.set(String::new());
                    load();
                })
            />
        </Show>
        <LoadMore
            more=Signal::derive(move || {
                let shown = items.with(Vec::len) as i64;
                has_more.get() && shown > 0 && (count <= 0 || shown < count)
            })
            loading=loading
            on_more=Callback::new(move |()| load())
        />
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ago, civil, date_words, dynamics_caption, dynamics_period, joined, last_seen, radar_anchor,
        radar_vertex, taste_axes, taste_line,
    };
    use crate::bridge::{Taste, WatchDay};

    #[test]
    fn dynamics_period_follows_moscow_dates() {
        // Записи из замера `/profile/887339`: 21:06 UTC — это уже следующее
        // число по Москве, и `day` в ответе равен именно ему.
        let days = [
            WatchDay {
                day: 13,
                count: 3,
                timestamp: 1_791_839_165, // 2026-10-12T21:06:05Z
            },
            WatchDay {
                day: 30,
                count: 0,
                timestamp: 1_785_359_161, // 2026-07-29T21:06:01Z
            },
        ];
        assert_eq!(
            dynamics_period(&days),
            Some(("30 июля".to_string(), "13 октября".to_string()))
        );
        assert_eq!(
            dynamics_caption(&days),
            "Серий за день, с 30 июля по 13 октября"
        );
        assert_eq!(dynamics_caption(&[]), "Серий за день");
    }

    #[test]
    fn dynamics_period_names_year_across_new_year() {
        let days = [
            WatchDay {
                day: 31,
                count: 1,
                timestamp: 1_767_128_760, // 2025-12-30T21:06:00Z → 31 декабря
            },
            WatchDay {
                day: 2,
                count: 0,
                timestamp: 1_767_301_560, // 2026-01-01T21:06:00Z → 2 января
            },
        ];
        assert_eq!(
            dynamics_period(&days),
            Some(("31 декабря 2025".to_string(), "2 января 2026".to_string()))
        );
    }

    #[test]
    fn civil_counts_leap_years() {
        assert_eq!(civil(0), (1970, 1, 1));
        // 2000 — високосный, 1900 — нет: проверяем оба правила столетий.
        assert_eq!(civil(951_782_400), (2000, 2, 29));
        assert_eq!(civil(1_616_528_658), (2021, 3, 23));
    }

    #[test]
    fn date_is_readable() {
        assert_eq!(date_words(1_616_528_658), "23 марта 2021");
        assert_eq!(joined(1_616_528_658).as_deref(), Some("на проекте с 2021"));
        // Ноль означает «не заполнено», а не первое января 1970-го.
        assert_eq!(joined(0), None);
    }

    #[test]
    fn ago_speaks_in_words() {
        let now = 1_789_233_586;
        assert_eq!(ago(now, now), "только что");
        assert_eq!(ago(now, now - 30), "только что");
        // Часы клиента и сервера расходятся — будущее не должно смущать.
        assert_eq!(ago(now, now + 600), "только что");
        assert_eq!(ago(now, now - 60), "1 минуту назад");
        assert_eq!(ago(now, now - 21 * 60), "21 минуту назад");
        assert_eq!(ago(now, now - 2 * 3_600), "2 часа назад");
        assert_eq!(ago(now, now - 26 * 3_600), "вчера");
        assert_eq!(ago(now, now - 3 * 86_400), "3 дня назад");
        // Дальше недели — календарной датой.
        assert_eq!(ago(now, 1_616_528_658), "23 марта 2021");
    }

    #[test]
    fn last_seen_prefers_online() {
        let now = 1_789_233_586;
        assert_eq!(last_seen(now, 0, true).as_deref(), Some("в сети"));
        assert_eq!(
            last_seen(now, now - 26 * 3_600, true).as_deref(),
            Some("в сети")
        );
        assert_eq!(
            last_seen(now, now - 26 * 3_600, false).as_deref(),
            Some("был(а) в сети вчера")
        );
        // Времени нет — и строки нет: «был(а) в сети 1 января 1970» врёт.
        assert_eq!(last_seen(now, 0, false), None);
    }

    #[test]
    fn taste_axes_are_three_genres_audience_theme() {
        let taste = |name: &str, percentage: i32| Taste {
            name: name.into(),
            percentage,
        };
        let genres: Vec<Taste> = (1..=5).map(|n| taste("жанр", n)).collect();
        let axes = taste_axes(
            &genres,
            &[taste("сёнен", 8), taste("сэйнэн", 3)],
            &[taste(" ", 5)],
        );
        assert_eq!(axes.len(), 4);
        assert_eq!(axes[3].name, "сёнен");
    }

    #[test]
    fn radar_starts_at_the_top_and_goes_clockwise() {
        let (x, y) = radar_vertex(0, 5, 10.0);
        assert!(x.abs() < 1e-9 && (y + 10.0).abs() < 1e-9);
        let (x, _) = radar_vertex(1, 5, 10.0);
        assert!(x > 9.0);
        assert_eq!(radar_anchor(0.0), "middle");
        assert_eq!(radar_anchor(40.0), "start");
        assert_eq!(radar_anchor(-40.0), "end");
    }

    #[test]
    fn tastes_are_listed_with_shares() {
        let taste = |name: &str, percentage: i32| Taste {
            name: name.into(),
            percentage,
        };
        assert_eq!(
            taste_line(&[taste("экшен", 12), taste("фэнтези", 8)]).as_deref(),
            Some("экшен 12\u{a0}%, фэнтези 8\u{a0}%")
        );
        // Больше пяти строка не держит.
        let many: Vec<Taste> = (1..=7).map(|n| taste("жанр", n)).collect();
        assert_eq!(taste_line(&many).unwrap().matches(',').count(), 4);
        assert_eq!(taste_line(&[]), None);
        // Пустое имя — не позиция.
        assert_eq!(taste_line(&[taste(" ", 5)]), None);
    }
}

/// Коллекции профиля — вкладка экрана профиля (`docs/SOCIAL.md`, §2).
/// Грузятся при первом показе вкладки, дальше — «Показать ещё».
#[component]
pub fn ProfileCollections(profile_id: i64, on_open: Callback<bridge::Collection>) -> impl IntoView {
    let items = RwSignal::new(Vec::<bridge::Collection>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let load = move || {
        if loading.get_untracked() || !has_more.get_untracked() {
            return;
        }
        loading.set(true);
        failure.set(String::new());
        let next = page.get_untracked();
        leptos::task::spawn_local(async move {
            match bridge::profile_collections(Some(profile_id), next).await {
                Ok(result) => {
                    let _ = items.try_update(|list| list.extend(result.content));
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
    load();
    view! {
        <div class="stack">
            <Show when=move || !items.with(|value| value.is_empty())>
                <div class="collection-grid" use:arrive_on_mount>
                    <For
                        each=move || items.get()
                        key=|collection| collection.id
                        children=move |collection| view! {
                            <crate::collections::CollectionCard collection=collection on_open=on_open />
                        }
                    />
                </div>
            </Show>
            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState message=failure on_retry=Callback::new(move |()| load()) />
            </Show>
            <Show when=move || !loading.get() && failure.with(|value| value.is_empty()) && items.with(|value| value.is_empty())>
                <EmptyState compact=true title="Коллекций пока нет" hint="Здесь появятся коллекции, которые соберёт этот человек." />
            </Show>
            <LoadMore
                more=Signal::derive(move || has_more.get() && !items.with(|value| value.is_empty()))
                loading=loading
                on_more=Callback::new(move |()| load())
            />
        </div>
    }
}

/// Лента с догрузкой, которая знает, есть ли что догружать.
///
/// Признаку `has_more` верить нельзя: у большинства выдач API не заполняет
/// итоги, и ядро честно отвечает «есть ещё», пока страница не пришла пустой
/// (`Page::with_requested_page`). Кнопка «Показать ещё» из-за этого висела
/// и под последним комментарием. Поэтому лента заглядывает на страницу
/// вперёд: следующая страница запрашивается сразу и лежит в `ahead`;
/// кнопка есть, только когда в ней что-то есть, а нажатие показывает уже
/// готовое — без ожидания.
pub struct Feed<T: Send + Sync + 'static> {
    pub items: RwSignal<Vec<T>>,
    ahead: RwSignal<Vec<T>>,
    /// Идёт первая загрузка (или перезагрузка после смены условий).
    pub loading: RwSignal<bool>,
    pub failure: RwSignal<String>,
    reset: Callback<()>,
    more: Callback<()>,
}

// `derive` потребовал бы `T: Copy`, а копируются здесь только сигналы.
impl<T: Send + Sync + 'static> Clone for Feed<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync + 'static> Copy for Feed<T> {}

impl<T: Clone + Send + Sync + 'static> Feed<T> {
    /// Есть ли что показать по «Показать ещё».
    pub fn has_more(&self) -> bool {
        self.ahead.with(|ahead| !ahead.is_empty())
    }

    /// Начать заново — с первой страницы.
    pub fn reset(&self) {
        self.reset.run(());
    }

    /// Показать заготовленную страницу и заглянуть на следующую.
    pub fn more(&self) {
        self.more.run(());
    }
}

/// Собирает ленту над запросом страницы `fetch(номер)`.
pub fn feed<T, F, Fut>(fetch: F) -> Feed<T>
where
    T: Clone + Send + Sync + 'static,
    F: Fn(i64) -> Fut + Copy + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<bridge::Page<T>, bridge::Failure>> + 'static,
{
    let items = RwSignal::new(Vec::<T>::new());
    let ahead = RwSignal::new(Vec::<T>::new());
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    // Номер страницы, которая лежит (или будет лежать) в `ahead`.
    let next = StoredValue::new(0_i64);
    // Поколение: ответ на прежние условия не должен лечь в новую ленту.
    let generation = StoredValue::new(0_u32);

    // Заглянуть на страницу `page`: её содержимое ждёт в `ahead`.
    let peek = move |page: i64, ticket: u32| {
        leptos::task::spawn_local(async move {
            // Задача стартует позже вызова: лента к этому времени могла
            // уйти вместе с экраном, а `fetch` читает её сигналы.
            if generation.try_get_value() != Some(ticket) {
                return;
            }
            let answer = fetch(page).await;
            if generation.try_get_value() != Some(ticket) {
                return;
            }
            // Сбой заглядывания — не ошибка экрана: показанное остаётся,
            // кнопки просто не будет.
            if let Ok(result) = answer {
                let _ = next.try_set_value(page);
                let _ = ahead.try_set(result.content);
            }
        });
    };
    let reset = Callback::new(move |()| {
        generation.update_value(|value| *value += 1);
        let ticket = generation.get_value();
        items.set(Vec::new());
        ahead.set(Vec::new());
        failure.set(String::new());
        loading.set(true);
        leptos::task::spawn_local(async move {
            if generation.try_get_value() != Some(ticket) {
                return;
            }
            let answer = fetch(0).await;
            if generation.try_get_value() != Some(ticket) {
                return;
            }
            match answer {
                Ok(result) => {
                    let more = result.has_more;
                    let _ = items.try_set(result.content);
                    if more {
                        peek(1, ticket);
                    }
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
        });
    });
    let more = Callback::new(move |()| {
        let ready = ahead.get_untracked();
        if ready.is_empty() {
            return;
        }
        ahead.set(Vec::new());
        items.update(|list| list.extend(ready));
        peek(next.get_value() + 1, generation.get_value());
    });
    Feed {
        items,
        ahead,
        loading,
        failure,
        reset,
        more,
    }
}

/// Порядок оценок: у API отбор по звёздам — это сортировка.
const VOTE_SORTS: [(&str, &str); 7] = [
    ("newest", "Сначала новые"),
    ("oldest", "Сначала старые"),
    ("five_stars", "Пять звёзд"),
    ("four_stars", "Четыре звезды"),
    ("three_stars", "Три звезды"),
    ("two_stars", "Две звезды"),
    ("one_star", "Одна звезда"),
];

/// Вкладка «Оценки»: все оценки профиля с догрузкой и порядком.
///
/// До 2026-11-22 вкладка показывала только превью из ответа профиля —
/// несколько последних оценок, дальше список не шёл. Превью остаётся на
/// экране, пока едет первая страница: вкладка не мигает пустотой.
#[component]
pub fn VotesList(
    profile_id: i64,
    preview: Vec<Release>,
    on_open: Callback<Release>,
) -> impl IntoView {
    let sort = RwSignal::new("newest".to_string());
    let votes = feed(move |page| {
        let sort = sort.get_untracked();
        async move { bridge::profile_release_votes(profile_id, page, &sort).await }
    });
    votes.reset();
    let preview = StoredValue::new(preview);
    // Пока первая страница едет (и порядок не трогали) — превью профиля.
    let shown = Signal::derive(move || {
        let loaded = votes.items.get();
        if loaded.is_empty() && votes.loading.get() && sort.get() == "newest" {
            preview.get_value()
        } else {
            loaded
        }
    });
    view! {
        <div class="stack profile-votes">
            <crate::components::MenuButton
                label=Signal::derive(move || {
                    VOTE_SORTS
                        .iter()
                        .find(|(id, _)| *id == sort.get())
                        .map(|(_, label)| (*label).to_string())
                        .unwrap_or_default()
                })
                items=Signal::derive(|| {
                    VOTE_SORTS
                        .iter()
                        .map(|(id, label)| crate::components::MenuItem::new(id, label))
                        .collect()
                })
                on_pick=Callback::new(move |id: String| {
                    if id != sort.get_untracked() {
                        sort.set(id);
                        votes.reset();
                    }
                })
                selected=Signal::derive(move || Some(sort.get()))
                kind=crate::components::ButtonKind::Chip
                anchor="profile-votes-sort"
            />
            {move || view! { <VoteRows items=shown.get() on_open=on_open /> }}
            <Show when=move || !votes.failure.with(|value| value.is_empty())>
                <ErrorState message=votes.failure on_retry=Callback::new(move |()| votes.reset()) />
            </Show>
            <Show when=move || !votes.loading.get() && votes.failure.with(|value| value.is_empty()) && shown.with(|value| value.is_empty())>
                <EmptyState compact=true title="Таких оценок нет" hint="С этим порядком у человека нет оценённых релизов." />
            </Show>
            <LoadMore
                more=Signal::derive(move || votes.has_more())
                loading=Signal::derive(move || votes.loading.get() && shown.with(|value| value.is_empty()))
                on_more=Callback::new(move |()| votes.more())
            />
        </div>
    }
}

/// Комментарии профиля — к релизам и к коллекциям, переключателем.
///
/// Комментарии одного релиза собраны в одну карточку (2026-11-22, третий
/// вид): слева постер, справа название и под ним все реплики человека к
/// этому релизу — текст «облаком», под ним тихой строкой дата, серия,
/// голоса и «Ответить». Раньше каждый комментарий нёс свой постер и своё
/// название, и три реплики к одному релизу давали три одинаковые шапки.
/// Аватара и имени автора в реплике нет: вся вкладка его.
#[component]
pub fn ProfileComments(profile_id: i64) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let proxy = expect_context::<ProxyBase>().0;
    let target = RwSignal::new("release".to_string());
    let comments = feed(move |page| {
        let kind = target.get_untracked();
        async move { bridge::profile_comments(profile_id, &kind, page).await }
    });
    comments.reset();
    let threads = Memo::new(move |_| comment_threads(&comments.items.get()));
    view! {
        <div class="stack">
            <crate::components::Segmented
                items=Signal::derive(|| vec![
                    ("release".to_string(), "К релизам".to_string()),
                    ("collection".to_string(), "К коллекциям".to_string()),
                ])
                active=Signal::derive(move || target.get())
                on_select=Callback::new(move |picked: String| {
                    if picked != target.get_untracked() {
                        target.set(picked);
                        comments.reset();
                    }
                })
                label="Комментарии к чему"
            />
            <div class="comment-list profile-comments">
                <For
                    each=move || threads.get()
                    key=|thread| (thread.first, thread.comments.len())
                    children=move |thread| {
                        let release = thread.release.clone();
                        let count = thread.comments.len();
                        let of = match &release {
                            Some(release) => crate::nav::Discussion::Release(release.id),
                            // Номера коллекции в ответе нет: голос, правка и
                            // удаление его не требуют, а ответ — требует.
                            None => crate::nav::Discussion::Collection(0),
                        };
                        let can_reply = release.is_some();
                        let poster = release.clone().map(|release| {
                            let open = release.clone();
                            let letter = release.letter();
                            let image = release.image.clone();
                            let title = release.title();
                            view! {
                                <button
                                    class="poster profile-comment-poster"
                                    type="button"
                                    aria-label=format!("Открыть «{title}»")
                                    on:click=move |_| nav.open_release(open.clone())
                                >
                                    {move || match (proxy.get(), image.clone()) {
                                        (Some(base), Some(url)) => {
                                            let src = bridge::image(&Some(base), &url, 240);
                                            view! { <FadeImage src=src /> }.into_any()
                                        }
                                        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                                    }}
                                </button>
                            }
                        });
                        view! {
                            <article class="profile-thread">
                                {poster}
                                <div class="profile-thread-body">
                                    {release.map(|release| {
                                        let title = release.title();
                                        view! {
                                            <header class="profile-thread-head">
                                                <button
                                                    class="profile-comment-target"
                                                    type="button"
                                                    on:click=move |_| nav.open_release(release.clone())
                                                >
                                                    {title}
                                                </button>
                                                {(count > 1).then(|| view! {
                                                    <span class="profile-thread-count">
                                                        {counted(count as i64, "комментарий", "комментария", "комментариев")}
                                                    </span>
                                                })}
                                            </header>
                                        }
                                    })}
                                    {thread
                                        .comments
                                        .into_iter()
                                        .map(|comment| view! {
                                            <div class="profile-comment">
                                                <crate::release_blocks::CommentCard comment=comment of=of can_reply=can_reply />
                                            </div>
                                        })
                                        .collect_view()}
                                </div>
                            </article>
                        }
                    }
                />
            </div>
            <Show when=move || !comments.failure.with(|value| value.is_empty())>
                <ErrorState message=comments.failure on_retry=Callback::new(move |()| comments.reset()) />
            </Show>
            <Show when=move || !comments.loading.get() && comments.failure.with(|value| value.is_empty()) && comments.items.with(|value| value.is_empty())>
                <EmptyState compact=true title="Комментариев пока нет" hint="Здесь появятся комментарии этого человека." />
            </Show>
            <LoadMore
                more=Signal::derive(move || comments.has_more())
                loading=comments.loading
                on_more=Callback::new(move |()| comments.more())
            />
        </div>
    }
}

/// Комментарии одного релиза вместе.
#[derive(Clone, PartialEq)]
struct Thread {
    /// Номер первого комментария — ключ карточки.
    first: i64,
    release: Option<Release>,
    comments: Vec<bridge::Comment>,
}

/// Собирает комментарии в карточки по релизу, сохраняя порядок ленты: место
/// карточки — по её самому свежему комментарию. Комментарии к коллекциям
/// (релиза нет, номера коллекции тоже) — каждый своей карточкой.
fn comment_threads(items: &[bridge::Comment]) -> Vec<Thread> {
    let mut threads: Vec<Thread> = Vec::new();
    for comment in items {
        let release_id = comment.release.as_ref().map(|release| release.id);
        let found = release_id.and_then(|id| {
            threads.iter().position(|thread| {
                thread
                    .release
                    .as_ref()
                    .is_some_and(|release| release.id == id)
            })
        });
        match found {
            Some(index) => threads[index].comments.push(comment.clone()),
            None => threads.push(Thread {
                first: comment.id,
                release: comment.release.clone(),
                comments: vec![comment.clone()],
            }),
        }
    }
    threads
}

/// Что сказать, когда заявка не прошла.
pub fn friend_problem(kind: &str) -> &'static str {
    match kind {
        "friend_you_blocked" => "Вы заблокировали этот профиль — сначала разблокируйте.",
        "friend_blocked_you" => "Этот человек вас заблокировал.",
        "friend_limit" => "У вас уже максимум друзей.",
        "friend_target_limit" => "У этого человека уже максимум друзей.",
        "friend_disallowed" => "Этот человек не принимает заявки в друзья.",
        "friend_request_limit" => "Слишком много заявок — попробуйте позже.",
        _ => "Не получилось — попробуйте ещё раз.",
    }
}

/// Дружба и чёрный список на чужом профиле (`docs/SOCIAL.md`, §3). Кнопка
/// говорит то, что сделает: «В друзья», «Принять заявку», «Отозвать
/// заявку»; удаление из друзей и блокировка — через подтверждение.
#[component]
pub fn FriendActions(
    profile_id: i64,
    relation: RwSignal<String>,
    blocked: RwSignal<bool>,
    /// Не принимает заявки — кнопки «В друзья» нет, есть объяснение.
    disallowed: bool,
    /// Нас заблокировали — дружить нельзя, блокировать в ответ можно.
    me_blocked: bool,
) -> impl IntoView {
    let account = expect_context::<crate::shell::Account>().0;
    let toasts = expect_context::<crate::components::Toasts>();
    let busy = RwSignal::new(false);
    // Что подтверждаем: «unfriend» или «block».
    let confirm = RwSignal::new(None::<&'static str>);
    // Подтверждение забирает фокус на «Отмена» (безопасный выбор), Escape
    // закрывает его — иначе читалка не объявит вопрос, а клавиатура
    // останется на кнопке, которая его открыла (`focus-management`).
    let cancel_button = NodeRef::<leptos::html::Button>::new();
    Effect::new(move |_| {
        if confirm.with(|value| value.is_some()) {
            queue_microtask(move || {
                if let Some(button) = cancel_button.get_untracked() {
                    let _ = button.focus();
                }
            });
        }
    });

    let signed = move || {
        if account.with_untracked(|value| value.is_some()) {
            true
        } else {
            toasts.need_sign_in("Друзья — после входа в аккаунт");
            false
        }
    };

    let send = move || {
        if !signed() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            match bridge::friend_request_send(profile_id).await {
                Ok(outcome) => {
                    let confirmed = outcome == "confirmed";
                    let _ = relation.try_set(if confirmed { "friend" } else { "outgoing" }.into());
                    toasts.show(
                        if confirmed {
                            "Теперь вы друзья"
                        } else {
                            "Заявка отправлена"
                        },
                        None,
                    );
                }
                Err(error) if error.kind == "not_signed_in" => {
                    toasts.need_sign_in("Друзья — после входа в аккаунт")
                }
                Err(error) => toasts.show(friend_problem(&error.kind), None),
            }
            let _ = busy.try_set(false);
        });
    };

    let remove = move |what: &'static str| {
        confirm.set(None);
        busy.set(true);
        leptos::task::spawn_local(async move {
            match bridge::friend_request_remove(profile_id).await {
                Ok(_) => {
                    let _ = relation.try_set("none".into());
                    toasts.show(what, None);
                }
                Err(error) => toasts.failure("Не получилось", &error),
            }
            let _ = busy.try_set(false);
        });
    };

    let decline = move || {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match bridge::friend_request_hide(profile_id).await {
                Ok(()) => {
                    let _ = relation.try_set("none".into());
                    toasts.show("Заявка отклонена", None);
                }
                Err(error) => toasts.failure("Не получилось", &error),
            }
            let _ = busy.try_set(false);
        });
    };

    let set_block = move |on: bool| {
        confirm.set(None);
        if !signed() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            match bridge::set_blocked(profile_id, on).await {
                Ok(()) => {
                    let _ = blocked.try_set(on);
                    if on {
                        // Блокировка рвёт дружбу и заявки — так у оригинала.
                        let _ = relation.try_set("none".into());
                    }
                    toasts.show(
                        if on {
                            "Профиль заблокирован"
                        } else {
                            "Профиль разблокирован"
                        },
                        None,
                    );
                }
                Err(error) => toasts.failure("Не получилось", &error),
            }
            let _ = busy.try_set(false);
        });
    };

    view! {
        <div class="friend-actions" data-relation=move || relation.get()>
            {move || {
                if blocked.get() {
                    return view! {
                        <span class="muted">"Вы заблокировали этот профиль."</span>
                    }.into_any();
                }
                match relation.get().as_str() {
                    "friend" => view! {
                        <span class="chip friend-chip">"В друзьях"</span>
                    }.into_any(),
                    "outgoing" => view! {
                        <span class="chip">"Заявка отправлена"</span>
                        <button class="btn btn--ghost" type="button" disabled=move || busy.get()
                            on:click=move |_| remove("Заявка отозвана")>
                            "Отозвать заявку"
                        </button>
                    }.into_any(),
                    "incoming" => view! {
                        <button class="btn btn--secondary" type="button" disabled=move || busy.get()
                            on:click=move |_| send()>
                            "Принять заявку"
                        </button>
                        <button class="btn btn--ghost" type="button" disabled=move || busy.get()
                            on:click=move |_| decline()>
                            "Отклонить"
                        </button>
                    }.into_any(),
                    _ if me_blocked => view! {
                        <span class="muted">"Этот человек вас заблокировал."</span>
                    }.into_any(),
                    _ if disallowed => view! {
                        <span class="muted">"Не принимает заявки в друзья."</span>
                    }.into_any(),
                    // Тональная: главного действия на экране профиля нет
                    // (DESIGN.md версии 2, «Профиль»).
                    _ => view! {
                        <button class="btn btn--secondary" type="button" disabled=move || busy.get()
                            on:click=move |_| send()>
                            "В друзья"
                        </button>
                    }.into_any(),
                }
            }}
            // Редкое и необратимое — в меню «⋯», а не кнопкой рядом с
            // «В друзья» (`docs/SOCIAL.md`, §3).
            <span class="friend-block">
                <crate::release::ActionMenu
                    label="Ещё действия с профилем"
                    items=Signal::derive(move || {
                        let mut items = Vec::new();
                        if relation.get() == "friend" && !blocked.get() {
                            items.push(crate::components::MenuItem::new("unfriend", "Удалить из друзей"));
                        }
                        items.push(if blocked.get() {
                            crate::components::MenuItem::new("unblock", "Разблокировать")
                        } else {
                            crate::components::MenuItem::new("block", "Заблокировать")
                        });
                        items
                    })
                    on_pick=Callback::new(move |picked: String| match picked.as_str() {
                        "unblock" => set_block(false),
                        "block" => {
                            if signed() {
                                confirm.set(Some("block"));
                            }
                        }
                        _ => confirm.set(Some("unfriend")),
                    })
                    anchor="profile-actions"
                />
            </span>
            <Show when=move || confirm.with(|value| value.is_some())>
                <div
                    class="comment-confirm"
                    role="alertdialog"
                    aria-label="Подтверждение"
                    on:keydown=move |event: web_sys::KeyboardEvent| {
                        if event.key() == "Escape" {
                            event.prevent_default();
                            confirm.set(None);
                        }
                    }
                >
                    <span>{move || match confirm.get() {
                        Some("block") => "Заблокировать? Этот человек не сможет отвечать вам и звать в друзья, дружба прервётся.",
                        _ => "Удалить из друзей?",
                    }}</span>
                    <button class="btn btn--danger" type="button" on:click=move |_| {
                        match confirm.get_untracked() {
                            Some("block") => set_block(true),
                            _ => remove("Удалено из друзей"),
                        }
                    }>
                        {move || if confirm.get() == Some("block") { "Заблокировать" } else { "Удалить" }}
                    </button>
                    <button class="btn btn--ghost" type="button" node_ref=cancel_button
                        on:click=move |_| confirm.set(None)>"Отмена"</button>
                </div>
            </Show>
        </div>
    }
}

/// Заявки в друзья на своём профиле: входящие — «Принять» и «Отклонить»,
/// исходящие — «Отозвать». Блока нет, пока заявок нет.
#[component]
pub fn FriendRequestsBlock(on_open: Callback<i64>) -> impl IntoView {
    let toasts = expect_context::<crate::components::Toasts>();
    let incoming = RwSignal::new(Vec::<bridge::Profile>::new());
    let outgoing = RwSignal::new(Vec::<bridge::Profile>::new());
    let failed = RwSignal::new(false);
    // Строки, по которым запрос в полёте: второе нажатие «Принять» не
    // шлёт второй запрос (`prevent-double-submit`).
    let busy = RwSignal::new(Vec::<i64>::new());
    let load = move || {
        let _ = failed.try_set(false);
        leptos::task::spawn_local(async move {
            match bridge::friend_requests("incoming", 0).await {
                Ok(page) => {
                    let _ = incoming.try_set(page.content);
                }
                Err(_) => {
                    let _ = failed.try_set(true);
                }
            }
            if let Ok(page) = bridge::friend_requests("outgoing", 0).await {
                let _ = outgoing.try_set(page.content);
            }
        });
    };
    load();
    let drop_from = move |list: RwSignal<Vec<bridge::Profile>>, id: i64| {
        let _ = list.try_update(|items| items.retain(|profile| profile.id != id));
    };
    let act = move |id: i64, kind: &'static str| {
        if busy.get_untracked().contains(&id) {
            return;
        }
        busy.update(|list| list.push(id));
        leptos::task::spawn_local(async move {
            let done = match kind {
                "accept" => bridge::friend_request_send(id).await.map(|_| ()),
                "decline" => bridge::friend_request_hide(id).await,
                _ => bridge::friend_request_remove(id).await.map(|_| ()),
            };
            match done {
                Ok(()) => {
                    drop_from(if kind == "cancel" { outgoing } else { incoming }, id);
                    toasts.show(
                        match kind {
                            "accept" => "Теперь вы друзья",
                            "decline" => "Заявка отклонена",
                            _ => "Заявка отозвана",
                        },
                        None,
                    );
                }
                Err(error) => toasts.failure("Не получилось", &error),
            }
            let _ = busy.try_update(|list| list.retain(|other| *other != id));
        });
    };
    let row = move |profile: bridge::Profile, incoming_side: bool| {
        let id = profile.id;
        let login = profile.login.clone();
        view! {
            <li class="friend-request">
                <button class="friend-request-who" type="button" on:click=move |_| on_open.run(id)>
                    <Avatar name=login.clone() src=profile.avatar.clone() width=72 />
                    <span>{login.clone()}</span>
                </button>
                {if incoming_side {
                    view! {
                        // Строк может быть много — главное действие экрана
                        // не повторяется в каждой (DESIGN.md «Кнопка»).
                        <button class="btn btn--secondary" type="button"
                            disabled=move || busy.get().contains(&id)
                            on:click=move |_| act(id, "accept")>"Принять"</button>
                        <button class="btn btn--ghost" type="button"
                            disabled=move || busy.get().contains(&id)
                            on:click=move |_| act(id, "decline")>"Отклонить"</button>
                    }.into_any()
                } else {
                    view! {
                        <button class="btn btn--ghost" type="button"
                            disabled=move || busy.get().contains(&id)
                            on:click=move |_| act(id, "cancel")>"Отозвать"</button>
                    }.into_any()
                }}
            </li>
        }
    };
    view! {
        <Show when=move || failed.get()>
            <ErrorState
                title="Заявки в друзья не загрузились"
                message="Проверьте интернет и попробуйте ещё раз."
                on_retry=Callback::new(move |()| load())
            />
        </Show>
        <Show when=move || !incoming.with(|value| value.is_empty()) || !outgoing.with(|value| value.is_empty())>
            <section class="friend-requests" aria-label="Заявки в друзья">
                <Show when=move || !incoming.with(|value| value.is_empty())>
                    <h3 class="section-subtitle">{move || format!("Хотят дружить: {}", incoming.with(|value| value.len()))}</h3>
                    <ul class="friend-request-list">
                        <For each=move || incoming.get() key=|profile| profile.id
                            children=move |profile| row(profile, true) />
                    </ul>
                </Show>
                <Show when=move || !outgoing.with(|value| value.is_empty())>
                    <h3 class="section-subtitle">{move || format!("Ваши заявки: {}", outgoing.with(|value| value.len()))}</h3>
                    <ul class="friend-request-list">
                        <For each=move || outgoing.get() key=|profile| profile.id
                            children=move |profile| row(profile, false) />
                    </ul>
                </Show>
            </section>
        </Show>
    }
}
