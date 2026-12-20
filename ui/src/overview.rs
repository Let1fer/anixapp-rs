//! Обзор и Расписание.
//!
//! Обзор — витрина (DESIGN.md, «Обзор»): быстрые ссылки чипами,
//! «Продолжить просмотр», «Интересное» каруселью, «Популярное», рекомендации,
//! обсуждают, смотрят сейчас, коллекции недели, комментарии недели. Блоки независимы: каждый появляется, когда пришли
//! его данные, и упавший запрос не гасит соседей.
//!
//! Рекомендации — единственный блок со входом: анонимно API отвечает 401,
//! и тогда блока нет вовсе. Это не ошибка и в лог как ошибка не идёт.
//!
//! Расписание — единственная полка, которая наполнена всегда: один запрос
//! без параметров и без входа. День недели выбран сегодняшний.

use leptos::prelude::*;

use crate::components::FadeImage;
use crate::components::Rail;
use crate::components::arrive_on_mount;
use crate::icon::{Icon, IconSize};

use crate::bridge::{self, Banner, Collection, Comment, Release, Schedule, Unfinished};
use crate::components::{
    EmptyState, ErrorState, Hint, ReleaseCard, SectionHeader, SkeletonBanners, SkeletonRail,
    SkeletonSchedule,
};
use crate::nav::{Nav, ShelfKind, Tab};
use crate::overview_blocks::{QuickTiles, WeekCollections, WeekComments};
use crate::shell::{Account, Auth, Commands};

/// Дни недели: ключ ответа и подпись.
const DAYS: [(&str, &str); 7] = [
    ("monday", "Понедельник"),
    ("tuesday", "Вторник"),
    ("wednesday", "Среда"),
    ("thursday", "Четверг"),
    ("friday", "Пятница"),
    ("saturday", "Суббота"),
    ("sunday", "Воскресенье"),
];

#[component]
pub fn Overview() -> impl IntoView {
    let nav = expect_context::<Nav>();
    let proxy = expect_context::<bridge::ProxyBase>().0;

    let account = expect_context::<Account>().0;

    let banners = RwSignal::new(Vec::<Banner>::new());
    let discussing = RwSignal::new(Vec::<Release>::new());
    let watching = RwSignal::new(Vec::<Release>::new());
    let week_collections = RwSignal::new(Vec::<Collection>::new());
    let week_comments = RwSignal::new(Vec::<Comment>::new());
    let popular = RwSignal::new(Vec::<Release>::new());
    let recommended = RwSignal::new(Vec::<Release>::new());
    // Ответ на рекомендации пришёл и был успешным. Только тогда блок имеет
    // право показаться: отказ 401 — это «нет входа», а не «пусто».
    let recommended_ready = RwSignal::new(false);
    let loading = RwSignal::new(true);
    // У каждой полки свой признак «ответа ещё нет»: запросы идут разными
    // задачами и подряд, и общий `loading` снимал заготовку «Популярного»
    // в пустоту, а «Обсуждают» — по чужому ответу (ревью 2026-12-05).
    let discussing_pending = RwSignal::new(true);
    let watching_pending = RwSignal::new(true);
    let popular_pending = RwSignal::new(true);
    // Рекомендации спрашиваем только у вошедшего — и заготовка только у него.
    let recommended_pending = RwSignal::new(false);
    let failure = RwSignal::new(String::new());

    // Рекомендации — единственный блок со входом. При загрузке экрана они
    // приезжают вместе с остальным (`bridge::overview_hub`), а отдельным
    // запросом — когда вход появился позже. Зовём его, только когда вход
    // известен: анонимный поход за ними стоил бы 401 в логе на каждом
    // открытии «Обзора».
    // Зовётся и после `await` (ответ ядра без рекомендаций), поэтому сигналы
    // здесь читаются и пишутся через `try_*`.
    let load_recommended = move || {
        if account
            .try_with_untracked(|value| value.is_none())
            .unwrap_or(true)
        {
            return;
        }
        let _ = recommended_pending.try_set(true);
        leptos::task::spawn_local(async move {
            let answer = bridge::recommendations(0).await;
            let _ = recommended_pending.try_set(false);
            if let Ok(page) = answer {
                // После `await` — только `try_set`: экран мог уйти вместе со
                // своими сигналами, пока шёл ответ (CLAUDE.md).
                let _ = recommended.try_set(page.content);
                let _ = recommended_ready.try_set(true);
            }
        });
    };

    // Какие полки не загрузились. Пустая полка не появляется — но и молча
    // исчезать блоку нельзя: по 31 прогону самопроверки полок было то одна,
    // то две, то три, и «блока нет» от «запрос упал» не отличить. Оригинал
    // пустой блок объясняет; мы называем упавшие одной строкой с «Повторить».
    let failed = RwSignal::new(Vec::<&'static str>::new());
    let note = move |name: &'static str| {
        let _ = failed.try_update(|list| {
            if !list.contains(&name) {
                list.push(name);
            }
        });
    };

    let load = move || {
        loading.set(true);
        discussing_pending.set(true);
        watching_pending.set(true);
        popular_pending.set(true);
        failure.set(String::new());
        failed.set(Vec::new());
        // Рекомендации у вошедшего приезжают тем же ответом — заготовка
        // полки держится до него.
        if account.with_untracked(|value| value.is_some()) {
            recommended_pending.set(true);
        }
        leptos::task::spawn_local(async move {
            // Витрина, полки и недели — одним ответом ядра (`discover/hub`,
            // как в оригинале 11). Полки при этом независимы: блок, который
            // не приехал, называем в плашке, остальные показываем. После
            // `await` — только `try_set` (CLAUDE.md).
            let hub = match bridge::overview_hub().await {
                Ok(hub) => hub,
                Err(error) => {
                    let _ = failure.try_set(error.human());
                    bridge::OverviewHub::default()
                }
            };
            match hub.interesting {
                Some(found) => {
                    let _ = banners.try_set(found);
                }
                None => note("Интересное"),
            }
            match hub.discussing {
                Some(found) => {
                    let _ = discussing.try_set(found);
                }
                None => note("Обсуждают"),
            }
            let _ = discussing_pending.try_set(false);
            match hub.watching {
                Some(found) => {
                    let _ = watching.try_set(found);
                }
                None => note("Смотрят сейчас"),
            }
            let _ = watching_pending.try_set(false);
            match hub.collections {
                Some(found) => {
                    let _ = week_collections.try_set(found);
                }
                None => note("Коллекции недели"),
            }
            match hub.comments {
                Some(found) => {
                    let _ = week_comments.try_set(found);
                }
                None => note("Комментарии недели"),
            }
            // Рекомендаций в ответе нет у анонима — и у того, чей вход
            // приехал позже запроса: их допросит эффект входа ниже.
            if let Some(found) = hub.recommendations {
                let _ = recommended.try_set(found);
                let _ = recommended_ready.try_set(true);
                let _ = recommended_pending.try_set(false);
            } else if account
                .try_with_untracked(|value| value.is_some())
                .unwrap_or(false)
            {
                load_recommended();
            } else {
                let _ = recommended_pending.try_set(false);
            }
            let _ = loading.try_set(false);
        });
        // «Популярное» — своей задачей: два шага (вкладки, потом выдача),
        // и держать из-за них витрину незачем. Берём первую вкладку
        // («Онгоинги»): полка показывает начало экрана, а не его копию.
        leptos::task::spawn_local(async move {
            let first = match bridge::popular_tabs().await {
                Ok(tabs) => tabs.into_iter().next(),
                Err(_) => None,
            };
            let Some(tab) = first else {
                note("Популярное");
                let _ = popular_pending.try_set(false);
                return;
            };
            match bridge::filter_releases(&tab.filter, 0).await {
                Ok(found) => {
                    let _ = popular.try_set(found.content);
                }
                Err(_) => note("Популярное"),
            }
            let _ = popular_pending.try_set(false);
        });
    };
    expect_context::<Commands>().on_refresh(load);

    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load();
        }
    });

    // Вход приезжает позже первой отрисовки (токен читает фоновая задача),
    // поэтому рекомендации просим ещё раз, когда он появился. Второй раз
    // на том же входе — не просим, а на выходе убираем: чужие рекомендации
    // на экране после «Выйти» — худшее, что может показать блок.
    Effect::new(move |previous: Option<bool>| {
        let signed = account.with(|value| value.is_some());
        // Первый запуск не в счёт: вошедшему при открытии рекомендации
        // несёт общий ответ `load`, и второй запрос был бы лишним.
        if signed && previous == Some(false) {
            load_recommended();
        }
        if !signed && previous == Some(true) {
            recommended.set(Vec::new());
            recommended_ready.set(false);
        }
        signed
    });

    // Смена входа приходит раньше нового аккаунта: сначала гасим блок, а
    // просить его заново будет эффект выше, когда аккаунт перечитается.
    expect_context::<Auth>().on_change(move || {
        recommended.set(Vec::new());
        recommended_ready.set(false);
    });

    // Полка «Продолжить» стоит первой и читается задачей: до её ответа
    // остальное держит место невидимым (`.overview:not([data-ready])`).
    let continue_ready = RwSignal::new(false);
    view! {
        <div class="stack overview" data-ready=move || continue_ready.get().then_some("")>
            // Одна плашка на все упавшие полки, а не строка «Не загрузились»
            // и рядом вторая с причиной: что не вышло, почему и «Повторить»
            // (DESIGN.md, «Состояния списка»).
            <Show when=move || !failed.with(|value| value.is_empty()) && !loading.get()>
                <ErrorState
                    title=Signal::derive(move || {
                        format!("Не загрузились: {}", failed.get().join(", "))
                    })
                    message=Signal::derive(move || {
                        let reason = failure.get();
                        if reason.is_empty() {
                            "Остальное на месте — попробуйте ещё раз чуть позже.".to_string()
                        } else {
                            reason
                        }
                    })
                    on_retry=Callback::new(move |()| load())
                />
            </Show>

            // Быстрые ссылки — чипами в одну строку, первыми на экране и на
            // телефоне, и на десктопе (DESIGN.md, «Чип»).
            <QuickTiles />

            // Затем — то, на чём остановились: личное и сразу к делу. Как
            // виджет продолжения серии у оригинала (`episode_widget`).
            <ContinueShelf ready=continue_ready />

            // Заголовок известен заранее — стоит и над заготовкой, иначе
            // всё ниже прыгает на его высоту, когда придут баннеры.
            <Show when=move || loading.get() && banners.with(|value| value.is_empty())>
                <SectionHeader title="Интересное" class="overview-banners-head" />
                <SkeletonBanners />
            </Show>

            <Show when=move || !banners.with(|value| value.is_empty())>
                <SectionHeader title="Интересное" class="overview-banners-head" />
                // Своя горизонтальная прокрутка — её надо сохранять при уходе.
                <Rail keep="overview-banners" kind="banners" use:arrive_on_mount>
                    <For
                        each=move || banners.get()
                        key=|banner| banner.id
                        children=move |banner| {
                            let target = banner.release_id();
                            let title = banner.title.clone();
                            let description = banner.description.clone().unwrap_or_default();
                            let image = banner.image.clone();
                            view! {
                                <button
                                    class="banner"
                                    type="button"
                                    // Баннер неизвестного вида никуда не ведёт:
                                    // кнопка, ведущая не туда, хуже её отсутствия.
                                    disabled=target.is_none()
                                    on:click=move |_| {
                                        if let Some(id) = target {
                                            open_release(nav, id);
                                        }
                                    }
                                >
                                    <span class="cover">
                                        {move || {
                                            proxy
                                                .get()
                                                .zip(image.clone())
                                                .map(|(base, url)| {
                                                    // 440 логических от 720 px окна, вдвое — под
                                                    // двойную плотность.
                                                    let src = bridge::image(&Some(base), &url, 880);
                                                    view! {
                                                        <FadeImage src=src />
                                                    }
                                                })
                                        }}
                                        // Название и пояснение — поверх кадра,
                                        // на градиенте снизу (DESIGN.md,
                                        // «Карусель „Интересное“»).
                                        <span class="banner-caption">
                                            <span class="banner-title">{title}</span>
                                            <span class="banner-note">{description}</span>
                                        </span>
                                    </span>
                                </button>
                            }
                        }
                    />
                </Rail>
            </Show>

            // «Популярное» полкой: в тот же экран ведёт чип выше, но полка —
            // не второй вход, а содержимое. Стрелка заголовка ведёт на
            // полный экран с четырьмя вкладками.
            <Shelf
                title="Популярное"
                subtitle="Самое популярное из выходящего"
                releases=popular
                loading=popular_pending
                name="overview-popular"
                on_show_all=Callback::new(move |()| nav.open_popular())
            />

            // Рекомендации есть только у вошедшего: анонимно API отвечает
            // 401, и показывать пустую полку вместо объяснения нечестно.
            // Заготовка — тоже только у вошедшего и только до первого ответа.
            <Show when=move || {
                account.with(|value| value.is_some())
                    && recommended_pending.get()
                    && !recommended_ready.get()
            }>
                <SectionHeader title="Рекомендации" subtitle="На основе ваших оценок" />
                <SkeletonRail />
            </Show>
            <Show when=move || account.with(|value| value.is_some()) && recommended_ready.get()>
                <SectionHeader title="Рекомендации" subtitle="На основе ваших оценок" />
                <Show when=move || recommended.with(|value| value.is_empty())>
                    <EmptyState
                        compact=true
                        title="Пока не из чего выбирать"
                        hint="Продолжайте смотреть и оценивать — чем честнее оценки, \
                              тем точнее подбор."
                        action="В каталог"
                        on_action=Callback::new(move |()| nav.select(Tab::Catalog))
                    />
                </Show>
                <Show when=move || !recommended.with(|value| value.is_empty())>
                    <Rail keep="overview-recommended">
                        <For
                            each=move || recommended.get()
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
                </Show>
            </Show>

            // «Обсуждают» — обычная полка постеров, как «Популярное» и
            // «Смотрят сейчас» (этап 6б): плашки с миниатюрой отклонены —
            // картинки на них не различались. От соседей полку отличает
            // строка сведений: «151 за день» со значком комментария.
            // Скелетон — только пока грузится: при отказе он висел вечно
            // рядом с «Не загрузились: …».
            <Show when=move || {
                discussing.with(|value| value.is_empty()) && discussing_pending.get()
            }>
                <SectionHeader
                    title="Обсуждают"
                    subtitle="Больше всего комментариев за сутки"
                />
                <SkeletonRail />
            </Show>
            <Show when=move || !discussing.with(|value| value.is_empty())>
                // Без «Показать все»: за блоком ничего нет. API отдаёт ровно
                // пять релизов и страниц не знает, так что переход открывал
                // те же пять карточек и «Это конец выдачи» — да ещё и без
                // причины обсуждения, ради которой блок и заведён.
                <SectionHeader
                    title="Обсуждают"
                    subtitle="Больше всего комментариев за сутки"
                />
                <Rail keep="overview-discuss" use:arrive_on_mount>
                    <For
                        each=move || discussing.get()
                        key=|release| release.id
                        children=move |release| {
                            // За сутки, а не всего: именно по этому числу
                            // релиз попал в блок.
                            let comments = release
                                .comment_per_day_count
                                .unwrap_or(release.comment_count);
                            view! {
                                <span class="rail-card">
                                    <ReleaseCard
                                        release=release
                                        discussed=comments
                                        on_open=Callback::new(move |release| {
                                            nav.open_release(release)
                                        })
                                    />
                                </span>
                            }
                        }
                    />
                </Rail>
            </Show>

            <Shelf
                title="Смотрят сейчас"
                subtitle="Что открывают прямо сейчас"
                releases=watching
                loading=watching_pending
                name="overview-watching"
                on_show_all=Callback::new(move |()| nav.open_shelf(ShelfKind::WatchingNow))
            />

            <WeekCollections collections=week_collections />
            <WeekComments comments=week_comments />
        </div>
    }
}

/// Сколько недосмотренного показывать: полка — не история.
const CONTINUE_LIMIT: usize = 12;

/// Подпись карточки «Продолжить»: серия и сколько осталось. Без
/// длительности — с какого места.
pub fn resume_note(position: i32, seconds: f64, duration: Option<f64>) -> String {
    match duration.filter(|duration| *duration > seconds) {
        Some(duration) => {
            let left = ((duration - seconds) / 60.0).ceil().max(1.0) as u32;
            format!("{position} серия · осталось {left} мин")
        }
        None => format!(
            "{position} серия · с {}",
            crate::player::rules::clock(seconds)
        ),
    }
}

/// Доля просмотренного для полоски, 0–100.
pub fn watched_percent(seconds: f64, duration: Option<f64>) -> f64 {
    duration
        .filter(|duration| *duration > 0.0)
        .map_or(0.0, |duration| {
            (seconds / duration * 100.0).clamp(0.0, 100.0)
        })
}

/// «Продолжить просмотр»: недосмотренные серии, свежие сначала. Нажатие
/// открывает релиз и сразу запускает серию с того же места, в той же
/// озвучке и том же источнике.
///
/// Прогресс локальный, поэтому полка есть и без входа. Перечитывается при
/// каждом показе «Обзора»: досмотренное уходит, новое встаёт первым.
#[component]
fn ContinueShelf(
    /// Первый ответ пришёл (или упал): до него «Обзор» не показывает
    /// остального — иначе полка, приехав, сдвигала бы его вниз.
    ready: RwSignal<bool>,
) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let proxy = expect_context::<bridge::ProxyBase>().0;
    let toasts = expect_context::<crate::components::Toasts>();
    let items = RwSignal::new(Vec::<Unfinished>::new());

    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(found) = bridge::continue_watching(CONTINUE_LIMIT).await {
                let _ = items.try_set(found);
            }
            let _ = ready.try_set(true);
        });
    };
    let active = crate::screen::is_active();
    Effect::new(move |_| {
        if active.get() {
            load();
        }
    });

    let open = move |item: Unfinished| {
        leptos::task::spawn_local(async move {
            match bridge::release(item.release_id).await {
                Ok(Some(release)) => nav.open_release_resume(
                    release,
                    crate::nav::Resume {
                        release_id: item.release_id,
                        voiceover_id: item.voiceover_id,
                        source_id: item.source_id,
                        position: item.position,
                    },
                ),
                Ok(None) => toasts.show("Релиз больше недоступен", None),
                Err(error) => toasts.failure("Не открылось", &error),
            }
        });
    };

    view! {
        <Show when=move || !items.with(|value| value.is_empty())>
            <SectionHeader title="Продолжить просмотр" />
            <Rail keep="overview-continue" kind="resume">
                <For
                    each=move || items.get()
                    key=|item| (item.release_id, item.source_id, item.position)
                    children=move |item| {
                        let note = resume_note(item.position, item.seconds, item.duration);
                        let percent = watched_percent(item.seconds, item.duration);
                        let title = item.title.clone();
                        let image = item.image.clone();
                        let label = format!("Продолжить «{title}», {note}");
                        let letter = title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                        view! {
                            <button
                                class="resume-card"
                                type="button"
                                aria-label=label
                                on:click=move |_| open(item.clone())
                            >
                                <span class="poster resume-card-poster">
                                    {move || match (proxy.get(), image.clone()) {
                                        (Some(base), Some(url)) => {
                                            let src = bridge::image(&Some(base), &url, 160);
                                            view! { <FadeImage src=src /> }.into_any()
                                        }
                                        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                                    }}
                                </span>
                                <span class="resume-card-body">
                                    <span class="resume-card-title">{title.clone()}</span>
                                    <span class="resume-card-note">{note}</span>
                                    <span class="resume-card-track" aria-hidden="true">
                                        <span class="resume-card-fill" style=format!("width: {percent:.0}%")></span>
                                    </span>
                                </span>
                                // Круглая тональная кнопка — знак действия:
                                // нажимается вся карточка, это её часть.
                                <span class="resume-card-play" aria-hidden="true">
                                    <Icon name="play" size=IconSize::Md filled=true />
                                </span>
                            </button>
                        }
                    }
                />
            </Rail>
        </Show>
    }
}

/// Полка релизов с горизонтальной прокруткой. Её же показывает пустой
/// поиск (F5, `docs/ux/`).
#[component]
pub(crate) fn Shelf(
    #[prop(into)] title: String,
    /// Чем полка наполнена: у оригинала под каждым заголовком стоит такая
    /// строка, и без неё «Обсуждают» не отличить от «Смотрят сейчас».
    #[prop(into)]
    subtitle: String,
    releases: RwSignal<Vec<Release>>,
    #[prop(into)] name: String,
    /// Куда ведёт «Показать все»: полка без продолжения — тупик.
    on_show_all: Callback<()>,
    /// Пока идёт первая загрузка — заголовок и заготовка полки на месте
    /// будущей, а не пустота, в которую потом въедет всё ниже.
    #[prop(optional, into)]
    loading: Signal<bool>,
) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let (head_title, head_subtitle) = (title.clone(), subtitle.clone());
    view! {
        <Show when=move || loading.get() && releases.with(|value| value.is_empty())>
            <SectionHeader title=head_title.clone() subtitle=head_subtitle.clone() />
            <SkeletonRail />
        </Show>
        <Show when=move || !releases.with(|value| value.is_empty())>
            <SectionHeader
                title=title.clone()
                subtitle=subtitle.clone()
                action="Показать все"
                on_action=on_show_all
            />
            <Rail keep=name.clone() use:arrive_on_mount>
                <For
                    each=move || releases.get()
                    key=|release| release.id
                    children=move |release| {
                        view! {
                            <span class="rail-card">
                                <ReleaseCard
                                    release=release
                                    on_open=Callback::new(move |release| nav.open_release(release))
                                />
                            </span>
                        }
                    }
                />
            </Rail>
        </Show>
    }
}

/// Открывает релиз по одному идентификатору: у баннера самого релиза нет.
fn open_release(nav: Nav, id: i64) {
    leptos::task::spawn_local(async move {
        if let Ok(Some(release)) = bridge::release(id).await {
            nav.open_release(release);
        }
    });
}

#[component]
pub fn ScheduleScreen() -> impl IntoView {
    let schedule = RwSignal::new(Schedule::default());
    let loading = RwSignal::new(true);
    let failure = RwSignal::new(String::new());
    // Неделя целиком (DESIGN.md, «Расписание»; решение 2026-11-10): от
    // 1200 px — семь колонок, ниже — лента по дням с сегодняшнего. Вкладка
    // на день оставляла почти пустой экран: в дне обычно 2–5 релизов.
    let wide = crate::catalog::media_signal(WEEK_QUERY);
    let now = today_index();

    let load = move || {
        loading.set(true);
        failure.set(String::new());
        leptos::task::spawn_local(async move {
            // После `await` — только `try_*` (CLAUDE.md).
            match bridge::schedule().await {
                Ok(found) => {
                    let _ = schedule.try_set(found);
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
            let _ = loading.try_set(false);
        });
    };
    expect_context::<Commands>().on_refresh(load);
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            load();
        }
    });

    let empty = Signal::derive(move || {
        schedule.with(|week| DAYS.iter().all(|(id, _)| week.day(id).is_empty()))
    });
    let cards = move |releases: Vec<Release>| {
        let nav = expect_context::<Nav>();
        releases
            .into_iter()
            .map(|release| {
                view! {
                    <ReleaseCard
                        release=release
                        on_open=Callback::new(move |release| nav.open_release(release))
                    />
                }
            })
            .collect_view()
    };

    view! {
        <div class="stack schedule">
            // Расписание врёт, если не объяснить, чьё оно: дни выхода —
            // японские и китайские, а перевод приезжает позже. Тот же
            // вопрос объясняет `item_schedule_hint` в оригинале.
            <Hint
                id="schedule"
                text="Дни в расписании — это выход серий в Японии и Китае. \
                      Озвучка и субтитры появляются позже, обычно в тот же \
                      день или на следующий."
            />

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    title="Расписание не загрузилось"
                    message=failure
                    on_retry=Callback::new(move |()| load())
                />
            </Show>

            // Скелетон — на первую загрузку; обновление по Cmd+R идёт тихо
            // поверх показанной недели (DESIGN.md «Состояния списка»).
            <Show when=move || loading.get() && empty.get()>
                <SkeletonSchedule wide=wide />
            </Show>

            <Show when=move || !empty.get()>
                <Show
                    when=move || wide.get()
                    fallback=move || {
                        // Лента: дни с сегодняшнего по кругу недели. Пустой
                        // день пропускается, пустое «сегодня» остаётся с
                        // фразой — иначе лента начиналась бы с завтра молча.
                        view! {
                            <div class="schedule-feed" use:arrive_on_mount>
                                {move || {
                                    let week = schedule.get();
                                    week_from(now)
                                        .into_iter()
                                        .enumerate()
                                        .filter_map(|(offset, index)| {
                                            let (id, _) = DAYS[index];
                                            let releases = week.day(id);
                                            if releases.is_empty() && offset > 0 {
                                                return None;
                                            }
                                            let heading = day_heading(offset, index);
                                            Some(view! {
                                                <section
                                                    class="schedule-feed-day"
                                                    aria-current=(offset == 0).then_some("date")
                                                >
                                                    <h2 class="schedule-feed-title">{heading}</h2>
                                                    {if releases.is_empty() {
                                                        view! {
                                                            <p class="schedule-none">"Сегодня выходов нет"</p>
                                                        }
                                                            .into_any()
                                                    } else {
                                                        view! { <div class="grid">{cards(releases)}</div> }
                                                            .into_any()
                                                    }}
                                                </section>
                                            })
                                        })
                                        .collect_view()
                                }}
                            </div>
                        }
                    }
                >
                    // Семь колонок с сегодняшнего дня (макет — `alld.html`):
                    // заголовок колонки — пилюля, у сегодняшней — залитая.
                    <div class="schedule-week" use:arrive_on_mount>
                        {move || {
                            let week = schedule.get();
                            week_from(now)
                                .into_iter()
                                .enumerate()
                                .map(|(offset, index)| {
                                    let (id, _) = DAYS[index];
                                    let releases = week.day(id);
                                    let is_today = offset == 0;
                                    view! {
                                        <section
                                            class="schedule-day"
                                            class:schedule-day--today=is_today
                                            aria-current=is_today.then_some("date")
                                        >
                                            <h2 class="schedule-day-title">{column_heading(offset, index)}</h2>
                                            {if releases.is_empty() {
                                                view! { <p class="schedule-none">"Нет выходов"</p> }.into_any()
                                            } else {
                                                view! { <div class="schedule-day-cards">{cards(releases)}</div> }
                                                    .into_any()
                                            }}
                                        </section>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                </Show>
            </Show>
        </div>
    }
}

/// С какой ширины неделя — семью колонками.
const WEEK_QUERY: &str = "(min-width: 1200px)";

/// Дни недели по кругу начиная с `today` — индексы в `DAYS`.
fn week_from(today: usize) -> Vec<usize> {
    (0..DAYS.len())
        .map(|step| (today + step) % DAYS.len())
        .collect()
}

/// Заголовок дня в ленте: «Сегодня, вторник», «Завтра, среда», дальше —
/// название дня. `offset` — сколько дней от сегодня.
fn day_heading(offset: usize, index: usize) -> String {
    let name = DAYS[index % DAYS.len()].1;
    match offset {
        0 => format!("Сегодня, {}", name.to_lowercase()),
        1 => format!("Завтра, {}", name.to_lowercase()),
        _ => name.to_string(),
    }
}

/// Заголовок колонки недели: «Сегодня, ср», дальше — день целиком. Коротко:
/// колонка на 1200 — 130 px, и «Сегодня, воскресенье» в неё не входит.
fn column_heading(offset: usize, index: usize) -> String {
    const SHORT: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];
    if offset == 0 {
        format!("Сегодня, {}", SHORT[index % SHORT.len()])
    } else {
        DAYS[index % DAYS.len()].1.to_string()
    }
}

/// Сегодняшний день недели — индекс в `DAYS`, с понедельника.
fn today_index() -> usize {
    let index = js_sys::Date::new_0().get_day() as usize;
    if index == 0 { 6 } else { index - 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_note_says_what_is_left() {
        assert_eq!(
            resume_note(3, 600.0, Some(1440.0)),
            "3 серия · осталось 14 мин"
        );
        // Меньше минуты — всё равно «1 мин», а не «0».
        assert_eq!(
            resume_note(1, 1430.0, Some(1440.0)),
            "1 серия · осталось 1 мин"
        );
        // Без длительности — откуда продолжим.
        assert_eq!(resume_note(2, 754.0, None), "2 серия · с 12:34");
    }

    #[test]
    fn week_starts_today_and_wraps() {
        assert_eq!(week_from(0), vec![0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(week_from(5), vec![5, 6, 0, 1, 2, 3, 4]);
    }

    #[test]
    fn day_headings_say_today_and_tomorrow() {
        assert_eq!(day_heading(0, 1), "Сегодня, вторник");
        assert_eq!(day_heading(1, 2), "Завтра, среда");
        assert_eq!(day_heading(2, 3), "Четверг");
        // Через воскресенье — к понедельнику.
        assert_eq!(day_heading(1, 0), "Завтра, понедельник");
    }

    #[test]
    fn week_column_headings_are_short_for_today() {
        assert_eq!(column_heading(0, 2), "Сегодня, ср");
        assert_eq!(column_heading(1, 3), "Четверг");
        assert_eq!(column_heading(6, 1), "Вторник");
    }

    #[test]
    fn watched_percent_is_bounded() {
        assert_eq!(watched_percent(720.0, Some(1440.0)), 50.0);
        assert_eq!(watched_percent(10.0, None), 0.0);
        assert_eq!(watched_percent(2000.0, Some(1440.0)), 100.0);
    }
}
