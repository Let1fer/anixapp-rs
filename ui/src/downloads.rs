//! Загрузки: очередь и то, что уже скачано, — группами по релизу.
//!
//! Единственный экран, для которого в оригинале образца нет — там скачивание
//! отдано системному загрузчику. Переделка 2026-11-22: таблица и плоский
//! список серий уступили группам. Серии одного тайтла — вместе, под
//! постером и названием релиза, с общим итогом («3 из 12 готово», «5 серий
//! · 1,2 ГБ») и общими действиями: смотреть с первой, к релизу, повторить
//! упавшие, убрать или удалить все. Группа сворачивается. Над списком —
//! итог всей вкладки, в «Скачано» ещё поиск, порядок и «Открыть папку».
//!
//! Строка серии — название, фраза состояния, полоса и одно действие; на
//! телефоне действие — значок в цели 44 и «⋯» (DESIGN.md, «Таблица»).
//!
//! V11 (2026-12-19, `docs/ux/V11.md`, № 6 и № 7): у загрузки есть пауза —
//! кольцо с долей на месте прежней «Отменить» (отмена осталась в «⋮ →
//! Убрать») и чип «Приостановить все / Продолжить все»; шапка — блок из
//! строки «сейчас» (только при очереди), тихой строки итогов со свободным
//! местом и строки «мало места» цветом ошибки. Здесь же диалог «Скачать
//! серии» ([`DownloadDialog`]): его зовёт меню серий на странице релиза.
//! Что уже скачано, сколько займёт загрузка и хватит ли места, решает ядро.
//!
//! Скорость и остаток ядро не считает, и правильно: это свойство показа, а не
//! загрузки. Считаем здесь по разнице между двумя событиями продвижения —
//! данные для этого в событии уже есть.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;

use crate::bridge::{
    self, DownloadEntry, DownloadPlan, DownloadSizes, Downloaded, DownloadsSummary, Episode,
    LocalEpisode, PlanEpisode, ProxyBase, Release, SizeOption,
};
use crate::catalog::{PHONE_QUERY, media_signal};
use crate::components::{EmptyState, ErrorState, FadeImage, MenuButton, MenuItem, Toasts, plural};
use crate::icon::{Icon, IconSize};
use crate::nav::{Nav, Tab};
use crate::player::{EpisodeRef, Player, PlayerHooks};
use crate::release::ActionMenu;

/// Как часто пересчитываем скорость. Чаще — дёрганые числа, реже — вранье.
const SPEED_WINDOW_MS: f64 = 1500.0;

/// Очередь загрузок целиком, общая на приложение (её ведёт оболочка по
/// событию ядра `anix://downloads`). Страница релиза читает из неё, что
/// серия скачана, качается или упала.
#[derive(Clone, Copy)]
pub struct Queue(pub RwSignal<Vec<DownloadEntry>>);

/// Состояние серии на диске для строки серии: вид (`queued`, `running`,
/// `paused`, `done`, `failed`), доля в процентах и номер записи очереди.
/// `paused` — с V11: загрузка остановлена человеком, доля сохранена.
pub fn episode_state(
    queue: &[DownloadEntry],
    release_id: i64,
    source_id: Option<i64>,
    voiceover_id: Option<i64>,
    position: i32,
) -> Option<(&'static str, u32, u64)> {
    queue
        .iter()
        .filter(|entry| entry.release_id == release_id && entry.position == position)
        // Скачана — та озвучка и тот источник, что выбраны: серия другой
        // озвучки — другой файл.
        .filter(|entry| source_id.is_none_or(|id| entry.source_id == 0 || entry.source_id == id))
        .filter(|entry| {
            voiceover_id.is_none_or(|id| entry.voiceover_id == 0 || entry.voiceover_id == id)
        })
        // Готовая важнее упавшей попытки той же серии.
        .min_by_key(|entry| match status_kind(entry) {
            "done" => 0,
            "running" => 1,
            "paused" => 2,
            "queued" => 3,
            _ => 4,
        })
        .map(|entry| {
            (
                status_kind(entry),
                (progress(entry) * 100.0).round() as u32,
                entry.id,
            )
        })
}

/// Замер продвижения: сколько байт и когда.
#[derive(Clone, Copy)]
struct Tick {
    bytes: f64,
    at: f64,
}

#[component]
pub fn Downloads() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    // Какой скачанный файл ждёт подтверждения удаления.
    let confirm_delete = RwSignal::new(None::<String>);
    let nav = expect_context::<Nav>();

    let queue = RwSignal::new(Vec::<DownloadEntry>::new());
    let library = RwSignal::new(Vec::<Downloaded>::new());
    // Отказ ядра по вкладке. Ошибка заменяет пустоту, а не стоит рядом
    // (DESIGN.md, «Состояния списка»; приложение Г ТЗ, п. 4): пустой список
    // при отказе значит «не знаем», а не «очередь пуста».
    let failure = RwSignal::new(String::new());
    let library_failure = RwSignal::new(String::new());
    // Скорость по идентификатору загрузки: сравниваем два замера подряд.
    let speeds = RwSignal::new(HashMap::<u64, f64>::new());
    let ticks = StoredValue::new(HashMap::<u64, Tick>::new());
    // Место на диске и сколько ещё нужно очереди — считает ядро, оно же
    // решает, что места мало.
    let space = RwSignal::new(DownloadsSummary::default());

    let refresh = move || {
        leptos::task::spawn_local(async move {
            match bridge::downloads().await {
                Ok(entries) => {
                    let now = now_ms();
                    // После `await` — только `try_*`: экран мог уйти вместе с
                    // сигналами, пока шёл ответ (CLAUDE.md).
                    let _ = ticks.try_update_value(|previous| {
                        let mut fresh = HashMap::new();
                        let _ = speeds.try_update(|speeds| {
                            for entry in &entries {
                                let bytes = entry.bytes as f64;
                                if let Some(before) = previous.get(&entry.id) {
                                    let elapsed = now - before.at;
                                    if elapsed >= SPEED_WINDOW_MS {
                                        let speed = (bytes - before.bytes) / (elapsed / 1000.0);
                                        speeds.insert(entry.id, speed.max(0.0));
                                        fresh.insert(entry.id, Tick { bytes, at: now });
                                    } else {
                                        fresh.insert(entry.id, *before);
                                    }
                                } else {
                                    fresh.insert(entry.id, Tick { bytes, at: now });
                                }
                            }
                            speeds.retain(|id, _| entries.iter().any(|entry| entry.id == *id));
                        });
                        *previous = fresh;
                    });
                    let _ = queue.try_set(entries);
                    let _ = failure.try_set(String::new());
                }
                Err(error) => {
                    let _ = failure.try_set(error.human());
                }
            }
        });
        leptos::task::spawn_local(async move {
            match bridge::library().await {
                Ok(found) => {
                    let _ = library.try_set(found);
                    let _ = library_failure.try_set(String::new());
                }
                Err(error) => {
                    let _ = library_failure.try_set(error.human());
                }
            }
        });
        // Сводка места — молча: без неё шапка просто не скажет «свободно».
        leptos::task::spawn_local(async move {
            if let Ok(found) = bridge::downloads_summary().await {
                let _ = space.try_set(found);
            }
        });
    };

    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            refresh();
        }
    });
    // Экран не размонтируется (ADR-011): библиотеку могли пополнить или
    // почистить, пока он был скрыт, — перечитываем при возврате на экран и
    // при открытии вкладки «Скачано».
    let active = crate::screen::is_active();
    Effect::new(move |previous: Option<bool>| {
        let now = active.get();
        if previous == Some(false) && now {
            refresh();
        }
        now
    });
    // Ядро само сообщает о продвижении — опрашивать очередь незачем.
    bridge::on_event("anix://downloads", move |_| refresh());

    // Скачанная серия в своём плеере — без сети (этап 4a). Ядро само
    // подменит размотку файлом с диска: фронт передаёт тот же эмбед, что и
    // на странице релиза, и ветки «офлайн» здесь нет.
    let watching = RwSignal::new(None::<EpisodeRef>);
    let tickets = StoredValue::new(0u32);
    let play = move |episode: LocalEpisode| {
        tickets.update_value(|ticket| *ticket += 1);
        watching.set(Some(EpisodeRef {
            embed: episode.embed_url,
            release_id: episode.release_id,
            source_id: episode.source_id,
            voiceover_id: episode.voiceover_id,
            position: episode.position,
            title: episode.title,
            image: None,
            start: None,
            ticket: tickets.get_value(),
            reveal: false,
        }));
    };
    // Соседи по релизу и источнику — то, что тоже скачано: панель серий
    // плеера показывает их, и без сети можно идти по ним дальше.
    let siblings = move || {
        let Some(current) = watching.get() else {
            return Vec::new();
        };
        let mut found: Vec<LocalEpisode> = library
            .get()
            .into_iter()
            .filter_map(|item| item.episode)
            .filter(|episode| {
                episode.release_id == current.release_id && episode.source_id == current.source_id
            })
            .collect();
        found.sort_by_key(|episode| episode.position);
        found.dedup_by_key(|episode| episode.position);
        found
    };
    let hooks = PlayerHooks {
        beside_column: Signal::stored(false),
        episodes: Signal::derive(move || {
            siblings()
                .into_iter()
                .map(|episode| Episode {
                    position: episode.position,
                    name: None,
                    url: Some(episode.embed_url),
                    is_filler: false,
                    quality: None,
                })
                .collect()
        }),
        marks: Signal::derive(Vec::new),
        voiceovers: Signal::derive(Vec::new),
        voiceover_id: Signal::derive(move || watching.get().map(|episode| episode.voiceover_id)),
        on_episode: Callback::new(move |(position, _auto): (i32, bool)| {
            let next = siblings()
                .into_iter()
                .find(|episode| episode.position == position);
            if let Some(episode) = next {
                play(episode);
            }
        }),
        // Озвучку без сети не сменить: скачана одна.
        on_voiceover: Callback::new(|_| {}),
    };

    // Действия строки — общие для таблицы и строк телефона.
    // Пауза и продолжение: ядро само шлёт событие очереди, перечитывать
    // руками незачем.
    let pause = move |id: u64| {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::pause_download(id).await {
                toasts.failure("Не приостановилось", &error);
            }
        });
    };
    let resume = move |id: u64| {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::resume_download(id).await {
                toasts.failure("Не продолжилось", &error);
            }
        });
    };
    let pause_all = move || {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::pause_downloads().await {
                toasts.failure("Не приостановилось", &error);
            }
        });
    };
    let resume_all = move || {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::resume_downloads().await {
                toasts.failure("Не продолжилось", &error);
            }
        });
    };
    let retry = move |id: u64| {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::retry_download(id).await {
                toasts.failure("Не повторилось", &error);
            }
            refresh();
        });
    };
    let remove = move |id: u64| {
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::remove_download(id).await {
                toasts.failure("Не убралось", &error);
            }
            refresh();
        });
    };
    let delete = move |path: String| {
        confirm_delete.set(None);
        // Запись очереди уходит вместе с файлом: по ней релиз считает серию
        // скачанной, и без файла это было бы неправдой.
        let ids: Vec<u64> = queue
            .get_untracked()
            .iter()
            .filter(|entry| entry.path == path)
            .map(|entry| entry.id)
            .collect();
        leptos::task::spawn_local(async move {
            match bridge::delete_downloaded(&path).await {
                Ok(()) => {
                    for id in ids {
                        let _ = bridge::remove_download(id).await;
                    }
                    toasts.show("Файл удалён", None);
                }
                Err(error) => toasts.failure("Не удалилось", &error),
            }
            refresh();
        });
    };
    let narrow = media_signal(PHONE_QUERY);
    let proxy = expect_context::<ProxyBase>().0;

    // Релизы групп — ради постера и перехода «К релизу». Запрашиваем каждый
    // один раз за жизнь экрана: название и обложка у релиза не меняются, а
    // групп обычно несколько.
    let releases = RwSignal::new(HashMap::<i64, Release>::new());
    let asked = StoredValue::new(HashSet::<i64>::new());
    Effect::new(move |_| {
        let mut wanted: Vec<i64> = queue
            .get()
            .iter()
            .map(|entry| entry.release_id)
            .chain(
                library
                    .get()
                    .iter()
                    .filter_map(|item| item.episode.as_ref().map(|e| e.release_id)),
            )
            .filter(|id| *id > 0)
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        for id in wanted {
            if asked.with_value(|asked| asked.contains(&id)) {
                continue;
            }
            asked.update_value(|asked| {
                asked.insert(id);
            });
            leptos::task::spawn_local(async move {
                if let Ok(Some(release)) = bridge::release(id).await {
                    let _ = releases.try_update(|known| {
                        known.insert(id, release);
                    });
                }
            });
        }
    });

    // Имена озвучек для записей, которые своего имени не хранят (скачаны
    // до 2026-11-22): справочник тянем один раз и только если такая запись
    // есть. Без сети имени не будет — группа покажется без озвучки.
    let voices = RwSignal::new(HashMap::<i64, String>::new());
    let voices_asked = StoredValue::new(false);
    Effect::new(move |_| {
        let nameless = queue.with(|queue| {
            queue
                .iter()
                .any(|entry| entry.voiceover.is_none() && entry.voiceover_id > 0)
        }) || library.with(|library| {
            library
                .iter()
                .filter_map(|item| item.episode.as_ref())
                .any(|episode| episode.voiceover.is_none() && episode.voiceover_id > 0)
        });
        if !nameless || voices_asked.get_value() {
            return;
        }
        voices_asked.set_value(true);
        leptos::task::spawn_local(async move {
            if let Ok(found) = bridge::voiceover_types().await {
                let _ = voices.try_set(
                    found
                        .into_iter()
                        .map(|voice| (voice.id, voice.name))
                        .collect(),
                );
            }
        });
    });

    // Один список (2026-11-22): серии релиза — вместе, скачанные и те, что
    // ещё качаются. Вкладок «Очередь» и «Скачано» больше нет: серию, которая
    // докачалась, приходилось искать на другой вкладке, а идущей загрузки
    // не было видно рядом с уже скачанными сериями того же тайтла.
    let order = RwSignal::new("recent".to_string());
    let search = RwSignal::new(String::new());
    let groups = Memo::new(move |_| {
        let needle = search.get().trim().to_lowercase();
        let mut groups = group_all(&queue.get(), &library.get());
        if !needle.is_empty() {
            groups.retain(|group| group.title.to_lowercase().contains(&needle));
        }
        // Релизы с идущей загрузкой — всегда наверху, дальше — выбранный
        // порядок.
        match order.get().as_str() {
            "size" => groups.sort_by_key(|group| std::cmp::Reverse(group.bytes())),
            "title" => groups.sort_by(|a, b| a.title.cmp(&b.title)),
            _ => groups.sort_by(|a, b| b.modified().cmp(&a.modified()).then(a.title.cmp(&b.title))),
        }
        groups.sort_by_key(|group| !group.busy());
        groups
    });
    let nothing = Signal::derive(move || {
        queue.with(|queue| pending(queue).is_empty()) && library.with(Vec::is_empty)
    });

    // Свёрнутые группы. Свёрнутость живёт отдельно от данных: группа
    // перерисовывается на каждом шаге загрузки, а выбор человека — нет.
    let collapsed = RwSignal::new(HashSet::<String>::new());
    let toggle = move |key: String| {
        collapsed.update(|set| {
            if !set.remove(&key) {
                set.insert(key);
            }
        });
    };
    // Какая группа ждёт подтверждения «удалить все серии».
    let confirm_group = RwSignal::new(None::<String>);
    let delete_group = move |paths: Vec<String>, ids: Vec<u64>| {
        confirm_group.set(None);
        leptos::task::spawn_local(async move {
            let mut removed = 0;
            for path in &paths {
                match bridge::delete_downloaded(path).await {
                    Ok(()) => removed += 1,
                    Err(error) => toasts.failure("Не удалилось", &error),
                }
            }
            // Записи очереди уходят вместе с файлами: иначе релиз считал
            // бы серию скачанной, а недокачанное качалось бы дальше.
            for id in ids {
                let _ = bridge::remove_download(id).await;
            }
            if removed > 0 {
                toasts.show(
                    format!(
                        "Удалено {removed} {}",
                        plural(removed, "серия", "серии", "серий")
                    ),
                    None,
                );
            }
            refresh();
        });
    };
    let retry_all = move |ids: Vec<u64>| {
        leptos::task::spawn_local(async move {
            for id in ids {
                if let Err(error) = bridge::retry_download(id).await {
                    toasts.failure("Не повторилось", &error);
                }
            }
            refresh();
        });
    };
    let failed_ids = Signal::derive(move || {
        queue
            .get()
            .iter()
            .filter(|entry| status_kind(entry) == "failed")
            .map(|entry| entry.id)
            .collect::<Vec<_>>()
    });

    // Блок шапки (V11, № 7). Первая строка — что происходит: только при
    // очереди, на паузе или после сбоя. Вторая, тихая, — что на устройстве,
    // всегда. Третья — «мало места», когда так решило ядро.
    let counts = Memo::new(move |_| queue.with(|entries| Counts::of(entries)));
    let now_line = Signal::derive(move || {
        let counts = counts.get();
        let speed: f64 = speeds.with(|speeds| speeds.values().sum());
        let left = space.with(|space| space.queue_bytes_left);
        activity_line(&counts, eta_text(left, speed))
    });
    let failed_tail = Signal::derive(move || failed_line(&counts.get()));
    let totals = Signal::derive(move || {
        let (count, bytes) = library.with(|items| {
            (
                items.len(),
                items.iter().map(|item| item.bytes).sum::<u64>(),
            )
        });
        space.with(|space| totals_line(count, bytes, space.free_bytes, space.low_space))
    });
    let low = Signal::derive(move || {
        space.with(|space| {
            space
                .low_space
                .then(|| low_line(space.free_bytes.unwrap_or(0), space.missing_bytes))
        })
    });
    // Чип «Приостановить все / Продолжить все» — только при очереди.
    let bulk = Signal::derive(move || {
        let counts = counts.get();
        if counts.running + counts.queued > 0 {
            Some(false)
        } else if counts.paused > 0 {
            Some(true)
        } else {
            None
        }
    });

    let poster = move |release_id: i64, title: String| {
        let letter = title
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        view! {
            <span class="poster downloads-group-poster" aria-hidden="true">
                {move || {
                    let image = releases.with(|known| known.get(&release_id).and_then(|release| release.image.clone()));
                    match (proxy.get(), image) {
                        (Some(base), Some(url)) => {
                            let src = bridge::image(&Some(base), &url, 120);
                            view! { <FadeImage src=src /> }.into_any()
                        }
                        _ => view! { <span class="poster-letter">{letter.clone()}</span> }.into_any(),
                    }
                }}
            </span>
        }
    };
    // Переход к релизу. Релиз ещё не приехал (нет сети) — открываем по
    // номеру и названию: страница релиза догрузит остальное сама.
    let open_release = move |release_id: i64, title: String| {
        let release = releases
            .with_untracked(|known| known.get(&release_id).cloned())
            .unwrap_or_else(|| Release {
                id: release_id,
                title_ru: Some(title),
                ..Release::default()
            });
        nav.open_release(release);
    };

    view! {
        <div class="stack downloads">

            // Шапка (V11, № 7): поиск, блок «сейчас / на устройстве / мало
            // места», ряд чипов. На телефоне — в этом порядке столбцом; от
            // 720 блок встаёт слева в строке управления (каскадом, `order`).
            <Show when=move || !nothing.get()>
                <div class="downloads-head">
                    <label class="downloads-search">
                        <Icon name="magnifying-glass" size=IconSize::Lg />
                        <span class="sr-only">"Найти в загрузках"</span>
                        <input
                            class="downloads-search-input"
                            type="search"
                            placeholder="Найти в загрузках"
                            prop:value=move || search.get()
                            on:input=move |event| search.set(event_target_value(&event))
                        />
                    </label>
                    <div class="downloads-status" aria-live="polite">
                        <Show when=move || now_line.with(|line| line.is_some()) || failed_tail.with(|line| line.is_some())>
                            <p class="downloads-now" data-downloads-now="">
                                {move || now_line.get()}
                                {move || {
                                    let tail = failed_tail.get()?;
                                    // Без первой половины строка начинается со сбоя.
                                    let text = if now_line.with(|line| line.is_some()) {
                                        format!(" · {tail}")
                                    } else {
                                        capitalize(&tail)
                                    };
                                    Some(view! { <span class="downloads-now-failed">{text}</span> })
                                }}
                            </p>
                        </Show>
                        <Show when=move || !totals.with(|line| line.is_empty())>
                            <p class="downloads-summary">{move || totals.get()}</p>
                        </Show>
                        <Show when=move || low.with(|line| line.is_some())>
                            <p class="downloads-low" role="status">
                                <Icon name="warning" size=IconSize::Sm />
                                <span>{move || low.get()}</span>
                            </p>
                        </Show>
                    </div>
                    <div class="toolbar" role="toolbar" aria-label="Загрузки">
                        <MenuButton
                            label=Signal::derive(move || {
                                let name = ORDER
                                    .iter()
                                    .find(|(id, _)| *id == order.get())
                                    .map(|(_, label)| *label)
                                    .unwrap_or("Недавние");
                                name.to_string()
                            })
                            aria_label=Signal::derive(move || {
                                let name = ORDER
                                    .iter()
                                    .find(|(id, _)| *id == order.get())
                                    .map(|(_, label)| *label)
                                    .unwrap_or("Недавние");
                                format!("Порядок: {name}")
                            })
                            kind=crate::components::ButtonKind::Chip
                            items=Signal::derive(|| {
                                ORDER.iter().map(|(id, label)| MenuItem::new(id, label)).collect()
                            })
                            on_pick=Callback::new(move |id: String| order.set(id))
                            selected=Signal::derive(move || Some(order.get()))
                            anchor="downloads-sort"
                        />
                        // Один узел на оба состояния: подпись и значок
                        // меняются на месте, фокус после нажатия остаётся.
                        <Show when=move || bulk.with(|value| value.is_some())>
                            <button
                                class="chip chip--button chip--icon"
                                type="button"
                                data-downloads-bulk=move || if bulk.get() == Some(true) { "resume" } else { "pause" }
                                on:click=move |_| {
                                    if bulk.get_untracked() == Some(true) { resume_all() } else { pause_all() }
                                }
                            >
                                <Icon
                                    name=Signal::derive(move || {
                                        if bulk.get() == Some(true) { "play" } else { "pause" }.to_string()
                                    })
                                    filled=true
                                    size=IconSize::Md
                                />
                                {move || if bulk.get() == Some(true) { "Продолжить все" } else { "Приостановить все" }}
                            </button>
                        </Show>
                        <Show when=move || !failed_ids.with(|value| value.is_empty())>
                            <button class="chip chip--button chip--icon" type="button" on:click=move |_| retry_all(failed_ids.get_untracked())>
                                <Icon name="arrow-clockwise" size=IconSize::Md />
                                "Повторить упавшие"
                            </button>
                        </Show>
                        <Show when=move || !narrow.get()>
                            <button
                                class="btn btn--ghost btn--text"
                                type="button"
                                title="Открыть каталог загрузок в Finder или Проводнике"
                                on:click=move |_| {
                                    leptos::task::spawn_local(async move {
                                        if let Err(error) = bridge::reveal_downloads().await {
                                            toasts.failure("Папка не открылась", &error);
                                        }
                                    });
                                }
                            >
                                <Icon name="arrow-square-out" />
                                "Открыть папку"
                            </button>
                        </Show>
                    </div>
                </div>
            </Show>

            // Плеер над списком.
            <Show when=move || watching.with(|value| value.is_some())>
                <section class="downloads-player" aria-label="Просмотр скачанного">
                    <div class="downloads-player-head">
                        <h2 class="downloads-player-title">
                            {move || watching.get().map(|episode| format!("{} — {} серия", release_title(&episode.title), episode.position))}
                        </h2>
                        <button class="btn btn--ghost" type="button" data-downloads-close="" on:click=move |_| watching.set(None)>
                            "Закрыть"
                        </button>
                    </div>
                    <Player episode=Signal::derive(move || watching.get()) hooks=hooks />
                </section>
            </Show>

            // Ошибка заменяет пустоту, а не стоит рядом; показанное при сбое
            // остаётся на месте.
            <Show when=move || !failure.with(|value| value.is_empty()) || !library_failure.with(|value| value.is_empty())>
                <ErrorState
                    title="Загрузки не прочитались"
                    message=Signal::derive(move || {
                        let queue = failure.get();
                        if queue.is_empty() { library_failure.get() } else { queue }
                    })
                    on_retry=Callback::new(move |()| refresh())
                />
            </Show>

            <Show when=move || nothing.get() && failure.with(|value| value.is_empty()) && library_failure.with(|value| value.is_empty())>
                <EmptyState
                    title="Загрузок нет"
                    hint="Серию можно скачать из её строки на странице релиза — и смотреть без сети."
                    action="В каталог"
                    on_action=Callback::new(move |_| nav.select(Tab::Catalog))
                    icon="download-simple"
                />
            </Show>
            <Show when=move || !nothing.get() && groups.with(|value| value.is_empty())>
                <EmptyState
                    title="Ничего не нашлось"
                    hint="В загрузках нет релиза с таким названием."
                    icon="magnifying-glass"
                    compact=true
                />
            </Show>

            <ul class="downloads-groups" aria-label="Загрузки">
                <For
                    each=move || groups.get()
                    key=|group| group.key.clone()
                    children=move |group| {
                        let key = group.key.clone();
                        let release_id = group.release_id;
                        let title = group.title.clone();
                        let current = {
                            let key = key.clone();
                            Memo::new(move |_| groups.get().into_iter().find(|found| found.key == key))
                        };
                        let files = Signal::derive(move || current.get().map(|group| group.files).unwrap_or_default());
                        let entries = Signal::derive(move || current.get().map(|group| group.entries).unwrap_or_default());
                        // Озвучка — первой в итоге группы: по ней и выбирают,
                        // какую из двух загрузок одного тайтла смотреть.
                        let meta = Signal::derive(move || {
                            let Some(group) = current.get() else {
                                return String::new();
                            };
                            let voice = voices.with(|known| group.voiceovers(known)).join(", ");
                            let meta = group.meta();
                            if voice.is_empty() { meta } else { format!("{voice} · {meta}") }
                        });
                        let share = Signal::derive(move || group_progress(&entries.get()) * 100.0);
                        let first = Signal::derive(move || files.get().into_iter().find_map(|item| item.episode));
                        let failed = Signal::derive(move || {
                            entries
                                .get()
                                .iter()
                                .filter(|entry| status_kind(entry) == "failed")
                                .map(|entry| entry.id)
                                .collect::<Vec<_>>()
                        });
                        let open_key = key.clone();
                        let folded = {
                            let key = key.clone();
                            Signal::derive(move || collapsed.with(|set| set.contains(&key)))
                        };
                        let asking = key.clone();
                        let confirm_key = key.clone();
                        let menu_title = title.clone();
                        let menu_items = Signal::derive(move || {
                            let mut items = Vec::new();
                            if release_id > 0 {
                                items.push(MenuItem::new("open", "К релизу"));
                            }
                            if !failed.with(|value| value.is_empty()) {
                                items.push(MenuItem::new("retry", "Повторить упавшие"));
                            }
                            items.push(MenuItem::new("delete", "Удалить все серии").danger());
                            items
                        });
                        view! {
                            <li class="downloads-group" class:downloads-group--folded=folded>
                                <div class="downloads-group-head">
                                    // Постер и название ведут к релизу (замечание
                                    // владельца: из загрузок нужен переход) — так
                                    // же, как карточка в каталоге. Сворачивает
                                    // группу своя кнопка-каретка рядом. У файлов,
                                    // подложенных вручную, релиза нет — там
                                    // название сворачивает группу, как раньше.
                                    <button
                                        class="downloads-group-toggle"
                                        type="button"
                                        title=(release_id > 0).then_some("Открыть релиз")
                                        on:click={
                                            let key = open_key.clone();
                                            let title = title.clone();
                                            move |_| {
                                                if release_id > 0 {
                                                    open_release(release_id, title.clone());
                                                } else {
                                                    toggle(key.clone());
                                                }
                                            }
                                        }
                                    >
                                        {poster(release_id, title.clone())}
                                        <span class="downloads-group-text">
                                            <span class="downloads-group-title">{title.clone()}</span>
                                            <span class="downloads-group-meta">{move || meta.get()}</span>
                                            // Полоса группы — только пока в ней что-то качается.
                                            <Show when=move || !entries.with(|value| value.is_empty())>
                                                <span class="downloads-row-bar downloads-group-bar" aria-hidden="true">
                                                    <span class="bar-fill" style=move || format!("width: {:.0}%", share.get())></span>
                                                </span>
                                            </Show>
                                        </span>
                                    </button>
                                    <button
                                        class="btn btn--ghost downloads-row-action downloads-group-caret"
                                        type="button"
                                        aria-label=move || if folded.get() { "Развернуть серии" } else { "Свернуть серии" }
                                        aria-expanded=move || (!folded.get()).to_string()
                                        on:click=move |_| toggle(open_key.clone())
                                    >
                                        <Icon name="caret-down" size=IconSize::Lg />
                                    </button>
                                    // «Смотреть» — с первой скачанной серии группы:
                                    // дальше плеер сам ведёт по соседям из скачанного.
                                    <Show when=move || first.with(|value| value.is_some())>
                                        <button
                                            class="btn btn--secondary downloads-group-play"
                                            type="button"
                                            aria-label="Смотреть"
                                            on:click=move |_| {
                                                if let Some(episode) = first.get_untracked() {
                                                    play(episode);
                                                }
                                            }
                                        >
                                            <Icon name="play" filled=true size=IconSize::Md />
                                            <span class="sr-only">"Смотреть"</span>
                                        </button>
                                    </Show>
                                    <ActionMenu
                                        label="Действия с релизом"
                                        items=menu_items
                                        on_pick=Callback::new(move |picked: String| match picked.as_str() {
                                            "open" => open_release(release_id, menu_title.clone()),
                                            "retry" => retry_all(failed.get_untracked()),
                                            "delete" => confirm_group.set(Some(confirm_key.clone())),
                                            _ => {}
                                        })
                                        anchor=format!("download-group-{release_id}")
                                        class="btn btn--ghost downloads-row-action"
                                    />
                                </div>
                                <Show when=move || confirm_group.get().as_deref() == Some(asking.as_str())>
                                    <span class="comment-confirm downloads-group-confirm" role="alertdialog" aria-label="Удалить все серии?">
                                        <span>
                                            {move || {
                                                let count = files.with(|value| value.len()) + entries.with(|value| value.len());
                                                format!("Удалить с диска {count} {}?", plural(count as i64, "серию", "серии", "серий"))
                                            }}
                                        </span>
                                        <button
                                            class="btn btn--danger"
                                            type="button"
                                            on:click=move |_| {
                                                let paths = files.get_untracked().into_iter().map(|item| item.path).collect();
                                                let mut ids: Vec<u64> = entries.get_untracked().iter().map(|entry| entry.id).collect();
                                                ids.extend(done_ids(&queue.get_untracked(), release_id));
                                                delete_group(paths, ids);
                                            }
                                        >
                                            "Удалить"
                                        </button>
                                        <button class="btn btn--ghost" type="button" on:click=move |_| confirm_group.set(None)>
                                            "Отмена"
                                        </button>
                                    </span>
                                </Show>
                                <Show when=move || !folded.get()>
                                    // Серии плиткой: сперва то, что качается, —
                                    // за ним следят, — потом скачанное по номерам.
                                    <ul class="downloads-rows downloads-rows--episodes">
                                        <For
                                            each=move || entries.get()
                                            // Ключ — номер записи, и только он. С байтами
                                            // и сегментами в ключе строка пересоздавалась
                                            // на каждом проценте: кнопка «Отменить»
                                            // менялась под пальцем, а фокус падал на body.
                                            // Долю и состояние строка читает сама.
                                            key=|entry| entry.id
                                            children=move |entry| pending_row(entry, entries, speeds, pause, resume, retry, remove)
                                        />
                                        <For
                                            each=move || files.get()
                                            key=|item| item.path.clone()
                                            children=move |item| library_row(item, confirm_delete, play, delete)
                                        />
                                    </ul>
                                </Show>
                            </li>
                        }
                    }
                />
            </ul>
        </div>
    }
}

/// Порядок групп.
const ORDER: [(&str, &str); 3] = [
    ("recent", "Недавние"),
    ("title", "Название"),
    ("size", "Размер"),
];

/// Релиз в загрузках: скачанные файлы и записи очереди, которые ещё не
/// стали файлом (ждут, качаются, упали).
#[derive(Clone, PartialEq)]
struct Group {
    key: String,
    release_id: i64,
    title: String,
    files: Vec<Downloaded>,
    entries: Vec<DownloadEntry>,
}

impl Group {
    fn bytes(&self) -> u64 {
        self.files.iter().map(|item| item.bytes).sum()
    }

    fn modified(&self) -> i64 {
        self.files
            .iter()
            .filter_map(|item| item.modified)
            .max()
            .unwrap_or(0)
    }

    /// Озвучки серий группы, без повторов: имя из записи очереди, а у
    /// записей без имени — из справочника.
    fn voiceovers(&self, known: &HashMap<i64, String>) -> Vec<String> {
        let files = self
            .files
            .iter()
            .filter_map(|item| item.episode.as_ref())
            .map(|episode| (episode.voiceover_id, episode.voiceover.clone()));
        let entries = self
            .entries
            .iter()
            .map(|entry| (entry.voiceover_id, entry.voiceover.clone()));
        let mut names: Vec<String> = Vec::new();
        for (id, name) in files.chain(entries) {
            let name = name.or_else(|| known.get(&id).cloned());
            if let Some(name) = name.filter(|name| !name.trim().is_empty())
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        names
    }

    /// В группе что-то ждёт, качается или стоит на паузе.
    fn busy(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(status_kind(entry), "queued" | "running" | "paused"))
    }

    /// «5 серий · 1,2 ГБ · загружается 2 · на паузе 1 · с ошибкой 1».
    fn meta(&self) -> String {
        let mut parts = Vec::new();
        if !self.files.is_empty() {
            parts.push(format!(
                "{} {} · {}",
                self.files.len(),
                plural(self.files.len() as i64, "серия", "серии", "серий"),
                format_bytes(self.bytes() as f64),
            ));
        }
        let count = |kind: &str| {
            self.entries
                .iter()
                .filter(|entry| status_kind(entry) == kind)
                .count()
        };
        for (kind, said) in [
            ("running", "загружается"),
            ("paused", "на паузе"),
            ("queued", "в очереди"),
            ("failed", "с ошибкой"),
        ] {
            if count(kind) > 0 {
                parts.push(format!("{said} {}", count(kind)));
            }
        }
        capitalize(&parts.join(" · "))
    }
}

/// Записи очереди, которые ещё не стали файлом.
fn pending(queue: &[DownloadEntry]) -> Vec<&DownloadEntry> {
    queue
        .iter()
        .filter(|entry| status_kind(entry) != "done")
        .collect()
}

/// Готовые записи очереди релиза: уходят вместе с файлами при «удалить все».
fn done_ids(queue: &[DownloadEntry], release_id: i64) -> Vec<u64> {
    queue
        .iter()
        .filter(|entry| {
            release_id > 0 && entry.release_id == release_id && status_kind(entry) == "done"
        })
        .map(|entry| entry.id)
        .collect()
}

/// Ключ группы: номер релиза, а без него — название. До 2026-11-22 каталог
/// назывался «Тайтл — N серия», и серии одного релиза лежат в разных —
/// поэтому по номеру, а не по каталогу.
fn group_key(release_id: i64, title: &str) -> String {
    if release_id > 0 {
        format!("r{release_id}")
    } else {
        format!("t{title}")
    }
}

/// Всё, что есть в загрузках, группами по релизу.
fn group_all(queue: &[DownloadEntry], library: &[Downloaded]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let slot = |groups: &mut Vec<Group>, release_id: i64, title: &str| -> usize {
        let key = group_key(release_id, title);
        match groups.iter().position(|group| group.key == key) {
            Some(index) => index,
            None => {
                groups.push(Group {
                    key,
                    release_id,
                    title: title.to_string(),
                    files: Vec::new(),
                    entries: Vec::new(),
                });
                groups.len() - 1
            }
        }
    };
    for item in library {
        let release_id = item
            .episode
            .as_ref()
            .map_or(0, |episode| episode.release_id);
        let index = slot(&mut groups, release_id, release_title(&item.title));
        groups[index].files.push(item.clone());
    }
    for entry in pending(queue) {
        let index = slot(&mut groups, entry.release_id, release_title(&entry.title));
        groups[index].entries.push(entry.clone());
    }
    for group in &mut groups {
        group.files.sort_by(|a, b| {
            episode_number(a)
                .cmp(&episode_number(b))
                .then_with(|| a.name.cmp(&b.name))
        });
        group.entries.sort_by_key(|entry| entry.position);
    }
    groups
}

/// Название релиза без хвоста «— N серия»: так до 2026-11-22 называлась
/// запись очереди и её каталог.
fn release_title(title: &str) -> &str {
    let Some((head, tail)) = title.rsplit_once(" — ") else {
        return title;
    };
    let number = tail.strip_suffix(" серия").unwrap_or("");
    if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
        head
    } else {
        title
    }
}

/// Номер серии скачанного файла: из очереди, иначе из имени «07 серия».
fn episode_number(item: &Downloaded) -> i32 {
    item.episode
        .as_ref()
        .map(|episode| episode.position)
        .or_else(|| {
            item.name
                .split(|c: char| !c.is_ascii_digit())
                .find(|part| !part.is_empty())
                .and_then(|digits| digits.parse().ok())
        })
        .unwrap_or(i32::MAX)
}

/// Доля группы: среднее по сериям, готовая серия — целая.
fn group_progress(entries: &[DownloadEntry]) -> f64 {
    if entries.is_empty() {
        return 0.0;
    }
    let sum: f64 = entries
        .iter()
        .map(|entry| {
            if status_kind(entry) == "done" {
                1.0
            } else {
                progress(entry)
            }
        })
        .sum();
    sum / entries.len() as f64
}

fn capitalize(line: &str) -> String {
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Плитка серии, которая ещё не стала файлом: ждёт, качается, стоит на
/// паузе или упала. Номер, фраза состояния, полоса; одно действие значком,
/// остальное в «⋯». У качающейся и остановленной действие — кольцо с долей:
/// нажатие ставит на паузу, второе — продолжает (V11, № 7).
fn pending_row(
    first: DownloadEntry,
    entries: Signal<Vec<DownloadEntry>>,
    speeds: RwSignal<HashMap<u64, f64>>,
    pause: impl Fn(u64) + Copy + Send + Sync + 'static,
    resume: impl Fn(u64) + Copy + Send + Sync + 'static,
    retry: impl Fn(u64) + Copy + Send + Sync + 'static,
    remove: impl Fn(u64) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let id = first.id;
    let position = first.position;
    // Запись читается из очереди, а не из аргумента: строка живёт, пока
    // жива запись, и меняет на месте фразу, полосу и вид кнопки.
    let entry = Memo::new(move |_| {
        entries
            .with(|all| all.iter().find(|entry| entry.id == id).cloned())
            .unwrap_or_else(|| first.clone())
    });
    let kind = Memo::new(move |_| entry.with(status_kind));
    let note = move || {
        let speed = speeds.with(|speeds| speeds.get(&id).copied().unwrap_or(0.0));
        entry.with(|entry| queue_note(entry, speed))
    };
    let label = move || match kind.get() {
        "running" => "Приостановить",
        "paused" => "Продолжить",
        "failed" => "Повторить",
        _ => "Убрать",
    };
    let icon = Signal::derive(move || {
        match kind.get() {
            "failed" => "arrow-clockwise",
            _ => "x",
        }
        .to_string()
    });
    let state_icon = Signal::derive(move || {
        match kind.get() {
            "running" => "download-simple",
            "paused" => "pause",
            "failed" => "warning",
            _ => "clock",
        }
        .to_string()
    });
    let ringed = Memo::new(move |_| matches!(kind.get(), "running" | "paused"));
    let more = move || matches!(kind.get(), "running" | "paused" | "failed");
    let share = Signal::derive(move || entry.with(progress) * 100.0);
    view! {
        <li class="downloads-row downloads-episode" data-status=move || kind.get()>
            <span class="downloads-episode-play">
                <Icon name=state_icon size=IconSize::Lg />
                <span class="downloads-row-title">{format!("{position} серия")}</span>
                <span
                    class="downloads-row-note"
                    title=move || entry.with(|entry| entry.error().unwrap_or_default())
                >
                    {note}
                </span>
            </span>
            <button
                class="btn btn--ghost downloads-row-action"
                type="button"
                data-downloads-toggle=move || ringed.get().then(|| kind.get())
                aria-label=label
                title=label
                on:click=move |_| match kind.get_untracked() {
                    "running" => pause(id),
                    "paused" => resume(id),
                    "failed" => retry(id),
                    _ => remove(id),
                }
            >
                <Show
                    when=move || ringed.get()
                    fallback=move || view! { <Icon name=icon size=IconSize::Lg /> }
                >
                    <ProgressRing share=share paused=Signal::derive(move || kind.get() == "paused") />
                </Show>
            </button>
            <Show when=more>
                <ActionMenu
                    label="Ещё"
                    items=Signal::derive(|| vec![MenuItem::new("remove", "Убрать")])
                    on_pick=Callback::new(move |picked: String| {
                        if picked == "remove" {
                            remove(id);
                        }
                    })
                    anchor=format!("download-{id}")
                    class="btn btn--ghost downloads-row-action"
                />
            </Show>
            <span class="downloads-row-bar downloads-episode-bar" aria-hidden="true">
                <span
                    class="bar-fill"
                    style=move || format!("width: {:.0}%", share.get())
                ></span>
            </span>
        </li>
    }
}

/// Длина окружности кольца (r = 10).
const RING: f64 = 62.83;

/// Кольцо с долей загрузки и знаком действия внутри: пауза у идущей,
/// «продолжить» у остановленной. Геометрия — из макета (`v11.js`, `ring`).
#[component]
fn ProgressRing(
    /// Доля в процентах, 0–100.
    #[prop(into)]
    share: Signal<f64>,
    #[prop(into)] paused: Signal<bool>,
) -> impl IntoView {
    view! {
        <svg class="downloads-ring" width="24" height="24" viewBox="0 0 24 24" aria-hidden="true">
            <circle class="downloads-ring-track" cx="12" cy="12" r="10" fill="none" stroke-width="2.5" />
            <circle
                class="downloads-ring-fill"
                cx="12"
                cy="12"
                r="10"
                fill="none"
                stroke="currentColor"
                stroke-width="2.5"
                stroke-linecap="round"
                stroke-dasharray=move || format!("{:.1} {RING}", share.get().clamp(0.0, 100.0) * RING / 100.0)
                transform="rotate(-90 12 12)"
            />
            <Show
                when=move || paused.get()
                fallback=|| view! {
                    <rect x="9" y="8.5" width="2.2" height="7" rx="0.6" fill="currentColor" />
                    <rect x="12.8" y="8.5" width="2.2" height="7" rx="0.6" fill="currentColor" />
                }
            >
                <path d="M10 8.2v7.6l6-3.8z" fill="currentColor" />
            </Show>
        </svg>
    }
}

/// Серия в группе «Скачано»: вся строка — «смотреть», рядом удаление.
fn library_row(
    item: Downloaded,
    confirm_delete: RwSignal<Option<String>>,
    play: impl Fn(LocalEpisode) + Copy + Send + Sync + 'static,
    delete: impl Fn(String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let path = item.path.clone();
    let asking = path.clone();
    // «07 серия» из имени файла — тем же видом, что у скачанного
    // приложением: «7 серия».
    let title = match episode_number(&item) {
        i32::MAX => item.name.clone(),
        number => format!("{number} серия"),
    };
    let size = format_bytes(item.bytes as f64);
    let episode = item.episode.clone();
    view! {
        <li class="downloads-row downloads-episode">
            {match episode {
                Some(episode) => view! {
                    <button
                        class="downloads-episode-play"
                        type="button"
                        data-downloads-play=""
                        on:click=move |_| play(episode.clone())
                    >
                        <Icon name="play" filled=true size=IconSize::Lg />
                        <span class="downloads-row-title">{title.clone()}</span>
                        <span class="downloads-row-note">{size.clone()}</span>
                    </button>
                }.into_any(),
                // Файл подложен вручную: что это за серия, неизвестно, и
                // включить её плееру нечем — только показать и удалить.
                None => view! {
                    <span class="downloads-episode-play" title="Файл добавлен не приложением — включить его нельзя">
                        <Icon name="film-strip" size=IconSize::Lg />
                        <span class="downloads-row-title">{title.clone()}</span>
                        <span class="downloads-row-note">{size.clone()}</span>
                    </span>
                }.into_any(),
            }}
            <button
                class="btn btn--ghost downloads-row-action"
                type="button"
                aria-label="Удалить с диска"
                title="Удалить с диска"
                on:click=move |_| confirm_delete.set(Some(path.clone()))
            >
                <Icon name="trash" size=IconSize::Lg />
            </button>
            <Show when=move || confirm_delete.get().as_deref() == Some(asking.as_str())>
                <DeleteConfirm
                    path=item.path.clone()
                    on_delete=Callback::new(move |path: String| delete(path))
                    on_cancel=Callback::new(move |()| confirm_delete.set(None))
                />
            </Show>
        </li>
    }
}

/// Подтверждение удаления файла на месте — как у комментария: вернуть файл
/// нельзя, и отмена тостом была бы ложью.
#[component]
fn DeleteConfirm(
    path: String,
    on_delete: Callback<String>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    view! {
        <span class="comment-confirm" role="alertdialog" aria-label="Удалить файл?">
            <span>"Удалить файл с диска?"</span>
            <button class="btn btn--danger" type="button" on:click=move |_| on_delete.run(path.clone())>
                "Удалить"
            </button>
            <button class="btn btn--ghost" type="button" on:click=move |_| on_cancel.run(())>
                "Отмена"
            </button>
        </span>
    }
}

/// Фраза состояния строки очереди на телефоне: «Загружается · 2,1 МБ/с ·
/// осталось 3 мин», «В очереди», «Ошибка: …» — из тех же частей, что
/// столбцы таблицы.
fn queue_note(entry: &DownloadEntry, speed: f64) -> String {
    if status_kind(entry) == "paused" {
        // Доля — то, ради чего паузу снимут: «На паузе · 37 %».
        return format!(
            "{} · {:.0}\u{a0}%",
            status_text(entry),
            progress(entry) * 100.0
        );
    }
    if status_kind(entry) != "running" {
        return status_text(entry);
    }
    let mut parts = vec![status_text(entry)];
    if speed > 0.0 {
        parts.push(format_speed(speed));
    }
    let left = remaining(entry, speed);
    if left != "—" {
        parts.push(format!("осталось {left}"));
    }
    parts.join(" · ")
}

fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

fn progress(entry: &DownloadEntry) -> f64 {
    if entry.segments_total == 0 {
        return 0.0;
    }
    (entry.segments_done as f64 / entry.segments_total as f64).clamp(0.0, 1.0)
}

/// Состояние строкой. `status` приезжает либо строкой, либо объектом с
/// причиной отказа — разбирает это мост, здесь только показ.
fn status_text(entry: &DownloadEntry) -> String {
    match status_kind(entry) {
        "queued" => "В очереди".into(),
        "running" => "Загружается".into(),
        "paused" => "На паузе".into(),
        "done" => "Готово".into(),
        _ => entry
            .error()
            .map(|reason| format!("Ошибка: {}", short_reason(&reason)))
            .unwrap_or_else(|| "Ошибка".into()),
    }
}

/// Причина отказа в одну короткую фразу для ячейки таблицы.
///
/// Ядро отдаёт текст ошибки целиком — с путём к файлу и кодом ОС на 130
/// знаков; в ячейке с `nowrap` он расталкивал таблицу до 1459 px и ронял
/// всю страницу в горизонтальную прокрутку. Полный текст остаётся в
/// подсказке ячейки, здесь — суть.
fn short_reason(reason: &str) -> String {
    let lower = reason.to_lowercase();
    if lower.contains("no such file") || lower.contains("не удалось открыть") {
        return "файл не найден".into();
    }
    if lower.contains("permission") {
        return "нет доступа к папке".into();
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return "сеть не ответила".into();
    }
    if lower.contains("connection") || lower.contains("dns") {
        return "нет соединения".into();
    }
    // Неизвестное — до первого двоеточия или 60 знаков, чтобы не расталкивать ряд.
    let head = reason.split(':').next().unwrap_or(reason).trim();
    let mut cut: String = head.chars().take(60).collect();
    if cut.chars().count() < head.chars().count() {
        cut.push('…');
    }
    cut
}

fn status_kind(entry: &DownloadEntry) -> &'static str {
    match entry.status() {
        "queued" => "queued",
        "running" => "running",
        "paused" => "paused",
        "done" => "done",
        _ => "failed",
    }
}

/// Сколько осталось. Считаем по сегментам, а не по байтам: общий размер
/// заранее неизвестен, а число сегментов известно.
fn remaining(entry: &DownloadEntry, speed: f64) -> String {
    if speed <= 0.0 || entry.segments_total == 0 || entry.segments_done == 0 {
        return "—".into();
    }
    let done = progress(entry);
    if done <= 0.0 {
        return "—".into();
    }
    let total_bytes = entry.bytes as f64 / done;
    let left = (total_bytes - entry.bytes as f64).max(0.0);
    let seconds = left / speed;
    if seconds < 60.0 {
        format!("{seconds:.0} с")
    } else {
        format!("{:.0} мин", seconds / 60.0)
    }
}

fn format_speed(speed: f64) -> String {
    if speed <= 0.0 {
        return "—".into();
    }
    format!("{}/с", format_bytes(speed))
}

pub(crate) fn format_bytes(bytes: f64) -> String {
    const UNITS: [&str; 4] = ["Б", "КБ", "МБ", "ГБ"];
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    // Десятичная запятая: подпись русская («2,1 МБ/с», «4,1 ГБ»).
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

// ── шапка «Загрузок»: чистые правила (V11, № 7) ──────────────────────────

/// Сколько записей очереди в каком состоянии.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    running: usize,
    queued: usize,
    paused: usize,
    failed: usize,
}

impl Counts {
    fn of(entries: &[DownloadEntry]) -> Self {
        let mut counts = Self::default();
        for entry in entries {
            match status_kind(entry) {
                "running" => counts.running += 1,
                "queued" => counts.queued += 1,
                "paused" => counts.paused += 1,
                "failed" => counts.failed += 1,
                _ => {}
            }
        }
        counts
    }
}

/// Первая строка шапки — что происходит: «Загружается 1, в очереди 1 ·
/// ≈ 3 мин», а когда всё остановлено — «На паузе 2 серии». `None` — очереди
/// нет, и строки нет.
fn activity_line(counts: &Counts, eta: Option<String>) -> Option<String> {
    if counts.running + counts.queued == 0 {
        return (counts.paused > 0).then(|| {
            format!(
                "На паузе {} {}",
                counts.paused,
                plural(counts.paused as i64, "серия", "серии", "серий")
            )
        });
    }
    let mut parts = Vec::new();
    if counts.running > 0 {
        parts.push(format!("загружается {}", counts.running));
    }
    if counts.queued > 0 {
        parts.push(format!("в очереди {}", counts.queued));
    }
    if counts.paused > 0 {
        parts.push(format!("на паузе {}", counts.paused));
    }
    let mut line = capitalize(&parts.join(", "));
    if let Some(eta) = eta {
        line.push_str(" · ");
        line.push_str(&eta);
    }
    Some(line)
}

/// Хвост первой строки про сбои — «не скачалось 2»; рисуется цветом ошибки.
fn failed_line(counts: &Counts) -> Option<String> {
    (counts.failed > 0).then(|| format!("не скачалось {}", counts.failed))
}

/// Вторая, тихая строка — что на устройстве: «14 серий · 4,1 ГБ · свободно
/// 8,4 ГБ». Когда места мало, «свободно» из неё уходит в свою строку
/// ([`low_line`]). Пустая строка — сказать нечего.
fn totals_line(count: usize, bytes: u64, free: Option<u64>, low: bool) -> String {
    let mut parts = Vec::new();
    if count > 0 {
        parts.push(format!(
            "{count} {} · {}",
            plural(count as i64, "серия", "серии", "серий"),
            size_text(bytes)
        ));
    }
    if let Some(free) = free.filter(|_| !low) {
        parts.push(format!("свободно {}", size_text(free)));
    }
    capitalize(&parts.join(" · "))
}

/// Строка «мало места»: «Свободно 0,6 ГБ — очереди нужно ещё ≈ 1,2 ГБ».
fn low_line(free: u64, missing: u64) -> String {
    format!(
        "Свободно {} — очереди нужно ещё ≈ {}",
        size_text(free),
        size_text(missing)
    )
}

/// Сколько осталось всей очереди: «≈ 3 мин». Скорости нет или качать
/// нечего — оценки нет.
fn eta_text(bytes_left: u64, speed: f64) -> Option<String> {
    if bytes_left == 0 || !speed.is_finite() || speed <= 0.0 {
        return None;
    }
    let seconds = bytes_left as f64 / speed;
    if seconds < 60.0 {
        return Some("меньше минуты".into());
    }
    let minutes = (seconds / 60.0).round() as u64;
    if minutes < 90 {
        return Some(format!("≈ {minutes} мин"));
    }
    let (hours, rest) = (minutes / 60, minutes % 60);
    Some(if rest == 0 {
        format!("≈ {hours} ч")
    } else {
        format!("≈ {hours} ч {rest} мин")
    })
}

/// Размер для шапки и диалога: от половины гигабайта — гигабайтами с одним
/// знаком после запятой («4,1 ГБ», «0,6 ГБ»), меньше — целыми мегабайтами.
fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GB / 2.0 {
        format!("{:.1} ГБ", bytes / GB).replace('.', ",")
    } else if bytes >= MB {
        format!("{:.0} МБ", bytes / MB)
    } else if bytes >= KB {
        format!("{:.0} КБ", bytes / KB)
    } else {
        format!("{bytes:.0} Б")
    }
}

// ── диалог «Скачать серии» (V11, № 6) ────────────────────────────────────

/// Что страница релиза просит скачать: озвучка и её серии.
#[derive(Clone, Debug, PartialEq)]
pub struct BulkAsk {
    pub release_id: i64,
    pub source_id: i64,
    pub voiceover_id: i64,
    /// Название релиза — по нему ядро называет каталог.
    pub title: String,
    /// Строка под заголовком: «Ледяная стена 2 · AniLiberty, Kodik».
    pub subtitle: String,
    pub voiceover: Option<String>,
    /// Имя источника — ядру, чтобы различить каталоги двух источников
    /// одной озвучки.
    pub source: Option<String>,
    /// Серии со ссылкой: номер и адрес плеера.
    pub episodes: Vec<(i32, String)>,
    /// Номера досмотренных серий — для выбора «Непросмотренные».
    pub watched: Vec<i32>,
    /// Длительность серии в минутах из описания релиза, если есть.
    pub minutes: Option<u32>,
}

thread_local! {
    /// Качество, выбранное для релиза в прошлый раз, — до перезапуска.
    static CHOSEN: std::cell::RefCell<HashMap<i64, u32>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Вторая половина диалога: качества и размеры приходят из сети.
#[derive(Clone, Debug, PartialEq)]
enum Sizes {
    /// Источник ещё не ответил — на месте чипов и числа стоят заготовки.
    Waiting,
    Ready(DownloadSizes),
    /// Источник не ответил: качаем по настройке плеера, без оценки.
    Unknown,
}

/// Подпись главной кнопки: «Скачать 8 серий».
fn download_label(count: usize) -> String {
    format!(
        "Скачать {count} {}",
        plural(count as i64, "серию", "серии", "серий")
    )
}

/// Пояснение под чипами качества. Когда выбор упёрся в потолок источника —
/// говорим об этом прямо; иначе — правило «ближайшее ниже».
fn quality_note(preferred: u32, best: u32, chosen: u32) -> String {
    if chosen == best && preferred > best {
        format!("В настройках плеера выбрано {preferred}p — у этого источника лучшее {best}p.")
    } else {
        format!("Если у какой-то серии нет {chosen}p, возьмём ближайшее ниже.")
    }
}

/// Оценка и «поместится ли» для выбора диалога.
fn scope_size(option: &SizeOption, all: bool) -> (u64, bool) {
    if all {
        (option.all_bytes, option.all_fits)
    } else {
        (option.unwatched_bytes, option.unwatched_fits)
    }
}

/// Лучшее качество ниже выбранного, в котором загрузка поместится, —
/// подсказка рядом с «не хватит места». Поместится ли, решило ядро.
fn fitting_below(options: &[SizeOption], chosen: u32, all: bool) -> Option<&SizeOption> {
    options
        .iter()
        .filter(|option| option.quality < chosen && scope_size(option, all).1)
        .max_by_key(|option| option.quality)
}

/// Диалог «Скачать серии»: что скачать («Непросмотренные / Все»), в каком
/// качестве, сколько это займёт и хватит ли места. На телефоне — шторка
/// снизу, от 720 — диалог по центру; разметка одна, разница в каскаде, а
/// верхний слой, ловушку фокуса и Escape даёт `<dialog>`, как у шторки
/// действий и подтверждений.
///
/// Открывается, когда в `ask` кладут запрос. Номера серий, размеры и
/// «поместится ли» считает ядро: первым вызовом — сразу (что уже скачано),
/// вторым — из сети (качества источника); пока второго нет, на месте чипов
/// качества и числа стоят заготовки того же размера.
#[component]
pub fn DownloadDialog(ask: RwSignal<Option<BulkAsk>>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let nav = expect_context::<Nav>();
    let node = NodeRef::<leptos::html::Dialog>::new();

    let plan = RwSignal::new(None::<DownloadPlan>);
    let sizes = RwSignal::new(Sizes::Waiting);
    // Выбор: все серии или только непросмотренные, и качество.
    let all = RwSignal::new(false);
    let quality = RwSignal::new(None::<u32>);
    let sending = RwSignal::new(false);
    // Номер открытия: ответ на прежний запрос новому диалогу не нужен.
    let tickets = StoredValue::new(0u32);

    Effect::new(move |_| {
        let Some(request) = ask.get() else {
            if let Some(element) = node.get_untracked()
                && element.open()
            {
                element.close();
            }
            return;
        };
        plan.set(None);
        sizes.set(Sizes::Waiting);
        all.set(false);
        quality.set(None);
        sending.set(false);
        tickets.update_value(|ticket| *ticket += 1);
        let ticket = tickets.get_value();
        if let Some(element) = node.get_untracked()
            && !element.open()
        {
            let _ = element.show_modal();
        }
        leptos::task::spawn_local(async move {
            // После `await` — только `try_*`: релиз под диалогом могли
            // закрыть вместе с его сигналами (CLAUDE.md).
            let fresh = move || tickets.try_get_value() == Some(ticket);
            let episodes: Vec<PlanEpisode> = request
                .episodes
                .iter()
                .map(|(position, url)| PlanEpisode {
                    position: *position,
                    embed_url: url.clone(),
                })
                .collect();
            let found = match bridge::download_plan(
                request.release_id,
                request.source_id,
                &episodes,
                &request.watched,
            )
            .await
            {
                Ok(found) => found,
                Err(error) => {
                    if fresh() {
                        toasts.failure("Серии не посчитались", &error);
                        let _ = ask.try_set(None);
                    }
                    return;
                }
            };
            if !fresh() {
                return;
            }
            // Смотреть нечего, а скачать есть что — сразу «Все».
            let _ = all.try_set(found.unwatched.is_empty());
            let sample = found.all.first().and_then(|first| {
                request
                    .episodes
                    .iter()
                    .find(|(position, _)| position == first)
                    .map(|(_, url)| url.clone())
            });
            let (unwatched, total) = (found.unwatched.len(), found.all.len());
            let _ = plan.try_set(Some(found));
            let Some(sample) = sample else {
                let _ = sizes.try_set(Sizes::Unknown);
                return;
            };
            let answer = bridge::download_sizes(
                request.release_id,
                &sample,
                unwatched,
                total,
                request.minutes,
            )
            .await;
            if !fresh() {
                return;
            }
            match answer {
                Ok(found) if !found.options.is_empty() => {
                    // Прошлый выбор для этого релиза — если источник его
                    // ещё предлагает; иначе — что посоветовало ядро.
                    let remembered = CHOSEN
                        .with(|chosen| chosen.borrow().get(&request.release_id).copied())
                        .filter(|quality| found.options.iter().any(|o| o.quality == *quality));
                    let _ = quality.try_set(Some(remembered.unwrap_or(found.default_quality)));
                    let _ = sizes.try_set(Sizes::Ready(found));
                }
                Ok(_) => {
                    let _ = sizes.try_set(Sizes::Unknown);
                }
                Err(error) => {
                    bridge::log(
                        "warn",
                        &format!("качества для загрузки не узнали: {}", error.message),
                    );
                    let _ = sizes.try_set(Sizes::Unknown);
                }
            }
        });
    });

    // Закрытие сходится в событии `close` платформы: Escape, «назад»,
    // клик мимо и наши кнопки.
    let dismiss = move || match node.get_untracked() {
        Some(element) if element.open() => element.close(),
        _ => ask.set(None),
    };

    let count = Memo::new(move |_| {
        plan.with(|plan| {
            plan.as_ref().map_or(0, |plan| {
                if all.get() {
                    plan.all.len()
                } else {
                    plan.unwatched.len()
                }
            })
        })
    });
    // Качать нечего: всё уже скачано или стоит в очереди.
    let nothing =
        Memo::new(move |_| plan.with(|plan| plan.as_ref().is_some_and(|p| p.all.is_empty())));
    let option = Memo::new(move |_| {
        let chosen = quality.get()?;
        sizes.with(|sizes| match sizes {
            Sizes::Ready(found) => found.options.iter().find(|o| o.quality == chosen).cloned(),
            _ => None,
        })
    });
    // Оценка выбранного и поместится ли она.
    let estimate = Memo::new(move |_| option.get().map(|option| scope_size(&option, all.get())));
    let short = Memo::new(move |_| estimate.get().is_some_and(|(_, fits)| !fits));
    let tip = Memo::new(move |_| {
        if !short.get() {
            return None;
        }
        let chosen = quality.get()?;
        sizes.with(|sizes| match sizes {
            Sizes::Ready(found) => fitting_below(&found.options, chosen, all.get())
                .map(|option| (option.quality, scope_size(option, all.get()).0)),
            _ => None,
        })
    });
    let free = Memo::new(move |_| {
        sizes
            .with(|sizes| match sizes {
                Sizes::Ready(found) => found.free_bytes,
                _ => None,
            })
            .or_else(|| plan.with(|plan| plan.as_ref().and_then(|plan| plan.free_bytes)))
    });
    let can = Memo::new(move |_| {
        !sending.get()
            && count.get() > 0
            && sizes.with(|sizes| match sizes {
                Sizes::Waiting => false,
                Sizes::Ready(_) => !short.get(),
                Sizes::Unknown => true,
            })
    });
    let note = Memo::new(move |_| {
        sizes.with(|sizes| match sizes {
            Sizes::Waiting => "Узнаём у источника, какие качества есть…".to_string(),
            Sizes::Ready(found) => {
                let best = found.options.first().map_or(0, |option| option.quality);
                quality_note(
                    found.preferred_quality,
                    best,
                    quality.get().unwrap_or(found.default_quality),
                )
            }
            Sizes::Unknown => {
                let preferred =
                    plan.with(|plan| plan.as_ref().map_or(0, |plan| plan.preferred_quality));
                format!(
                    "Источник не ответил — скачаем в качестве из настроек плеера ({preferred}p)."
                )
            }
        })
    });

    let submit = move || {
        let (Some(request), Some(found)) = (ask.get_untracked(), plan.get_untracked()) else {
            return;
        };
        if !can.get_untracked() {
            return;
        }
        let positions = if all.get_untracked() {
            found.all
        } else {
            found.unwatched
        };
        let episodes: Vec<PlanEpisode> = request
            .episodes
            .iter()
            .filter(|(position, _)| positions.contains(position))
            .map(|(position, url)| PlanEpisode {
                position: *position,
                embed_url: url.clone(),
            })
            .collect();
        // Качество выбирали — запоминаем для релиза и передаём ядру; не
        // узнали — ядро возьмёт настройку плеера.
        let picked = match sizes.get_untracked() {
            Sizes::Ready(_) => quality.get_untracked(),
            _ => None,
        };
        if let Some(picked) = picked {
            CHOSEN.with(|chosen| {
                chosen.borrow_mut().insert(request.release_id, picked);
            });
        }
        sending.set(true);
        leptos::task::spawn_local(async move {
            match bridge::enqueue_downloads(
                request.release_id,
                request.voiceover_id,
                request.source_id,
                request.title,
                request.voiceover,
                request.source,
                picked,
                episodes,
            )
            .await
            {
                Ok(added) => {
                    toasts.show(
                        format!(
                            "{added} {} в очереди загрузок",
                            plural(added as i64, "серия", "серии", "серий")
                        ),
                        None,
                    );
                    let _ = ask.try_set(None);
                }
                Err(error) => {
                    toasts.failure("Серии не встали в очередь", &error);
                    let _ = sending.try_set(false);
                }
            }
        });
    };

    // Чип выбора серий: «Непросмотренные · 8», «Все · 10».
    let scope_chip = move |want_all: bool, name: &'static str| {
        let amount = move || {
            plan.with(|plan| {
                plan.as_ref().map_or(0, |plan| {
                    if want_all {
                        plan.all.len()
                    } else {
                        plan.unwatched.len()
                    }
                })
            })
        };
        let on = move || all.get() == want_all;
        view! {
            <button
                class="chip chip--button filter-chip"
                class:chip--selected=on
                type="button"
                data-download-scope=if want_all { "all" } else { "unwatched" }
                aria-pressed=move || on().to_string()
                disabled=move || amount() == 0
                on:click=move |_| all.set(want_all)
            >
                <Show when=on>
                    <Icon name="check" size=IconSize::Md />
                </Show>
                {move || format!("{name} · {}", amount())}
            </button>
        }
    };

    view! {
        <dialog
            class="dialog download-dialog"
            data-sheet="download"
            aria-label="Скачать серии"
            node_ref=node
            on:close=move |_| ask.set(None)
            // Escape закрывает и без нас, но только по настоящему нажатию:
            // самопроверка шлёт событие программно (как у шторки действий).
            on:keydown=move |event: web_sys::KeyboardEvent| {
                if event.key() == "Escape" {
                    dismiss();
                }
            }
            // Клик мимо: цель на подложке — сам `<dialog>`.
            on:click=move |event: web_sys::MouseEvent| {
                let outside = node
                    .get_untracked()
                    .zip(event.target())
                    .is_some_and(|(element, target)| {
                        let element: &web_sys::EventTarget = element.as_ref();
                        *element == target
                    });
                if outside {
                    dismiss();
                }
            }
        >
            // Своя обёртка: без неё клик по полю диалога читался бы как
            // клик мимо.
            <div class="download-dialog-body">
                <span class="download-dialog-grip" aria-hidden="true"></span>
                <h2 class="download-dialog-title">"Скачать серии"</h2>
                <p class="download-dialog-sub">
                    {move || ask.with(|ask| ask.as_ref().map(|ask| ask.subtitle.clone()))}
                </p>
                <Show
                    when=move || !nothing.get()
                    fallback=move || view! {
                        <div class="download-dialog-estimate download-dialog-arrive" data-state="done">
                            <Icon name="check" size=IconSize::Lg />
                            <span class="download-dialog-estimate-text">
                                <span class="download-dialog-size">"Все серии уже скачаны или стоят в очереди"</span>
                                <span class="download-dialog-free">
                                    {move || plan.with(|plan| {
                                        plan.as_ref().map(|plan| format!("{} из {}", plan.present, plan.total))
                                    })}
                                </span>
                            </span>
                        </div>
                        <div class="download-dialog-actions">
                            <button class="btn btn--ghost btn--text download-dialog-cancel" type="button" on:click=move |_| dismiss()>
                                "Закрыть"
                            </button>
                            <button
                                class="btn btn--secondary download-dialog-go"
                                type="button"
                                on:click=move |_| {
                                    // Сначала закрыть, потом уходить: экран под
                                    // диалогом станет скрытым.
                                    dismiss();
                                    nav.select(Tab::Downloads);
                                }
                            >
                                "Открыть загрузки"
                            </button>
                        </div>
                    }
                >
                    <h3 class="download-dialog-label">"Серии"</h3>
                    <div class="download-dialog-chips" role="group" aria-label="Серии">
                        <Show
                            when=move || plan.with(|plan| plan.is_some())
                            fallback=|| view! {
                                <span class="skeleton skeleton-chip download-dialog-wait" style="width: 172px"></span>
                                <span class="skeleton skeleton-chip download-dialog-wait" style="width: 84px"></span>
                            }
                        >
                            {scope_chip(false, "Непросмотренные")}
                            {scope_chip(true, "Все")}
                        </Show>
                    </div>
                    <h3 class="download-dialog-label">"Качество"</h3>
                    <div class="download-dialog-chips" role="group" aria-label="Качество" data-download-qualities=move || {
                        sizes.with(|sizes| match sizes {
                            Sizes::Waiting => "waiting",
                            Sizes::Ready(_) => "ready",
                            Sizes::Unknown => "unknown",
                        })
                    }>
                        {move || match sizes.get() {
                            // Заготовки размером с чип «720p»: строка не
                            // меняет высоту, когда источник ответит.
                            Sizes::Waiting => view! {
                                <span class="skeleton skeleton-chip download-dialog-wait" style="width: 64px"></span>
                                <span class="skeleton skeleton-chip download-dialog-wait" style="width: 64px"></span>
                                <span class="skeleton skeleton-chip download-dialog-wait" style="width: 64px"></span>
                            }.into_any(),
                            Sizes::Ready(found) => found
                                .options
                                .into_iter()
                                .map(|option| {
                                    let value = option.quality;
                                    let on = move || quality.get() == Some(value);
                                    view! {
                                        <button
                                            class="chip chip--button filter-chip download-dialog-arrive"
                                            class:chip--selected=on
                                            type="button"
                                            data-download-quality=value
                                            aria-pressed=move || on().to_string()
                                            on:click=move |_| quality.set(Some(value))
                                        >
                                            <Show when=on>
                                                <Icon name="check" size=IconSize::Md />
                                            </Show>
                                            {format!("{value}p")}
                                        </button>
                                    }
                                })
                                .collect_view()
                                .into_any(),
                            Sizes::Unknown => view! {
                                <span class="chip chip--selected download-dialog-arrive">"Как в плеере"</span>
                            }.into_any(),
                        }}
                    </div>
                    <p class="download-dialog-note">{move || note.get()}</p>
                    <div
                        class="download-dialog-estimate"
                        data-state=move || if short.get() { "short" } else { "fine" }
                        aria-live="polite"
                    >
                        <Icon
                            name=Signal::derive(move || {
                                if short.get() { "warning" } else { "download-simple" }.to_string()
                            })
                            size=IconSize::Lg
                        />
                        <span class="download-dialog-estimate-text">
                            // Число проявляется на месте заготовки и при
                            // каждом пересчёте: узел новый — анимация та же.
                            {move || {
                                let waiting = sizes.with(|sizes| *sizes == Sizes::Waiting)
                                    || plan.with(|plan| plan.is_none());
                                if waiting {
                                    return view! {
                                        <span class="download-dialog-size" aria-label="Считаем размер">
                                            <span class="skeleton download-dialog-size-wait"></span>
                                        </span>
                                    }.into_any();
                                }
                                let text = match estimate.get() {
                                    Some((bytes, _)) => format!("≈ {}", size_text(bytes)),
                                    None => "Размер неизвестен".to_string(),
                                };
                                view! {
                                    <span class="download-dialog-size download-dialog-arrive" data-download-size="">{text}</span>
                                }.into_any()
                            }}
                            <span class="download-dialog-free">
                                {move || match (free.get(), short.get()) {
                                    (Some(free), true) => format!("не хватит места: свободно {}", size_text(free)),
                                    (Some(free), false) => format!("свободно {}", size_text(free)),
                                    (None, _) => "свободное место не определилось".to_string(),
                                }}
                            </span>
                        </span>
                        // Подсказка: качество, в котором загрузка поместится.
                        {move || tip.get().map(|(value, bytes)| view! {
                            <button
                                class="chip chip--button download-dialog-tip download-dialog-arrive"
                                type="button"
                                on:click=move |_| quality.set(Some(value))
                            >
                                {format!("В {value}p — ≈ {}", size_text(bytes))}
                            </button>
                        })}
                    </div>
                    <div class="download-dialog-actions">
                        <button class="btn btn--ghost btn--text download-dialog-cancel" type="button" on:click=move |_| dismiss()>
                            "Отмена"
                        </button>
                        <button
                            class="btn btn--primary download-dialog-go"
                            type="button"
                            data-download-go=""
                            disabled=move || !can.get()
                            on:click=move |_| submit()
                        >
                            {move || download_label(count.get())}
                        </button>
                    </div>
                </Show>
            </div>
        </dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * MB;

    #[test]
    fn release_title_drops_episode_tail() {
        assert_eq!(release_title("Герой-мерзавец — 3 серия"), "Герой-мерзавец");
        assert_eq!(release_title("Герой-мерзавец"), "Герой-мерзавец");
        assert_eq!(release_title("Мир — это мы"), "Мир — это мы");
        assert_eq!(
            release_title("Тайтл — вторая серия"),
            "Тайтл — вторая серия"
        );
    }

    fn counts(running: usize, queued: usize, paused: usize, failed: usize) -> Counts {
        Counts {
            running,
            queued,
            paused,
            failed,
        }
    }

    #[test]
    fn activity_line_speaks_only_when_there_is_a_queue() {
        assert_eq!(activity_line(&counts(0, 0, 0, 0), None), None);
        // Одни сбои — это не очередь: о них говорит хвост.
        assert_eq!(activity_line(&counts(0, 0, 0, 3), None), None);
        assert_eq!(
            activity_line(&counts(1, 1, 0, 0), Some("≈ 3 мин".into())).as_deref(),
            Some("Загружается 1, в очереди 1 · ≈ 3 мин")
        );
        assert_eq!(
            activity_line(&counts(1, 0, 0, 0), None).as_deref(),
            Some("Загружается 1")
        );
        assert_eq!(
            activity_line(&counts(0, 2, 0, 0), None).as_deref(),
            Some("В очереди 2")
        );
        assert_eq!(
            activity_line(&counts(1, 0, 2, 0), None).as_deref(),
            Some("Загружается 1, на паузе 2")
        );
    }

    #[test]
    fn paused_queue_is_named_with_the_right_word_form() {
        let line = |paused| activity_line(&counts(0, 0, paused, 0), Some("≈ 3 мин".into()));
        assert_eq!(line(1).as_deref(), Some("На паузе 1 серия"));
        assert_eq!(line(2).as_deref(), Some("На паузе 2 серии"));
        assert_eq!(line(5).as_deref(), Some("На паузе 5 серий"));
        assert_eq!(line(21).as_deref(), Some("На паузе 21 серия"));
    }

    #[test]
    fn failures_are_a_separate_tail() {
        assert_eq!(failed_line(&counts(1, 0, 0, 0)), None);
        assert_eq!(
            failed_line(&counts(1, 0, 0, 2)).as_deref(),
            Some("не скачалось 2")
        );
    }

    #[test]
    fn totals_line_is_quiet_and_complete() {
        assert_eq!(
            totals_line(14, 4_402_341_478, Some(9_019_431_321), false),
            "14 серий · 4,1 ГБ · свободно 8,4 ГБ"
        );
        assert_eq!(totals_line(1, 300 * MB, None, false), "1 серия · 300 МБ");
        // Мало места: «свободно» уходит в свою строку.
        assert_eq!(
            totals_line(14, 4_402_341_478, Some(GB / 2), true),
            "14 серий · 4,1 ГБ"
        );
        // Ничего не скачано — остаётся только место, с заглавной.
        assert_eq!(totals_line(0, 0, Some(2 * GB), false), "Свободно 2,0 ГБ");
        assert_eq!(totals_line(0, 0, None, false), "");
    }

    #[test]
    fn low_space_line_names_free_and_missing() {
        assert_eq!(
            low_line(644_245_094, 1_288_490_189),
            "Свободно 0,6 ГБ — очереди нужно ещё ≈ 1,2 ГБ"
        );
    }

    #[test]
    fn sizes_use_a_comma_and_sensible_units() {
        assert_eq!(size_text(0), "0 Б");
        assert_eq!(size_text(900), "900 Б");
        assert_eq!(size_text(300 * 1024), "300 КБ");
        assert_eq!(size_text(137 * MB), "137 МБ");
        assert_eq!(size_text(GB / 2), "0,5 ГБ");
        assert_eq!(size_text(GB), "1,0 ГБ");
        assert_eq!(size_text(23 * GB + GB / 2), "23,5 ГБ");
        // И прежний формат строк серий — тоже с запятой.
        assert_eq!(format_bytes(2.1 * MB as f64), "2,1 МБ");
    }

    #[test]
    fn eta_needs_speed_and_something_to_download() {
        assert_eq!(eta_text(0, 1000.0), None);
        assert_eq!(eta_text(GB, 0.0), None);
        assert_eq!(eta_text(GB, f64::NAN), None);
        assert_eq!(
            eta_text(30 * MB, MB as f64).as_deref(),
            Some("меньше минуты")
        );
        assert_eq!(eta_text(180 * MB, MB as f64).as_deref(), Some("≈ 3 мин"));
        assert_eq!(
            eta_text(89 * 60 * MB, MB as f64).as_deref(),
            Some("≈ 89 мин")
        );
        assert_eq!(eta_text(120 * 60 * MB, MB as f64).as_deref(), Some("≈ 2 ч"));
        assert_eq!(
            eta_text(130 * 60 * MB, MB as f64).as_deref(),
            Some("≈ 2 ч 10 мин")
        );
    }

    #[test]
    fn download_button_counts_episodes() {
        assert_eq!(download_label(1), "Скачать 1 серию");
        assert_eq!(download_label(3), "Скачать 3 серии");
        assert_eq!(download_label(8), "Скачать 8 серий");
        assert_eq!(download_label(220), "Скачать 220 серий");
    }

    #[test]
    fn quality_note_explains_the_ceiling_or_the_fallback() {
        assert_eq!(
            quality_note(1080, 720, 720),
            "В настройках плеера выбрано 1080p — у этого источника лучшее 720p."
        );
        assert_eq!(
            quality_note(1080, 720, 480),
            "Если у какой-то серии нет 480p, возьмём ближайшее ниже."
        );
        // Настройка не выше лучшего — про потолок говорить нечего.
        assert_eq!(
            quality_note(720, 1080, 720),
            "Если у какой-то серии нет 720p, возьмём ближайшее ниже."
        );
    }

    fn option(quality: u32, unwatched_fits: bool, all_fits: bool) -> SizeOption {
        SizeOption {
            quality,
            unwatched_bytes: u64::from(quality) * 8,
            unwatched_fits,
            all_bytes: u64::from(quality) * 10,
            all_fits,
        }
    }

    #[test]
    fn hint_offers_the_best_lower_quality_that_fits() {
        let options = [
            option(1080, false, false),
            option(720, true, false),
            option(480, true, true),
            option(360, true, true),
        ];
        // «Все» в 1080p не лезет: 720p тоже, а 480p — да.
        assert_eq!(
            fitting_below(&options, 1080, true).map(|o| o.quality),
            Some(480)
        );
        // «Непросмотренные» помещаются уже в 720p.
        assert_eq!(
            fitting_below(&options, 1080, false).map(|o| o.quality),
            Some(720)
        );
        // Ниже самого низкого предлагать нечего.
        assert_eq!(fitting_below(&options, 360, true), None);
        assert_eq!(scope_size(&options[1], true), (7200, false));
        assert_eq!(scope_size(&options[1], false), (5760, true));
    }

    fn queued(id: u64, state: &str) -> DownloadEntry {
        DownloadEntry::sample(id, state, 37, 100)
    }

    #[test]
    fn paused_is_its_own_state_not_a_failure() {
        let entries = [
            queued(1, "paused"),
            queued(2, "running"),
            queued(3, "kaput"),
        ];
        assert_eq!(status_kind(&entries[0]), "paused");
        assert_eq!(status_text(&entries[0]), "На паузе");
        assert_eq!(queue_note(&entries[0], 0.0), "На паузе · 37\u{a0}%");
        // Неизвестное состояние по-прежнему читается как сбой.
        assert_eq!(status_kind(&entries[2]), "failed");
        assert_eq!(Counts::of(&entries), counts(1, 0, 1, 1));
        // Строка серии на релизе: идущая важнее остановленной той же серии.
        assert_eq!(
            episode_state(&entries, 7, Some(1), Some(1), 3),
            Some(("running", 37, 2))
        );
        assert_eq!(
            episode_state(&entries[..1], 7, Some(1), Some(1), 3),
            Some(("paused", 37, 1))
        );
    }
}
