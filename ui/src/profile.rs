//! Экран профиля: обложка, шапка, друзья и три вкладки содержимого.
//!
//! Тот же компонент рисует свой профиль (`id = None`, номер знает ядро по
//! входу) и чужой, открытый поверх стека (`Screen::Profile`). Отличий два:
//! у чужого не бывает состояния «нужен вход», а «Назад» ему даёт стек.
//!
//! Что владелец скрыл — не показываем вовсе, а не рисуем нули: `is_private`,
//! `is_stats_hidden`, `is_counts_hidden` и `is_social_hidden` это его выбор,
//! а не запрет сервера, и вместо цифр встаёт плашка «Пользователь скрыл …».
//! Это единственные флаги, которые мы читаем: флаги запрета на релизах не
//! читаем принципиально (`docs/API.md`), а эти описывают не доступ, а желание.

use leptos::prelude::*;

use crate::components::FadeImage;
use crate::components::arrive_on_mount;

use crate::bridge::{self, Profile, ProxyBase, Release};
use crate::components::hero;
use crate::components::{
    Avatar, Badge, Donut, EmptyState, ErrorState, LISTS, SignInInvite, SkeletonProfile, Tabs,
    ask_lists_tab, grouped,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{Nav, Tab};
use crate::profile_blocks::{
    Dynamics, Friends, PrivacyNote, Tastes, VoteRows, dynamics_caption, joined, last_seen, now,
};
use crate::search::PeopleSearch;
use crate::shell::{Auth, Commands};

/// С какой ширины профиль — две панели (DESIGN.md версии 2, «Профиль»).
const PANES_QUERY: &str = "(min-width: 1100px)";

#[component]
pub fn ProfileScreen(
    /// Чей профиль. `None` — свой: номер по входу знает ядро, у нас его нет.
    #[prop(optional)]
    id: Option<i64>,
) -> impl IntoView {
    let nav = expect_context::<Nav>();
    let profile = RwSignal::new(None::<Profile>);
    let mine = RwSignal::new(id.is_none());
    // Кто мы друг другу и заблокирован ли он — меняются кнопками на месте.
    let relation = RwSignal::new(String::from("none"));
    let blocked = RwSignal::new(false);
    let loading = RwSignal::new(true);
    let failure = RwSignal::new(String::new());
    // Вкладка содержимого. Статистика есть всегда, остальные две появляются
    // вместе с данными — поэтому именно она и стоит первой.
    let tab = RwSignal::new("stats".to_string());
    // Идёт ли поиск людей: пока идёт, свой профиль скрыт каскадом.
    // Ставит его сам [`PeopleSearch`] — он единственный знает, пуст запрос
    // или нет.
    let searching = RwSignal::new(false);
    // Правка своего профиля — здесь же, а не в настройках (2026-11-22):
    // имя, статус и аватар меняют там, где на них смотрят. Сигнал живёт
    // снаружи отрисовки профиля: она пересобирается при перечитывании.
    let editing = RwSignal::new(false);
    // От 1100 — две панели, и сводка (плитки и «Списки») живёт в левой, на
    // всех вкладках; уже — в «Статистике». Экземпляр в разметке один: где
    // он стоит, решает `matchMedia`, а не `resize` (CLAUDE.md).
    let wide = crate::catalog::media_signal(PANES_QUERY);

    let load = move || {
        let _ = loading.try_set(true);
        let _ = failure.try_set(String::new());
        leptos::task::spawn_local(async move {
            match bridge::profile(id).await {
                Ok(view) => {
                    let _ = mine.try_set(view.is_mine);
                    let _ = relation.try_set(view.relation);
                    let _ = blocked.try_set(view.profile.as_ref().is_some_and(|p| p.is_blocked));
                    let _ = profile.try_set(view.profile);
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
    // Токен ядро читает фоновой задачей: до её ответа своего профиля ещё
    // нет, и экран обязан перечитать себя по готовности. Чужому это не
    // нужно — он читается анонимно.
    if id.is_none() {
        bridge::on_event("auth://ready", move |_| load());
        // Вход и выход в настройках: экран не размонтируется (ADR-011) и
        // сам о них не узнает — плашка «Нужен вход» висела бы до перезапуска.
        expect_context::<Auth>().on_change(load);
    }

    view! {
        <div class="stack profile" class:profile--searching=move || searching.get()>
            // Найденные люди — выдача пилюли «Поиск людей» из шапки. Пока
            // запрос непуст, свой профиль прячет каскад
            // (`.profile--searching`), но не размонтирует: его блоки держат
            // догруженные страницы друзей и оценок (ADR-011). Только у
            // своего профиля: чужой открыт поверх стека, пилюли в шапке там
            // нет вовсе, и выдача людей на нём была бы ничьей.
            {(id.is_none())
                .then(|| {
                    view! {
                        <PeopleSearch
                            active=searching
                            on_open=Callback::new(move |person: i64| nav.open_profile(person))
                        />
                    }
                })}

            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    title="Профиль не загрузился"
                    message=failure
                    on_retry=Callback::new(move |()| load())
                />
            </Show>

            <Show when=move || {
                profile.with(|value| value.is_none()) && !loading.get() && failure.with(|value| value.is_empty())
            }>
                {move || {
                    // Своего профиля без входа не бывает — это состояние
                    // экрана, а не ошибка. Чужой без входа читается, и если
                    // его нет, то его и правда нет.
                    if id.is_none() {
                        view! {
                            <SignInInvite
                                icon="user"
                                title="Здесь будет ваш профиль"
                                hint="Сколько посмотрено, ваши оценки и друзья — после входа."
                            />
                        }
                            .into_any()
                    } else {
                        view! {
                            // Пустота без действия — тупик: экран чужого
                            // профиля лежит поверх стека, и выход из него —
                            // туда, откуда пришли.
                            <EmptyState
                                title="Профиль недоступен"
                                hint="Владелец закрыл его или удалил аккаунт."
                                action="Вернуться"
                                on_action=Callback::new(move |()| {
                                    nav.go_back();
                                })
                            />
                        }
                            .into_any()
                    }
                }}
            </Show>

            <Show when=move || loading.get() && profile.with(|value| value.is_none())>
                <SkeletonProfile wide=wide />
            </Show>

            {move || {
                // Свой ли это профиль. Вкладка «Профиль» — свой по
                // построению, и спрашивать об этом сервер незачем: без
                // токена он честно отвечает «чужой» даже про наш же
                // профиль, и «Показать все» в свои списки исчезало бы
                // вместе с входом.
                let mine = id.is_none() || mine.get();
                profile
                    .get()
                    .map(|profile| {
                        let counts_hidden = profile.is_counts_hidden;
                        let stats_hidden = profile.is_stats_hidden;
                        let closed = profile.is_private && !mine;
                        let counts = [
                            profile.watching_count,
                            profile.plan_count,
                            profile.completed_count,
                            profile.hold_on_count,
                            profile.dropped_count,
                        ];
                        let social = social_links(&profile);
                        let has_social = !social.is_empty();
                        let history: Vec<Release> = profile
                            .history
                            .iter()
                            .flatten()
                            .cloned()
                            .collect();
                        let votes = profile.votes.clone();
                        let has_votes = !votes.is_empty();
                        let has_history = !history.is_empty();
                        let dynamics = profile.watch_dynamics.clone();
                        let has_dynamics = dynamics.iter().any(|day| day.count > 0);
                        // Карточка «Вкусы» — только когда есть что сказать:
                        // пустая карточка с заголовком хуже её отсутствия.
                        let has_tastes = crate::profile_blocks::has_tastes(
                            &profile.preferred_genres,
                            &profile.preferred_audiences,
                            &profile.preferred_themes,
                        );
                        let nothing_to_show =
                            !(has_tastes || has_dynamics || has_votes || has_history);
                        let friends = profile.friends_preview.clone();
                        let friend_count = profile.friend_count;
                        // Свой профиль открыт без номера — берём его из ответа,
                        // иначе полный список друзей раскрыть нечем.
                        let profile_id = id.or((profile.id != 0).then_some(profile.id));
                        let show_friends = !profile.is_social_hidden
                            && !closed
                            && (friend_count > 0 || !friends.is_empty());
                        // Коллекции и комментарии прячет та же настройка, что
                        // счётчики (`privacy_counts`: «комментарии, коллекции,
                        // видео и друзья»). Свои видны всегда.
                        // Скрытое приватностью — вкладкой с плашкой «скрыл»,
                        // а не исчезнувшей вкладкой: «скрыто» и «ничего нет»
                        // — разные ответы (UX.md «Профиль»).
                        let social_tabs = profile_id.is_some();
                        let social_hidden = counts_hidden && !mine;
                        let tabs: Vec<(String, String)> = [
                            Some(("stats", "Статистика")),
                            has_votes.then_some(("votes", "Оценки")),
                            // Вкладки «История» нет (2026-11-22): она показывала
                            // те же несколько релизов, что карточка «Смотрел
                            // недавно» на сводке. Полная история своего
                            // профиля — в «Списках».
                            social_tabs.then_some(("collections", "Коллекции")),
                            social_tabs.then_some(("comments", "Комментарии")),
                            (show_friends && profile_id.is_some()).then_some(("friends", "Друзья")),
                        ]
                        .into_iter()
                        .flatten()
                        .map(|(id, title)| (id.to_string(), title.to_string()))
                        .collect();
                        // Вкладка могла исчезнуть вместе с данными: экраны не
                        // размонтируются (ADR-011), а выбор в сигнале живёт.
                        if !tabs.iter().any(|(id, _)| *id == tab.get_untracked()) {
                            tab.set("stats".into());
                        }

                        // Превью на сводке: последние оценки и последнее
                        // просмотренное. Целиком — на своих вкладках.
                        let recent_votes: Vec<Release> = votes.iter().take(3).cloned().collect();
                        let recent_history: Vec<Release> = history.iter().take(8).cloned().collect();
                        let tiles: Vec<(&'static str, String)> = vec![
                            ("Просмотрено серий", grouped(profile.watched_episode_count)),
                            ("Время просмотра", watched_time(profile.watched_time)),
                            // Подписи в именительном и не зависят от числа:
                            // «84 Комментариев» и «1 Коллекций» не склонялись.
                            ("Комментарии", grouped(profile.comment_count)),
                            ("Избранное", grouped(profile.favorite_count)),
                            ("Коллекции", grouped(profile.collection_count)),
                        ];
                        let aside_tiles = tiles.clone();
                        let disallowed = profile.is_friend_requests_disallowed;
                        let me_blocked = profile.is_me_blocked;
                        view! {
                            // От 720 — шапка полосой: слева человек (аватар,
                            // имя, статус, сводка), справа дружба, друзья и
                            // соцсети; ниже вкладки и содержимое во всю ширину
                            // страницы. Колонка человека слева (вариант А)
                            // на живых профилях стояла полупустой — у
                            // большинства нет ни обложки, ни статуса.
                            // На телефоне — тот же порядок столбиком.
                            <div class="profile-layout" use:arrive_on_mount>
                            <ProfileHead profile=profile.clone() />

                            <div class="profile-aside">

                            // Дружба и блокировка — у чужого профиля; заявки
                            // к себе — у своего (`docs/SOCIAL.md`, §3).
                            // Перечитывать профиль после действия не надо:
                            // отношение меняется на месте, а `load()`
                            // пересоздал бы экран и сбросил догруженные
                            // вкладки комментариев и коллекций.
                            {match (mine, profile_id) {
                                (false, Some(owner)) => view! {
                                    <crate::profile_blocks::FriendActions
                                        profile_id=owner
                                        relation=relation
                                        blocked=blocked
                                        disallowed=disallowed
                                        me_blocked=me_blocked
                                    />
                                }.into_any(),
                                (true, Some(_)) => view! {
                                    <button
                                        class="btn btn--secondary profile-edit-open"
                                        type="button"
                                        aria-pressed=move || editing.get().to_string()
                                        on:click=move |_| editing.update(|open| *open = !*open)
                                    >
                                        <Icon name="pencil-simple" />
                                        "Редактировать"
                                    </button>
                                    <crate::profile_blocks::FriendRequestsBlock
                                        on_open=Callback::new(move |person: i64| nav.open_profile(person))
                                    />
                                }.into_any(),
                                _ => ().into_any(),
                            }}

                            {show_friends
                                .then(|| {
                                    view! {
                                        <Friends
                                            preview=friends.clone()
                                            count=friend_count
                                            on_show=Callback::new(move |()| {
                                                editing.set(false);
                                                tab.set("friends".into());
                                            })
                                        />
                                    }
                                })}

                            {has_social
                                .then(|| {
                                    view! {
                                        <div class="chip-row">
                                            {social
                                                .clone()
                                                .into_iter()
                                                .map(|(label, url)| {
                                                    // Чип-ссылка, а не чип с
                                                    // подчёркнутым текстом: одна
                                                    // аффорданса на элемент. Что
                                                    // ссылка уводит из приложения,
                                                    // говорит значок, а читалке —
                                                    // скрытая приписка.
                                                    view! {
                                                        <a
                                                            class="chip chip--button social-link"
                                                            href=url
                                                            target="_blank"
                                                            rel="noreferrer"
                                                        >
                                                            {label}
                                                            <Icon name="arrow-square-out" size=IconSize::Sm />
                                                            <span class="sr-only">
                                                                ", откроется вне приложения"
                                                            </span>
                                                        </a>
                                                    }
                                                })
                                                .collect_view()}
                                        </div>
                                    }
                                })}

                            // Сводка в левой панели — от 1100 и на всех
                            // вкладках. У закрытого профиля её нет: пустой
                            // рамки слева быть не должно.
                            <Show when=move || wide.get() && !closed>
                                <Summary
                                    tiles=aside_tiles.clone()
                                    counts=counts
                                    stats_hidden=stats_hidden
                                    counts_hidden=counts_hidden
                                    mine=mine
                                />
                            </Show>

                            </div>

                            <div class="profile-main" data-editing=move || editing.get().then_some("")>
                            // Редактор занимает место содержимого: вкладки и
                            // сводка на это время скрыты каскадом
                            // (`.profile-main[data-editing]`). «Готово»
                            // перечитывает профиль — шапка покажет новое.
                            <Show when=move || editing.get() && mine>
                                <section class="profile-edit" aria-label="Редактирование профиля">
                                    <div class="profile-edit-head">
                                        <h3 class="profile-card-title">"Редактирование"</h3>
                                        <button
                                            class="btn btn--ghost btn--text"
                                            type="button"
                                            on:click=move |_| {
                                                editing.set(false);
                                                load();
                                            }
                                        >
                                            "Готово"
                                        </button>
                                    </div>
                                    <crate::account::ProfileEditor />
                                </section>
                            </Show>
                            // Закрытый профиль — карточкой во всю колонку,
                            // как пустота экрана, а не плашкой в строку: на
                            // 1440 одна фраза в углу оставляла пустой всю
                            // правую часть.
                            <Show when=move || closed>
                                <div class="profile-closed">
                                    <span class="state-badge" aria-hidden="true">
                                        <Icon name="lock-simple" size=IconSize::Lg />
                                    </span>
                                    <h3 class="profile-closed-title">"Профиль закрыт"</h3>
                                    <PrivacyNote what="профиль от посторонних" mine=false />
                                </div>
                            </Show>

                            <Show when=move || !closed>
                                <Tabs
                                    items=tabs.clone()
                                    active=Signal::derive(move || tab.get())
                                    on_select=Callback::new(move |id: String| tab.set(id))
                                    label="Содержимое профиля"
                                />
                            </Show>

                            // Друзья — своей вкладкой: сетка людей во всю ширину
                            // содержимого, а не список, растущий в шапке.
                            {profile_id.filter(|_| show_friends).map(|owner| view! {
                                <KeptTab shown=Signal::derive(move || !closed && tab.get() == "friends")>
                                    <crate::profile_blocks::FriendsList
                                        profile_id=owner
                                        count=friend_count
                                        on_open=Callback::new(move |friend: i64| nav.open_profile(friend))
                                    />
                                </KeptTab>
                            })}

                            {profile_id.filter(|_| social_tabs).map(|owner| view! {
                                <KeptTab shown=Signal::derive(move || !closed && tab.get() == "collections")>
                                    {if social_hidden {
                                        view! { <PrivacyNote what="коллекции" mine=false /> }.into_any()
                                    } else {
                                        view! {
                                            <crate::profile_blocks::ProfileCollections
                                                profile_id=owner
                                                on_open=Callback::new(move |collection| nav.open_collection(collection))
                                            />
                                        }.into_any()
                                    }}
                                </KeptTab>
                                <KeptTab shown=Signal::derive(move || !closed && tab.get() == "comments")>
                                    {if social_hidden {
                                        view! { <PrivacyNote what="комментарии" mine=false /> }.into_any()
                                    } else {
                                        view! { <crate::profile_blocks::ProfileComments profile_id=owner /> }.into_any()
                                    }}
                                </KeptTab>
                            })}

                            // Статистика с вкладки профиля оригинала: кольцо
                            // долей и легенда рядом, под ними — вкусы,
                            // просмотренное и динамика по дням.
                            <Show when=move || !closed && tab.get() == "stats">
                                // Сводка (вариант А): пять плиток показателей
                                // рядом, под ними карточки «Списки» (легенда и
                                // кольцо) и «Вкусы», ниже динамика во всю
                                // ширину колонки. На телефоне — столбиком в
                                // том же порядке, плитки по две.
                                <div class="profile-overview">
                                    // Плитки показателей и «Списки» — ниже
                                    // 1100; от 1100 они в левой панели.
                                    {
                                        let tiles = tiles.clone();
                                        view! {
                                            <Show when=move || !wide.get()>
                                                <Summary
                                                    tiles=tiles.clone()
                                                    counts=counts
                                                    stats_hidden=stats_hidden
                                                    counts_hidden=counts_hidden
                                                    mine=mine
                                                />
                                            </Show>
                                        }
                                    }

                                    {has_tastes
                                        .then(|| {
                                            view! {
                                                <section class="profile-card profile-tastes">
                                                    <h3 class="profile-card-title">"Вкусы"</h3>
                                                    <Tastes
                                                        genres=profile.preferred_genres.clone()
                                                        audiences=profile.preferred_audiences.clone()
                                                        themes=profile.preferred_themes.clone()
                                                    />
                                                </section>
                                            }
                                        })}

                                    {has_dynamics
                                        .then(|| {
                                            view! {
                                                <section class="profile-card profile-dynamics">
                                                    <div class="profile-card-head">
                                                        <h3 class="profile-card-title">"Динамика просмотра"</h3>
                                                        <p class="profile-card-caption">{dynamics_caption(&dynamics)}</p>
                                                    </div>
                                                    <Dynamics days=dynamics.clone() />
                                                </section>
                                            }
                                        })}

                                    {has_votes
                                        .then(|| {
                                            view! {
                                                <section class="profile-card profile-recent-votes">
                                                    <div class="profile-card-head">
                                                        <h3 class="profile-card-title">"Последние оценки"</h3>
                                                        <button
                                                            class="section-action"
                                                            type="button"
                                                            title="Показать все"
                                                            on:click=move |_| tab.set("votes".into())
                                                        >
                                                            <span class="sr-only">"Показать все"</span>
                                                            <Icon name="caret-right" size=IconSize::Lg />
                                                        </button>
                                                    </div>
                                                    <VoteRows
                                                        items=recent_votes.clone()
                                                        on_open=Callback::new(move |release: Release| {
                                                            nav.open_release(release)
                                                        })
                                                    />
                                                </section>
                                            }
                                        })}

                                    {has_history
                                        .then(|| {
                                            view! {
                                                <section class="profile-card profile-recent-history">
                                                    <div class="profile-card-head">
                                                        <h3 class="profile-card-title">"Смотрел недавно"</h3>
                                                        // «Показать все» — только у себя: ведёт во
                                                        // вкладку «История» раздела «Списки», там
                                                        // та же лента целиком. У чужого профиля
                                                        // больше этих релизов API не отдаёт —
                                                        // и кнопки, ведущей в никуда, нет.
                                                        {id.is_none().then(|| view! {
                                                            <button
                                                                class="section-action"
                                                                type="button"
                                                                title="Показать все"
                                                                on:click=move |_| {
                                                                    ask_lists_tab("history");
                                                                    nav.select(Tab::Lists);
                                                                }
                                                            >
                                                                <span class="sr-only">"Показать все"</span>
                                                                <Icon name="caret-right" size=IconSize::Lg />
                                                            </button>
                                                        })}
                                                    </div>
                                                    <RecentStrip
                                                        items=recent_history.clone()
                                                        on_open=Callback::new(move |release: Release| {
                                                            nav.open_release(release)
                                                        })
                                                    />
                                                </section>
                                            }
                                        })}

                                    // От 1100 плитки и «Списки» стоят в левой
                                    // панели; если ни вкусов, ни динамики, ни
                                    // оценок, ни истории нет, под вкладками
                                    // оставалась бы пустота без объяснения.
                                    {nothing_to_show.then(|| view! {
                                        <Show when=move || wide.get()>
                                            <EmptyState
                                                compact=true
                                                title="Пока нечего показать"
                                                hint="Вкусы, динамика и последние оценки появятся, когда наберётся история просмотра."
                                            />
                                        </Show>
                                    })}
                                </div>
                            </Show>

                            // Все оценки с догрузкой; без номера профиля
                            // (сервер не прислал) — только превью из ответа.
                            <KeptTab shown=Signal::derive(move || !closed && tab.get() == "votes")>
                                {match profile_id {
                                    Some(owner) => view! {
                                        <crate::profile_blocks::VotesList
                                            profile_id=owner
                                            preview=votes.clone()
                                            on_open=Callback::new(move |release: Release| {
                                                nav.open_release(release)
                                            })
                                        />
                                    }.into_any(),
                                    None => view! {
                                        <VoteRows
                                            items=votes.clone()
                                            on_open=Callback::new(move |release: Release| {
                                                nav.open_release(release)
                                            })
                                        />
                                    }.into_any(),
                                }}
                            </KeptTab>

                            </div>
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/// Вкладка содержимого профиля, которая переживает уход с неё.
///
/// Монтируется при первом показе, дальше только прячется: под `<Show>`
/// «Друзья», «Коллекции», «Комментарии» и «Оценки» уничтожались при каждом
/// переключении — догруженные страницы и выбранный порядок терялись, а
/// возврат слал запросы заново. Обёртка в раскладке не участвует
/// (`display: contents`).
#[component]
fn KeptTab(shown: Signal<bool>, children: ChildrenFn) -> impl IntoView {
    let visited = RwSignal::new(shown.get_untracked());
    Effect::new(move |_| {
        if shown.get() && !visited.get_untracked() {
            visited.set(true);
        }
    });
    view! {
        {move || {
            visited
                .get()
                // Содержимое строится без слежения: иначе всё, что оно читает
                // при постройке (признак загрузки ленты, её записи),
                // подписывало бы на себя это замыкание — первый же ответ
                // пересоздавал вкладку, прежняя уничтожалась вместе со
                // своими сигналами, а её запрос страницы ещё шёл и падал
                // на уничтоженном сигнале порядка (прогон 2026-12-05).
                .then(|| {
                    let content = untrack(|| children());
                    view! { <div class="profile-tab-panel" hidden=move || !shown.get()>{content}</div> }
                })
        }}
    }
}

/// Постоянная сводка профиля: пять плиток показателей и «Списки» (кольцо и
/// легенда). От 1100 стоит в левой панели, уже — первой в «Статистике»;
/// в разметке — один экземпляр. Скрытое владельцем — строкой «скрыл».
#[component]
fn Summary(
    tiles: Vec<(&'static str, String)>,
    counts: [i64; 5],
    stats_hidden: bool,
    counts_hidden: bool,
    mine: bool,
) -> impl IntoView {
    view! {
        // Пять плиток одного вида: число `title-large`, под ним подпись.
        {if stats_hidden {
            view! { <PrivacyNote what="статистику" mine=mine /> }.into_any()
        } else {
            view! {
                <dl class="stat-tiles">
                    {tiles
                        .into_iter()
                        .map(|(label, value)| {
                            view! {
                                <div class="stat-tile">
                                    <dt class="stat-tile-label">{label}</dt>
                                    <dd class="stat-tile-value">{value}</dd>
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
            }.into_any()
        }}

        <section class="profile-card profile-lists">
            <h3 class="profile-card-title">"Списки"</h3>
            {if counts_hidden {
                view! { <PrivacyNote what="свои списки" mine=mine /> }.into_any()
            } else {
                view! {
                    <div class="profile-ring">
                        <dl class="legend">
                            {LISTS
                                .iter()
                                .enumerate()
                                .map(|(index, (id, label))| {
                                    view! {
                                        <div class="legend-row">
                                            <span
                                                class=format!(
                                                    "legend-dot legend-dot--{}",
                                                    id.replace('_', "-"),
                                                )
                                                aria-hidden="true"
                                            ></span>
                                            <dt class="legend-name">{*label}</dt>
                                            <dd class="legend-count">{grouped(counts[index])}</dd>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </dl>
                        <Donut values=counts />
                    </div>
                }.into_any()
            }}
        </section>
    }
}

/// Полоса постеров на сводке: последнее просмотренное одним рядом.
/// Постер и название — кнопкой; сколько помещается, решает каскад
/// (`.profile-recent`), лишние скрыты.
#[component]
fn RecentStrip(items: Vec<Release>, on_open: Callback<Release>) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    view! {
        <ul class="profile-recent">
            {items
                .into_iter()
                .map(|release| {
                    let open = release.clone();
                    let title = release.title();
                    let letter = release.letter();
                    let image = release.image.clone();
                    view! {
                        <li>
                            <button
                                class="profile-recent-item"
                                type="button"
                                title=title.clone()
                                on:click=move |_| on_open.run(open.clone())
                            >
                                <span class="poster profile-recent-poster">
                                    {move || match (proxy.get(), image.clone()) {
                                        (Some(base), Some(url)) => {
                                            let src = bridge::image(&Some(base), &url, 240);
                                            view! { <FadeImage src=src /> }.into_any()
                                        }
                                        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                                    }}
                                </span>
                                <span class="profile-recent-title">{title.clone()}</span>
                            </button>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

/// Шапка: обложка, аватар внахлёст, имя со значками, статус и строка фактов.
///
/// Обложки как таковой в ответе нет — то, что в оригинале выглядит обложкой,
/// собирается из настроек темы (`docs/API.md`). Берём из них только картинку
/// и признак включённости: градиенты и значки описывают чужую систему
/// оформления, а не наши роли цвета.
///
/// Картинки нет — нет и блока: пустая полоса, залитая акцентом, ничего не
/// сообщала и «выглядела странно» (замечание пользователя). Шапка тогда
/// начинается сразу, а наезд аватара снимает каскад — отрицательный отступ
/// живёт у `.profile-cover + .profile-head`, и без обложки его просто нет.
#[component]
fn ProfileHead(profile: Profile) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let cover = profile
        .theme_enabled
        .then(|| profile.theme_background_url.clone())
        .flatten()
        .filter(|url| !url.trim().is_empty());
    let badge = profile
        .badge
        .as_ref()
        .and_then(|badge| badge.image_url.clone())
        .filter(|url| !url.trim().is_empty());
    let badge_name = profile
        .badge
        .as_ref()
        .and_then(|badge| badge.name.clone())
        .unwrap_or_else(|| "Значок".into());
    let status = profile
        .status
        .clone()
        .map(|status| status.trim().to_string())
        .filter(|status| !status.is_empty());
    // Строка фактов: оценка профиля, «в сети / был(а) в сети», «на проекте с».
    let facts = [
        (profile.rating_score > 0)
            .then(|| format!("оценка профиля {}", grouped(profile.rating_score))),
        last_seen(now(), profile.last_activity_time, profile.is_online),
        joined(profile.register_date),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\u{a0}· ");
    let roles: Vec<String> = profile
        .roles
        .iter()
        .map(|role| role.name.clone())
        .filter(|name| !name.trim().is_empty())
        .collect();
    let online = profile.is_online;
    let verified = profile.is_verified;
    let sponsor = profile.is_sponsor;
    let login = profile.login.clone();

    view! {
        <div class="profile-banner" use:hero=profile.login.clone()>
            {cover
                .map(|url| {
                    view! {
                        <div class="profile-cover">
                            {move || {
                                proxy
                                    .get()
                                    .map(|base| {
                                        let src = bridge::image(&Some(base), &url, 1280);
                                        view! { <FadeImage src=src lazy=false /> }
                                    })
                            }}
                        </div>
                    }
                })}
            <div class="profile-head">
                <span class="profile-portrait">
                    <Avatar name=login.clone() src=profile.avatar.clone() width=192 />
                    {online
                        .then(|| {
                            view! {
                                <span class="profile-online" title="В сети">
                                    <span class="sr-only">"В сети"</span>
                                </span>
                            }
                        })}
                </span>
                <div class="stack profile-identity">
                    <div class="profile-name">
                        <h2 class="profile-login">{login}</h2>
                        {verified
                            .then(|| {
                                view! {
                                    <span class="profile-check" title="Проверенный профиль">
                                        <Icon name="check" size=IconSize::Xs />
                                        <span class="sr-only">"Проверенный профиль"</span>
                                    </span>
                                }
                            })}
                        {badge
                            .clone()
                            .map(|url| {
                                let name = badge_name.clone();
                                view! {
                                    {move || {
                                        proxy
                                            .get()
                                            .map(|base| {
                                                let src = bridge::image(&Some(base), &url, 48);
                                                view! {
                                                    <img
                                                        class="profile-badge"
                                                        src=src
                                                        alt=name.clone()
                                                        title=name.clone()
                                                        decoding="async"
                                                    />
                                                }
                                            })
                                    }}
                                }
                            })}
                        {sponsor.then(|| view! { <Badge label="Спонсор" /> })}
                    </div>
                    {status.map(|status| view! { <p class="profile-status">{status}</p> })}
                    {(!facts.is_empty())
                        .then(|| view! { <p class="profile-facts-line">{facts.clone()}</p> })}
                    {(!roles.is_empty())
                        .then(|| {
                            // Цвет роли сервер отдаёт в андроидном порядке
                            // (#AARRGGBB) и без оглядки на контраст — берём
                            // только имя, а вид даёт наш чип (DESIGN.md).
                            view! {
                                <div class="chip-row">
                                    {roles
                                        .clone()
                                        .into_iter()
                                        .map(|name| view! { <span class="chip">{name}</span> })
                                        .collect_view()}
                                </div>
                            }
                        })}
                </div>
            </div>
        </div>
    }
}

/// Ссылки на соцсети, если владелец их не скрыл.
///
/// В ответе это имена страниц, а не адреса: собрать ссылку — дело интерфейса,
/// но домены зашиты в одном месте, а не по кнопкам.
fn social_links(profile: &Profile) -> Vec<(&'static str, String)> {
    if profile.is_social_hidden {
        return Vec::new();
    }
    let filled = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    [
        ("VK", "https://vk.com/", filled(&profile.vk_page)),
        ("Telegram", "https://t.me/", filled(&profile.tg_page)),
        (
            "Instagram",
            "https://instagram.com/",
            filled(&profile.inst_page),
        ),
        ("TikTok", "https://tiktok.com/@", filled(&profile.tt_page)),
        (
            "Discord",
            "https://discord.com/users/",
            filled(&profile.discord_page),
        ),
    ]
    .into_iter()
    .filter_map(|(label, base, page)| page.map(|page| (label, format!("{base}{page}"))))
    .collect()
}

/// Время просмотра словами, как в оригинале: «~ 3 дня 4 часа». Приходит
/// в минутах; часы при сутках опускаются, если их ноль, а минуты
/// показываются только когда часа не набралось.
///
/// Минуты при днях и часах не показываем: счётчик на сервере обновляется
/// раз в несколько часов, и точное «3 д 4 ч 17 мин» было бы враньём.
fn watched_time(minutes: i64) -> String {
    let days = minutes / (60 * 24);
    let hours = minutes / 60 - days * 24;
    let rest = minutes % 60;
    // Коротко и без тильды (`docs/archive/UX-PASS-2.md`, этап 10): число в плитке —
    // `title`, и «~ 3 402 дня 18 часов» не помещалось в неё.
    match (days, hours) {
        (0, 0) => format!("{rest} мин"),
        (0, hours) => format!("{hours} ч"),
        (days, 0) => format!("{} д", grouped(days)),
        (days, hours) => format!("{} д {hours} ч", grouped(days)),
    }
}

#[cfg(test)]
mod tests {
    use super::watched_time;

    #[test]
    fn watched_time_is_short() {
        assert_eq!(watched_time(30), "30 мин");
        assert_eq!(watched_time(60 * 18), "18 ч");
        assert_eq!(watched_time(60 * 24), "1 д");
        assert_eq!(watched_time(60 * 24 * 3 + 60 * 4), "3 д 4 ч");
        assert_eq!(watched_time(60 * 24 * 141 + 60 * 18 + 30), "141 д 18 ч");
        // Разряды у больших чисел дней — как у остальных чисел.
        assert_eq!(watched_time(60 * 24 * 3402 + 60 * 18), "3\u{a0}402 д 18 ч");
    }
}
