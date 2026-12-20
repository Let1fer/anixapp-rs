//! Блоки «Обзора», которых нет больше нигде.
//!
//! Вынесены из `overview.rs`, чтобы сам экран остался списком блоков и его
//! порядок читался с одного взгляда: витрина, плитки, рекомендации,
//! обсуждают, смотрят сейчас, коллекции недели, комментарии недели — тот же
//! порядок, что у оригинала (`fragment_discover`).
//!
//! Здесь же экран «Показать все»: полка — тупик, пока за ней нет полной
//! выдачи.

use leptos::prelude::*;

use crate::components::FadeImage;
use crate::components::Rail;

use crate::bridge::{self, Collection, Comment, Release};
use crate::components::{
    Avatar, Badge, ErrorState, ReleaseCard, ReleaseGrid, SectionHeader, SkeletonGrid, counted,
    grouped,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{Nav, ShelfKind, Tab};
use crate::screen::ScrollMetrics;
use crate::shell::Commands;

/// Запас предзагрузки — две высоты экрана, как в каталоге.
const PREFETCH_SCREENS: f64 = 2.0;

// ── «Коллекции недели» ────────────────────────────────────────────────────

/// Компактная карточка коллекции для полки «Обзора».
///
/// В оригинале это `discover_collections_week` — карточки 320×174 с
/// названием прямо на обложке. Карточка раздела «Коллекции» сюда не
/// годится: там папка с язычком и подписью автора под обложкой, и в полке
/// она вдвое выше соседей.
#[component]
fn WeekCollectionCard(collection: Collection, on_open: Callback<Collection>) -> impl IntoView {
    let proxy = expect_context::<bridge::ProxyBase>().0;
    let open = collection.clone();
    let title = collection.title.clone();
    let letter = title.chars().next().unwrap_or('?').to_string();
    let image = collection.image.clone();
    let favorites = collection.favorites_count;

    view! {
        <button
            class="week-collection"
            type="button"
            on:click=move |_| on_open.run(open.clone())
        >
            <span class="cover">
                {move || match (proxy.get(), image.clone()) {
                    (Some(base), Some(url)) => {
                        let src = bridge::image(&Some(base), &url, 480);
                        view! { <FadeImage src=src /> }.into_any()
                    }
                    _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                }}
                <Show when=move || { favorites > 0 }>
                    <span class="collection-chips">
                        <span class="collection-chip">
                            <Icon name="star" filled=true size=IconSize::Xs />
                            {grouped(favorites)}
                        </span>
                    </span>
                </Show>
                <span class="week-collection-name">{title.clone()}</span>
            </span>
        </button>
    }
}

/// От этой ширины у «Коллекций» есть свой пункт в рейке (`shell.rs`).
const DESK_QUERY: &str = "(min-width: 720px)";

/// Переход в «Коллекции» из «Обзора».
///
/// На десктопе — в сам раздел, как «Расписание» рядом: у него свой пункт
/// рейки и свой корневой экран, и вложенная копия поверх «Обзора» жила бы
/// отдельно — со своим порядком и прокруткой, при отмеченном «Обзоре».
/// На телефоне пункта нет, и раздел открывается вложенным экраном.
fn go_collections(nav: Nav, desk: bool) {
    if desk {
        nav.select(Tab::Collections);
    } else {
        nav.open_collections();
    }
}

/// Полка «Коллекции недели».
#[component]
pub fn WeekCollections(collections: RwSignal<Vec<Collection>>) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let desk = crate::catalog::media_signal(DESK_QUERY);
    view! {
        <Show when=move || !collections.with(|value| value.is_empty())>
            <SectionHeader
                title="Коллекции недели"
                subtitle="Популярные подборки за последние семь дней"
                action="Показать все"
                on_action=Callback::new(move |()| go_collections(nav, desk.get_untracked()))
            />
            <Rail keep="overview-week-collections" kind="wide">
                <For
                    each=move || collections.get()
                    key=|collection| collection.id
                    children=move |collection| {
                        view! {
                            <span class="rail-card rail-card--wide">
                                <WeekCollectionCard
                                    collection=collection
                                    on_open=Callback::new(move |collection| {
                                        nav.open_collection(collection)
                                    })
                                />
                            </span>
                        }
                    }
                />
            </Rail>
        </Show>
    }
}

// ── «Комментарии недели» ──────────────────────────────────────────────────

/// Пузырь комментария: аватар, логин с бейджами, ссылка на релиз, текст.
///
/// Только чтение: голоса показываем пилюлей, но нажать их нельзя — записи
/// комментариев у нас нет вовсе (`docs/UX-AUDIT.md`, 2.11).
#[component]
fn CommentBubble(comment: Comment) -> impl IntoView {
    let nav = expect_context::<Nav>();
    // Автора у комментария может не быть вовсе: профиль удалили, а
    // комментарий остался. Тогда вместо логина — объяснение, а не пустота.
    let author = comment.profile.clone();
    let login = author
        .as_ref()
        .map(|author| author.login.clone())
        .filter(|login| !login.is_empty())
        .unwrap_or_else(|| "профиль удалён".to_string());
    let avatar = author.as_ref().and_then(|author| author.avatar.clone());
    let badge = author.as_ref().and_then(|author| author.badge_name.clone());
    let verified = author.as_ref().is_some_and(|author| author.is_verified);
    let release = comment.release.clone();
    let release_title = release.as_ref().map(|release| release.title());
    let linked = release.is_some();
    let message = comment.message.clone();
    let votes = comment.vote_count;
    let when = ago_local(comment.timestamp);
    // Спойлер прячется под плашкой, а не вырезается: решает читатель.
    let hidden = RwSignal::new(comment.is_spoiler);

    view! {
        <article class="week-comment">
            <Avatar name=login.clone() src=avatar.clone() width=84 />
            <div class="week-comment-body">
                <div class="week-comment-head">
                    <span class="week-comment-login">{login}</span>
                    <Show when=move || verified>
                        <span class="week-comment-verified" title="Проверенный профиль">
                            <Icon name="check" size=IconSize::Xs />
                        </span>
                    </Show>
                    {badge.clone().map(|name| view! { <Badge label=name /> })}
                    <Show when=move || linked>
                        <span class="week-comment-to">"к релизу"</span>
                    </Show>
                </div>

                {release
                    .map(|found| {
                        let title = release_title.clone().unwrap_or_default();
                        view! {
                            <button
                                class="week-comment-release"
                                type="button"
                                on:click=move |_| nav.open_release(found.clone())
                            >
                                <span class="week-comment-release-title">{title}</span>
                                <Icon name="caret-right" size=IconSize::Sm />
                            </button>
                        }
                    })}

                <Show when=move || hidden.get()>
                    <button
                        class="week-comment-spoiler"
                        type="button"
                        on:click=move |_| hidden.set(false)
                    >
                        "Может быть спойлер — показать"
                    </button>
                </Show>
                <Show when=move || !hidden.get()>
                    <p class="week-comment-text">{message.clone()}</p>
                </Show>

                <div class="week-comment-foot">
                    <span class="week-comment-date">{when.clone()}</span>
                    <span class="week-comment-votes" class:comment-votes--up=move || { votes > 0 }>
                        {grouped(votes)}
                    </span>
                </div>
            </div>
        </article>
    }
}

/// Блок «Комментарии недели».
#[component]
pub fn WeekComments(comments: RwSignal<Vec<Comment>>) -> impl IntoView {
    view! {
        <Show when=move || !comments.with(|value| value.is_empty())>
            <SectionHeader
                title="Комментарии недели"
                subtitle="О чём говорят на страницах релизов"
            />
            <div class="week-comment-list">
                <For
                    each=move || comments.get()
                    key=|comment| comment.id
                    children=move |comment| view! { <CommentBubble comment=comment /> }
                />
            </div>
        </Show>
    }
}

// ── плитки быстрого перехода ──────────────────────────────────────────────

/// Быстрые ссылки «Обзора»: чипы со значком слева в одну прокручиваемую
/// строку (DESIGN.md, «Чип») — и на телефоне, и на десктопе.
///
/// Четыре из пяти плиток оригинала: «Фильтр» у нас не раздел, а панель
/// внутри каталога. Имена классов `overview-tiles` / `overview-tile` остались
/// от плиток 2×2 — это зацепки самопроверки.
#[component]
pub fn QuickTiles() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let desk = crate::catalog::media_signal(DESK_QUERY);
    // Случайный релиз приезжает запросом, и пока он идёт, чип обязан
    // сказать об этом: иначе второе нажатие уходит вторым запросом.
    let rolling = RwSignal::new(false);
    let random = move || {
        if rolling.get_untracked() {
            return;
        }
        rolling.set(true);
        leptos::task::spawn_local(async move {
            if let Ok(Some(release)) = bridge::random_release().await {
                // Именно «случайным»: на экране релиза тогда есть кнопка
                // «Ещё случайный», и второй бросок не удлиняет стек.
                nav.open_random_release(release);
            }
            // После `await` — только `try_set`: экран мог уйти вместе со
            // своими сигналами, пока шёл ответ (CLAUDE.md).
            let _ = rolling.try_set(false);
        });
    };

    view! {
        <div class="overview-tiles" role="group" aria-label="Быстрый переход">
            // «Популярное» — вложенный экран, а не раздел панели: так же
            // устроен оригинал (плитка открывает `fragment_top_tabs` поверх
            // стека). Первой, как и там.
            <button
                class="chip chip--button chip--icon overview-tile"
                type="button"
                on:click=move |_| nav.open_popular()
            >
                <Icon name="fire" size=IconSize::Md />
                <span>"Популярное"</span>
            </button>
            <button
                class="chip chip--button chip--icon overview-tile"
                type="button"
                on:click=move |_| nav.select(Tab::Schedule)
            >
                <Icon name="calendar-blank" size=IconSize::Md />
                <span>"Расписание"</span>
            </button>
            <button
                class="chip chip--button chip--icon overview-tile"
                type="button"
                on:click=move |_| go_collections(nav, desk.get_untracked())
            >
                <Icon name="stack" size=IconSize::Md />
                <span>"Коллекции"</span>
            </button>
            <button
                class="chip chip--button chip--icon overview-tile"
                type="button"
                data-random="overview"
                disabled=move || rolling.get()
                on:click=move |_| random()
            >
                <Icon name="shuffle" size=IconSize::Md />
                <span>"Случайный"</span>
            </button>
        </div>
    }
}

// ── экран «Показать все» ──────────────────────────────────────────────────

/// Полка «Обзора» целиком: сетка карточек с догрузкой по прокрутке.
///
/// Полка здесь одна — «Смотрят сейчас»: только у неё за пятью карточками
/// есть продолжение (`ShelfKind`). Экран всё равно берёт вид полки
/// параметром: заголовок и подзаголовок он берёт оттуда, и следующая
/// страничная полка не потребует второго экрана.
#[component]
pub fn ShelfScreen(kind: ShelfKind) -> impl IntoView {
    let nav = expect_context::<Nav>();

    let releases = RwSignal::new(Vec::<Release>::new());
    let page = RwSignal::new(0_i64);
    let has_more = RwSignal::new(true);
    let loading = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    let requested = RwSignal::new(false);
    // Номер поколения: перезагрузка делает летящий запрос устаревшим —
    // его страницу нельзя дописывать в начатую заново выдачу.
    let generation = StoredValue::new(0_u32);

    let load = move || {
        // Читаем тоже осторожно: `load` зовут эффекты прокрутки, а экран
        // мог уйти «назад» вместе со своими сигналами.
        let (Some(busy), Some(more)) = (loading.try_get_untracked(), has_more.try_get_untracked())
        else {
            return;
        };
        if busy || (!more && requested.get_untracked()) {
            return;
        }
        let _ = loading.try_set(true);
        let _ = requested.try_set(true);
        let _ = failure.try_set(String::new());
        let next = page.get_untracked();
        let mine = generation.get_value();
        leptos::task::spawn_local(async move {
            let answer = match kind {
                ShelfKind::WatchingNow => bridge::watching_now(next).await,
            };
            if generation.try_get_value() != Some(mine) {
                return;
            }
            match kind {
                ShelfKind::WatchingNow => match answer {
                    Ok(result) => {
                        // Дописываем вниз и не подменяем показанное: в WebKit
                        // нет scroll anchoring.
                        let _ = releases.try_update(|list| list.extend(result.content));
                        let _ = has_more.try_set(result.has_more);
                        let _ = page.try_set(next + 1);
                    }
                    Err(error) => {
                        let _ = failure.try_set(error.human());
                    }
                },
            }
            let _ = loading.try_set(false);
        });
    };

    let reload = move || {
        let _ = generation.try_update_value(|value| *value += 1);
        let _ = releases.try_set(Vec::new());
        let _ = page.try_set(0);
        let _ = has_more.try_set(true);
        // Летящий запрос устарел и `loading` сам не снимет — а с ним
        // `load` ниже вышел бы, ничего не запросив.
        let _ = loading.try_set(false);
        let _ = requested.try_set(false);
        load();
    };
    expect_context::<Commands>().on_refresh(reload);

    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load();
        }
    });

    // Догрузка по прокрутке самого экрана — тем же способом, что в каталоге:
    // считаем расстояние до конца, а не факт видимости маркера.
    if let Some(ScrollMetrics(metrics)) = use_context::<ScrollMetrics>() {
        Effect::new(move |_| {
            let (top, height, total) = metrics.get();
            // Упавшую страницу прокрутка не повторяет — только кнопка.
            if height > 0.0
                && total - top - height < height * PREFETCH_SCREENS
                && failure.try_with_untracked(String::is_empty) == Some(true)
            {
                load();
            }
        });
    }

    view! {
        <div class="stack shelf">
            <SectionHeader
                title=kind.title()
                subtitle=match kind {
                    ShelfKind::WatchingNow => "Что открывают прямо сейчас",
                }

            />

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState message=failure on_retry=Callback::new(move |()| load()) />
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

            <Show when=move || !has_more.get() && !releases.with(|value| value.is_empty())>
                <p class="muted">"Это конец выдачи."</p>
            </Show>
        </div>
    }
}

// ── даты ──────────────────────────────────────────────────────────────────

/// Относительная дата комментария в местном времени.
fn ago_local(timestamp: i64) -> String {
    let date = js_sys::Date::new_0();
    let now = (date.get_time() / 1000.0) as i64;
    // `getTimezoneOffset` считает в минутах и в обратную сторону: у Москвы
    // он −180. Нам нужен сдвиг вперёд, поэтому знак меняем.
    let offset = -(date.get_timezone_offset() as i64) * 60;
    ago(timestamp, now, offset)
}

/// «только что», «5 минут назад», «3 дня назад», дальше — сама дата.
///
/// Неделя — предел относительности: «14 дней назад» человек всё равно
/// переводит в дату, а «12 сентября» читается сразу.
fn ago(timestamp: i64, now: i64, offset: i64) -> String {
    let diff = (now - timestamp).max(0);
    if diff < 60 {
        return "только что".to_string();
    }
    if diff < 3600 {
        return format!("{} назад", counted(diff / 60, "минуту", "минуты", "минут"));
    }
    if diff < 86_400 {
        return format!("{} назад", counted(diff / 3600, "час", "часа", "часов"));
    }
    if diff < 7 * 86_400 {
        return format!("{} назад", counted(diff / 86_400, "день", "дня", "дней"));
    }
    let (year, month, day) = civil(timestamp + offset);
    let (now_year, _, _) = civil(now + offset);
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
    let name = MONTHS[(month as usize).clamp(1, 12) - 1];
    if year == now_year {
        format!("{day} {name}")
    } else {
        format!("{day} {name} {year}")
    }
}

/// Год, месяц и день по секундам эпохи.
///
/// Считаем сами, а не через `Date`: правило чистое, и на нём держится тест,
/// который бегает за миллисекунды. Алгоритм — `civil_from_days` Говарда
/// Хиннанта: эра в 400 лет, год начинается с марта.
fn civil(seconds: i64) -> (i64, i64, i64) {
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let marched = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * marched + 2) / 5 + 1;
    let month = if marched < 10 {
        marched + 3
    } else {
        marched - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::{ago, civil};

    const DAY: i64 = 86_400;

    #[test]
    fn civil_matches_known_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        // 2026-09-12T00:00:00Z.
        assert_eq!(civil(1_789_171_200), (2026, 9, 12));
        // Високосный день.
        assert_eq!(civil(1_709_164_800), (2024, 2, 29));
    }

    #[test]
    fn ago_speaks_in_words() {
        let now = 1_789_171_200;
        assert_eq!(ago(now, now, 0), "только что");
        assert_eq!(ago(now - 59, now, 0), "только что");
        assert_eq!(ago(now - 60, now, 0), "1 минуту назад");
        assert_eq!(ago(now - 120, now, 0), "2 минуты назад");
        assert_eq!(ago(now - 3600, now, 0), "1 час назад");
        assert_eq!(ago(now - 5 * 3600, now, 0), "5 часов назад");
        assert_eq!(ago(now - 2 * DAY, now, 0), "2 дня назад");
    }

    #[test]
    fn older_than_week_shows_the_date() {
        let now = 1_789_171_200;
        assert_eq!(ago(now - 8 * DAY, now, 0), "4 сентября");
        // Другой год называется вместе с числом: «4 сентября» о прошлом
        // годе — неправда.
        assert_eq!(ago(now - 400 * DAY, now, 0), "8 августа 2025");
    }

    /// Будущее время сервера не должно превращаться в «-3 минуты назад».
    #[test]
    fn future_is_just_now() {
        let now = 1_789_171_200;
        assert_eq!(ago(now + 600, now, 0), "только что");
    }
}
