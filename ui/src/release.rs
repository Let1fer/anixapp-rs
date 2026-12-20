//! Экран релиза: обложка, показатели, главная кнопка с плитками действий,
//! серии — панелью справа от 1360 и страницей при одной колонке.
//!
//! Шапка рисуется из карточки каталога сразу, до ответа сети: название,
//! постер, год и оценка в ней уже есть. Остальное приезжает одной командой
//! `release_screen` — три последовательных запроса стоили 3.1 с.
//!
//! Состояние главной кнопки считается по данным, а не по флагам запрета:
//! замеры показали, что флаги ничего не ограничивают и зависят от маршрута
//! запроса (`docs/API.md`). Пришли озвучки и серии — показываем, не пришли —
//! объясняем пустоту.

use leptos::prelude::*;

use crate::components::FadeImage;
use crate::components::Rail;
use crate::components::arrive_on_mount;
use wasm_bindgen::JsCast;

use crate::bridge::{self, Episode, EpisodeMark, ProxyBase, Release, ReleaseScreenData};
use crate::components::hero;
use crate::components::{
    Chip, CollapsibleText, ErrorState, LISTS, MenuItem, Micro, SkeletonReleaseBody, Toasts,
    counted, genitive, grouped, plural, short_grade,
};
use crate::icon::{Icon, IconSize};
use crate::nav::{Discussion, Nav};
use crate::player::{EpisodeRef, Player, PlayerHooks};
use crate::release_blocks::{
    CommentsBlock, Recommended, Related, ReleaseCollections, ago, every_weekday, now,
    quality_badge, weekday_name,
};
use crate::screen::is_active;
use crate::shell::{Auth, Mutations};

/// Нулевое значение переключателя списков: релиз не в одном из них.
/// В оригинале это такой же пункт, как остальные пять, а не удаление.
const NOT_WATCHING: (&str, &str) = ("none", "Не смотрю");

/// «Просмотрено» в таблице `LISTS`. Оно длиннее прочих и в легенде идёт
/// отдельной строкой во всю ширину — как в оригинале.
const COMPLETED: usize = 2;

/// Порядок легенды «В списках у людей» — как у полосы и у выбора статуса:
/// две колонки, заполняются построчно (DESIGN.md, «Релиз, телефон»).
const LEGEND: [usize; 5] = [0, 1, COMPLETED, 3, 4];

/// Ниже этого числа голосов оригинал распределение не показывает: на
/// десятке голосов полосы врут больше, чем объясняют.
const FEW_VOTES: i64 = 50;

/// Сколько серий превращают колонку на телефоне в свёрнутую строку со
/// шторкой. Полсотни — там, где список перестаёт помещаться в экран целиком
/// и начинает уводить всё остальное вниз.
const MANY_EPISODES: usize = 50;
/// Сколько строк серий в колонке от 1360, пока не раскрыли весь список (F1).
const COLUMN_ROWS: usize = 12;
/// Сколько из них — до текущей серии: видно и пройденное, и следующее.
const COLUMN_BEFORE: usize = 2;

/// Длительность серии, когда её не сообщили: 24 минуты — обычная серия.
/// Нужна массовой отметке «просмотрено»: «досмотрено» ядро считает от
/// длительности (`Progress::is_finished`), и без неё отметка не встанет.
const DEFAULT_DURATION: f64 = 24.0 * 60.0;

/// Что показывает главная кнопка.
#[derive(Clone, Copy, PartialEq)]
enum Action {
    /// Смотреть или продолжить: серия и чем она для человека является.
    Play {
        position: i32,
        start: Start,
    },
    /// Смотреть нечего, и вот почему.
    Nothing(&'static str),
    Loading,
}

#[component]
pub fn ReleaseScreen(release: Release) -> impl IntoView {
    let proxy = expect_context::<ProxyBase>().0;
    let toasts = expect_context::<Toasts>();
    let mutations = expect_context::<Mutations>();
    let account = expect_context::<crate::shell::Account>();
    let nav = expect_context::<Nav>();
    let id = release.id;
    // Список, в котором лежит релиз. Меняется мгновенно, откатывается по
    // ошибке: отклик обязан быть виден раньше ответа сети.
    let in_list = RwSignal::new(release.profile_list_status.clone());
    // «Избранное» — отдельная сущность API, а не шестой список: у релиза
    // может быть и список, и звезда одновременно. Начальное значение — из
    // карточки, дальше из полного ответа: раньше сигнал заводился нулём и
    // никогда не перечитывался, и у релиза в избранном кнопка предлагала
    // добавить его туда ещё раз.
    let favorite = RwSignal::new(release.is_favorite);
    // Счётчик избранного с панели чипов. Двигается вместе со звездой и так
    // же оптимистично: показать «в избранном» и оставить прежнее число —
    // значит соврать ровно там, где человек смотрит.
    let favorites = RwSignal::new(release.favorites_count);

    let data = RwSignal::new(ReleaseScreenData::default());
    let loading = RwSignal::new(true);
    // «Рейтинг» и «В списках у людей» ждут первого ответа за заготовкой:
    // пустой рейтинг писал «Недостаточно голосов» — пустоту, которой нет.
    // Защёлка, а не условие: перечитанный релиз не должен снимать и заново
    // монтировать блоки с поставленной оценкой.
    let figures_shown = RwSignal::new(false);
    Effect::new(move |_| {
        let waiting = loading.get() && data.with(|data| data.release.is_none());
        if !waiting && !figures_shown.get_untracked() {
            figures_shown.set(true);
        }
    });
    let failure = RwSignal::new(String::new());
    let selected = RwSignal::new(None::<i32>);
    // Серия в плеере. Новый билет перезапускает и ту же серию: второе
    // нажатие на неё — это «начать заново», а не «ничего не произошло».
    let playing = RwSignal::new(None::<EpisodeRef>);

    // Плеер записал прогресс — отметка серии обновляется на всех экранах
    // этого релиза, а не только там, где смотрели. Отметку считает ядро.
    Effect::new(move |_| {
        let Some((release_id, source_id, mark, _)) = mutations.progress.get() else {
            return;
        };
        if release_id != id || data.with_untracked(|loaded| loaded.source_id) != Some(source_id) {
            return;
        }
        data.update(|loaded| {
            match loaded
                .marks
                .iter_mut()
                .find(|known| known.position == mark.position)
            {
                Some(known) => *known = mark,
                None => loaded.marks.push(mark),
            }
        });
    });

    // Показанное название и постер — из карточки каталога, пока не приехал
    // полный ответ. Через `StoredValue`: обработчики внутри `Show` обязаны
    // быть `Fn`, а замыкание, забирающее карточку с собой, — только `FnOnce`.
    let card = StoredValue::new(release);

    // Второй бросок жребия. Идёт запросом, и пока он идёт, кнопка обязана
    // сказать об этом: иначе второе нажатие уходит вторым запросом.
    let rerolling = RwSignal::new(false);
    let reroll = move || {
        if rerolling.get_untracked() {
            return;
        }
        rerolling.set(true);
        leptos::task::spawn_local(async move {
            match bridge::random_release().await {
                // Замена, а не новый экран поверх: «назад» обязано вести
                // в каталог, а не по цепочке бросков. Этот экран при замене
                // уничтожается вместе со своими сигналами — поэтому ниже
                // только `try_set` (CLAUDE.md).
                Ok(Some(release)) => nav.replace_random(release),
                Ok(None) => toasts.show("Случайный релиз не пришёл — нажмите ещё раз", None),
                Err(error) => toasts.failure("Не выпало", &error),
            }
            let _ = rerolling.try_set(false);
        });
    };

    // Последний запрос — для «Повторить»: повторять надо то, что не
    // загрузилось (смену озвучки или источника), а не озвучку по умолчанию.
    let last_request = StoredValue::new((None::<i64>, None::<i64>));
    // Ответы по озвучке и источнику, уже виденные этим экраном. Туда и
    // обратно — без загрузки: прежний ответ встаёт сразу, а свежий
    // приезжает тихо поверх (отметки могли измениться). Раньше каждая
    // смена озвучки грузилась заново, и возврат к только что открытой
    // снова показывал заготовки (телефон, 2026-11-08).
    let seen = StoredValue::new(std::collections::HashMap::<
        (Option<i64>, Option<i64>),
        ReleaseScreenData,
    >::new());
    // Номер поколения запросов: состояние экрана (данные, загрузку,
    // ошибку) трогает только ответ на последний запрос. Раньше опоздавший
    // ответ не писал данные, но снимал `loading` и ставил ошибку поверх
    // более нового запроса: список показывал серии прежней озвучки, а
    // «Релиз не загрузился» висел при загруженных сериях.
    let generation = StoredValue::new(0_u32);
    // Серия, которую надо запустить, когда загрузится озвучка: смена озвучки
    // из плеера и «Продолжить просмотр». Объявлена до `load`: он её снимает,
    // если запрошенная озвучка не загрузилась или выбрали другую.
    // Секунда `None` — продолжить с того места, что знает ядро.
    // Четвёртое — подводить ли плеер в кадр: «Продолжить просмотр»
    // открывает страницу и запускает серию — это запуск со страницы.
    let pending = RwSignal::new(None::<(i64, i32, Option<f64>, bool)>);
    let load = move |voiceover: Option<i64>, source: Option<i64>| {
        // Через `try_*` и здесь: зовут `load` только живые обработчики, но
        // цена осторожности нулевая, а цена ошибки — упавший фронт.
        let _ = last_request.try_set_value((voiceover, source));
        let Some(mine) = generation.try_update_value(|value| {
            *value += 1;
            *value
        }) else {
            return;
        };
        let _ = failure.try_set(String::new());
        // Запросили другую озвучку — отложенный запуск к ней не относится.
        // Иначе он дождался бы своей озвучки когда угодно позже и сам
        // запустил серию, о которой давно не просили.
        if pending
            .try_with_untracked(|wanted| {
                wanted.is_some_and(|(wanted, ..)| Some(wanted) != voiceover)
            })
            .unwrap_or(false)
        {
            let _ = pending.try_set(None);
        }
        let cached = seen
            .try_with_value(|seen| seen.get(&(voiceover, source)).cloned())
            .flatten();
        let quiet = cached.is_some();
        match cached {
            Some(cached) => {
                let _ = data.try_set(cached);
                // Прежний запрос мог ещё идти с заготовками; его ответ
                // теперь устарел и `loading` сам не снимет.
                let _ = loading.try_set(false);
            }
            None => {
                let _ = loading.try_set(true);
            }
        }
        leptos::task::spawn_local(async move {
            // `try_*`, а не `set`: пока шёл запрос, с экрана могли уйти
            // «назад», и тогда сигналы уничтожены вместе с ним.
            let answer = bridge::release_screen(id, voiceover, source).await;
            let current = generation.try_get_value() == Some(mine);
            match answer {
                Ok(loaded) => {
                    if current && let Some(release) = loaded.release.as_ref() {
                        let _ = in_list.try_set(release.profile_list_status.clone());
                        let _ = favorite.try_set(release.is_favorite);
                        let _ = favorites.try_set(release.favorites_count);
                    }
                    let _ = seen.try_update_value(|seen| {
                        seen.insert((voiceover, source), loaded.clone());
                        // Тот же ответ — и под тем, что выбрано на деле:
                        // «озвучка без источника» вернулась с источником.
                        seen.insert((loaded.voiceover_id, loaded.source_id), loaded.clone());
                        seen.insert((loaded.voiceover_id, None), loaded.clone());
                    });
                    // Ответ, опоздавший к выбору, сделанному пока он шёл,
                    // выбор не перебивает — только ложится в память.
                    if current {
                        let _ = data.try_set(loaded);
                        let _ = failure.try_set(String::new());
                    }
                }
                Err(error) => {
                    // Тихий запрос (ответ уже стоит из памяти) об ошибке
                    // молчит: показанное остаётся верным.
                    if current && !quiet {
                        let _ = failure.try_set(error.human());
                        // Озвучка не загрузилась — и запускать в ней нечего.
                        let _ = pending.try_set(None);
                    }
                }
            }
            if current {
                let _ = loading.try_set(false);
            }
        });
    };

    // Своя оценка после успешного запроса — во все виденные ответы:
    // показанный и те, что лежат в памяти под другими озвучками.
    let on_voted = Callback::new(move |vote: Option<u8>| {
        let _ = data.try_update(|loaded| {
            if let Some(release) = loaded.release.as_mut() {
                release.your_vote = vote;
            }
        });
        let _ = seen.try_update_value(|seen| {
            for loaded in seen.values_mut() {
                if let Some(release) = loaded.release.as_mut() {
                    release.your_vote = vote;
                }
            }
        });
    });

    // Открыли из «Продолжить просмотр» — сразу в той озвучке и том
    // источнике, где смотрели, и серия запускается, как только они
    // загрузятся (`pending` ниже).
    let resume = nav.take_resume(id);

    // Один раз на жизнь экрана: экраны не размонтируются (ADR-011).
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            match resume {
                Some(resume) => load(Some(resume.voiceover_id), Some(resume.source_id)),
                None => load(None, None),
            }
        }
    });

    // Своя оценка, свой список и «в избранном» приезжают вместе с релизом,
    // а вход мог случиться уже после его открытия. Перечитываем той же
    // озвучкой и тем же источником, что выбраны сейчас: иначе смена входа
    // сбрасывала бы выбор человека.
    expect_context::<Auth>().on_change(move || {
        let (voiceover, source) =
            data.with_untracked(|shown| (shown.voiceover_id, shown.source_id));
        load(voiceover, source);
    });

    // Что показывает главная кнопка — целиком по данным.
    // Запоминается: отметка прогресса будит `data` раз в несколько секунд,
    // а кнопка от неё обычно не меняется.
    let action = Memo::new(move |_| {
        if loading.get() {
            return Action::Loading;
        }
        // Не загрузилось — не значит «источников нет»: данных просто нет.
        if !failure.with(|value| value.is_empty()) {
            return Action::Nothing("Релиз не загрузился");
        }
        data.with(|loaded| {
            if loaded.voiceovers.is_empty() {
                let announced = loaded
                    .release
                    .as_ref()
                    .and_then(|release| release.status.as_ref())
                    .map(|status| status.name.contains("Анонс"))
                    .unwrap_or(false);
                return Action::Nothing(if announced {
                    "Релиз ещё не вышел"
                } else {
                    "Серий нет"
                });
            }
            if loaded.episodes.is_empty() {
                return Action::Nothing("Серий нет");
            }
            // Недосмотренная, иначе следующая за досмотренной, иначе
            // первая: правило одно на кнопку, подпись под ней и свёрнутую
            // строку серий (`watch_plan`).
            let positions: Vec<i32> = loaded
                .episodes
                .iter()
                .map(|episode| episode.position)
                .collect();
            let (position, start) = watch_plan(&loaded.marks, &positions, ongoing(loaded));
            Action::Play { position, start }
        })
    });

    // Секунду, с которой продолжать, считает ядро: правило одно
    // (`Progress::is_resumable`), дублировать его во фронте нельзя.
    // `reveal` — запуск со страницы: плеер подводится в кадр (2.1).
    let start_at = move |position: i32, second: Option<f64>, reveal: bool| {
        let (source, voiceover, episode) = data.with_untracked(|loaded| {
            (
                loaded.source_id,
                loaded.voiceover_id,
                loaded
                    .episodes
                    .iter()
                    .find(|episode| episode.position == position)
                    .cloned(),
            )
        });
        let (Some(source), Some(voiceover)) = (source, voiceover) else {
            return;
        };
        let Some(episode) = episode else {
            return;
        };
        let Some(url) = episode.url.clone() else {
            toasts.show(
                "У этой серии пока нет видео — попробуйте другую озвучку",
                None,
            );
            return;
        };
        selected.set(Some(position));
        // Размотку, секунду возобновления и отметку делает сам плеер.
        let ticket = playing.with_untracked(|now| now.as_ref().map_or(0, |now| now.ticket + 1));
        playing.set(Some(EpisodeRef {
            embed: url,
            release_id: id,
            source_id: source,
            voiceover_id: voiceover,
            position,
            title: card.with_value(|card| card.title()),
            image: card.with_value(|card| card.image.clone()),
            start: second,
            ticket,
            reveal,
        }));
    };
    let start = move |position: i32| start_at(position, None, true);
    let start_episode = start;

    // Смена озвучки из плеера: экран перечитывается в новой озвучке, и та же
    // серия продолжается с той же секунды (№25a).
    // Сам отложенный запуск (`pending`) объявлен выше, рядом с `load`.
    if let Some(resume) = resume {
        pending.set(Some((resume.voiceover_id, resume.position, None, true)));
    }
    Effect::new(move |_| {
        let Some((voiceover, position, second, reveal)) = pending.get() else {
            return;
        };
        let (arrived, has_episode) = data.with(|loaded| {
            (
                loaded.voiceover_id == Some(voiceover),
                loaded
                    .episodes
                    .iter()
                    .any(|episode| episode.position == position),
            )
        });
        if loading.get() || !arrived {
            return;
        }
        pending.set(None);
        if has_episode {
            start_at(position, second, reveal);
        } else {
            toasts.show(format!("В этой озвучке нет серии {position}"), None);
        }
    });
    // Поля ответа — запомненными значениями: `data` один на весь ответ, и
    // его будит каждая отметка прогресса. `data.get().episodes` клонировал
    // весь ответ ради одного поля — по разу на читателя, а читает каждая
    // строка серии и панель плеера. Теперь поле клонируется раз на правку
    // `data`, а читатели просыпаются, только когда оно изменилось.
    let episodes = Memo::new(move |_| data.with(|loaded| loaded.episodes.clone()));
    let marks = Memo::new(move |_| data.with(|loaded| loaded.marks.clone()));
    let voiceovers = Memo::new(move |_| data.with(|loaded| loaded.voiceovers.clone()));
    let voiceover_id = Memo::new(move |_| data.with(|loaded| loaded.voiceover_id));
    let hooks = PlayerHooks {
        episodes: episodes.into(),
        marks: marks.into(),
        voiceovers: voiceovers.into(),
        voiceover_id: voiceover_id.into(),
        // Из самого плеера (⏮ ⏭, автопереход, окно «Серии») — без подводки.
        on_episode: Callback::new(move |(position, _auto): (i32, bool)| {
            start_at(position, None, false)
        }),
        beside_column: {
            let wide = crate::catalog::media_signal(TWO_PANES_QUERY);
            Signal::derive(move || wide.get())
        },
        on_voiceover: Callback::new(
            move |(voiceover, source, position, second): (i64, Option<i64>, i32, f64)| {
                pending.set(Some((voiceover, position, Some(second), false)));
                load(Some(voiceover), source);
            },
        ),
    };

    // Ссылка на релиз — веб-адрес оригинала (`https://anixart-app.com/`,
    // база взята из dex). Своя схема `anixart://` копировалась зря: её
    // некому отправить — у получателя приложения может не быть вовсе, а
    // в мессенджере она даже не станет ссылкой. Веб-адрес открывается у
    // всех, а у кого приложение есть — тому его откроет система.
    // Буфера обмена может не быть вовсе — тогда честно говорим об этом,
    // а не молчим.
    let copy_link = move || {
        let link = release_link(id);
        leptos::task::spawn_local(async move {
            if copy_to_clipboard(&link).await {
                toasts.show("Ссылка скопирована", None);
            } else {
                toasts.show("Буфер обмена недоступен", None);
            }
        });
    };

    let toggle_favorite = move || {
        if account.0.get_untracked().is_none() {
            toasts.need_sign_in("Избранное — после входа в аккаунт");
            return;
        }
        let want = !favorite.get_untracked();
        favorite.set(want);
        favorites.update(|count| *count = (*count + if want { 1 } else { -1 }).max(0));
        mutations.favorited(id, want);
        leptos::task::spawn_local(async move {
            let done = if want {
                bridge::add_favorite(id).await
            } else {
                bridge::remove_favorite(id).await
            };
            if let Err(error) = done {
                let _ = favorite.try_set(!want);
                let _ = favorites
                    .try_update(|count| *count = (*count - if want { 1 } else { -1 }).max(0));
                mutations.favorited(id, !want);
                toasts.failure("Не получилось", &error);
            }
        });
    };

    // Перенос в список — оптимистично: показываем сразу, откатываем по ошибке.
    let move_to = move |list: Option<String>| {
        if account.0.get_untracked().is_none() {
            toasts.need_sign_in("Списки — после входа в аккаунт");
            return;
        }
        let before = in_list.get_untracked();
        if before == list {
            return;
        }
        in_list.set(list.clone());
        mutations.moved(id, list.clone());
        leptos::task::spawn_local(async move {
            let done = match (&before, &list) {
                (_, Some(list)) => bridge::add_to_list(list, id).await,
                (Some(before), None) => bridge::remove_from_list(before, id).await,
                (None, None) => Ok(()),
            };
            if let Err(error) = done {
                let _ = in_list.try_set(before.clone());
                mutations.moved(id, before);
                toasts.failure("Не получилось", &error);
            }
        });
    };

    let episodes: Signal<Vec<Episode>> = episodes.into();
    let marks: Signal<Vec<EpisodeMark>> = marks.into();
    let narrow = single_column();
    // Телефон: под главной кнопкой — плашки «Серии» и «Озвучка». От 720 их
    // нет: при одной панели рядом с кнопкой стоит тональная «Серии», от 1360
    // серии — своей панелью (DESIGN.md, «Релиз, десктоп»).
    let phone: Signal<bool> = crate::catalog::media_signal(crate::catalog::PHONE_QUERY).into();
    // Что с серией главной кнопки на диске: «без сети» в подписи под ней —
    // только у скачанной целиком в выбранной озвучке и источнике.
    let queue = use_context::<crate::downloads::Queue>().map(|queue| queue.0);
    let offline = Memo::new(move |_| {
        let Action::Play { position, .. } = action.get() else {
            return false;
        };
        let Some(queue) = queue else {
            return false;
        };
        let (source, voiceover) = data.with(|loaded| (loaded.source_id, loaded.voiceover_id));
        queue.with(|entries| {
            crate::downloads::episode_state(entries, id, source, voiceover, position)
                .is_some_and(|(kind, ..)| kind == "done")
        })
    });
    // Подпись под главной кнопкой (`docs/ux/V11.md`, № 2): что именно
    // запустится — серия, озвучка, новая ли она и сколько осталось. Что
    // показывать, решает `watch_caption`; здесь только данные для неё.
    let caption = Memo::new(move |_| {
        let Action::Play { position, start } = action.get() else {
            return None;
        };
        let mark = marks.with(|marks| marks.iter().find(|mark| mark.position == position).copied());
        let voice = data.with(voiceover_name);
        Some(watch_caption(position, start, mark, voice, offline.get()))
    });
    // Слова подписи отдельно от доли: доля меняется с каждым процентом
    // просмотра, а слова — раз в минуту. Разметку строит память слов, а
    // ширину мини-полосы ведёт своя привязка (`caption_share`).
    let caption_words = Memo::new(move |_| caption.get().map(|caption| caption.words));
    let caption_share = Memo::new(move |_| {
        caption
            .get()
            .and_then(|caption| caption.progress)
            .unwrap_or(0)
    });
    // Тексты плашек «Серии» и «Озвучка» под главной кнопкой (только
    // телефон). Запомнены: плашки — кнопки, и перестраивать их на каждую
    // отметку прогресса значило бы раз в несколько секунд ронять с них фокус.
    let rows_text = Memo::new(move |_| {
        let Action::Play { position, .. } = action.get() else {
            return None;
        };
        // Остаток и серию называет подпись под кнопкой, и плашка «Озвучка»
        // их не повторяет: в ней озвучка и качество.
        data.with(|loaded| {
            let voice_text = voiceover_name(loaded).map(|voice| {
                let quality = loaded
                    .episodes
                    .iter()
                    .find(|episode| episode.position == position)
                    .and_then(|episode| episode.quality.clone());
                voice_plate(&voice, quality.as_deref())
            });
            Some((
                voice_text,
                last_episode(loaded, now()),
                episodes_count_line(loaded),
            ))
        })
    });

    // Серии на телефоне — шагом экрана, а не списком под шестью блоками
    // (переработка 2026-11-08, «серии внизу вообще не удобно»). В герое
    // остаётся строка «Серии ›», за ней — страница с озвучкой, источником и
    // списком, прокрученным к текущей серии. Страница живёт внутри экрана
    // релиза: плеер, отметки и выбор озвучки — его сигналы, и «назад»
    // со страницы (`data-back-step`) возвращает к релизу на то же место.
    // Одна колонка — с 1359 px и уже (`.release-body`): там серии уходили
    // под всё содержимое, и на узком окне это та же беда, что на телефоне.
    let episodes_page = RwSignal::new(false);
    // Строка озвучки под главной кнопкой открывает её выбор (N1).
    let voice_request = RwSignal::new(0_u32);
    // Раскрыты ли сведения в разделе «Об аниме» (стрелка раздела).
    let facts_open = RwSignal::new(false);
    let release_scroll = StoredValue::new(0);
    let open_episodes = move || {
        if let Some(screen) = crate::nav::active_screen() {
            release_scroll.set_value(screen.scroll_top());
        }
        episodes_page.set(true);
        queue_microtask(show_current_episode);
    };
    // Выбор озвучки из героя: на одной колонке — страница серий с ним, на
    // широком окне — он же в колонке справа.
    let open_voice = move || {
        if narrow.get_untracked() {
            open_episodes();
        }
        voice_request.update(|asked| *asked += 1);
    };
    // `then_player`: серию запустили со страницы — показываем плеер, а не
    // прежнее место страницы: он встаёт над описанием, и под пальцем его
    // не видно.
    let close_episodes = move |then_player: bool| {
        if !episodes_page.get_untracked() {
            return;
        }
        episodes_page.set(false);
        queue_microtask(move || {
            let Some(screen) = crate::nav::active_screen() else {
                return;
            };
            screen.set_scroll_top(release_scroll.get_value());
            // Фокус — на вход, которым пришли: кнопка «Серии» у главной
            // (от 720), плашка «Серии» или «Смотреть» (телефон).
            let found = if then_player {
                screen.query_selector(".player").ok().flatten()
            } else {
                [
                    ".release-series-button",
                    ".release-all-episodes, .release-episodes-entry",
                ]
                .into_iter()
                .find_map(|target| screen.query_selector(target).ok().flatten())
            };
            if let Some(found) = found {
                if then_player {
                    let top = found.get_bounding_client_rect().top()
                        - screen.get_bounding_client_rect().top();
                    screen.set_scroll_top(screen.scroll_top() + top as i32 - 8);
                } else if let Ok(button) = found.dyn_into::<web_sys::HtmlElement>() {
                    crate::nav::follow_focus(&button);
                }
            }
        });
    };
    // Уход с экрана страницу не закрывает: вернувшись, человек попадает
    // туда же, где был. Но экран, открытый на широком окне, страницы
    // показывать не должен — у серий там своя колонка.
    Effect::new(move |_| {
        if !narrow.get() && episodes_page.get_untracked() {
            episodes_page.set(false);
        }
    });

    view! {
        // Номер релиза в разметке — примета для самопроверки: иначе смену
        // экрана на «Ещё случайный» нечем отличить от перерисовки.
        <div
            class="stack release"
            class:release--episodes=move || episodes_page.get()
            data-release=id.to_string()
        >
            <Show when=move || !failure.with(|value| value.is_empty())>
                <ErrorState
                    message=failure
                    title="Релиз не загрузился"
                    on_retry=Callback::new(move |()| {
                        let (voiceover, source) = last_request.get_value();
                        load(voiceover, source);
                    })
                />
            </Show>

            // Десктоп от 1360 — две панели: основная и «Серии» шириной 360
            // (DESIGN.md, «Релиз, десктоп»); уже — одна панель, серии —
            // страницей. Телефон — лента без панелей с обложкой во всю ширину.
            // Адрес обложки — переменной на всю пару панелей: размытый слой
            // (`.release-backdrop`) в каждой панели берёт одну и ту же
            // картинку фоном (`docs/ux/V11.md`, № 4).
            <div
                class="release-body"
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
                <div class="release-content">
                    <span class="release-backdrop" aria-hidden="true">
                        <span></span>
                    </span>
                    <header class="release-hero">
                        // Обложка: на телефоне — во всю ширину, обрезана
                        // по верху постера и уходит в фон градиентом; на
                        // десктопе — слева, 160–240 по ширине панели, и
                        // тянется по высоте колонки рядом.
                        <span
                            class="poster poster--large"
                            use:hero=card.with_value(|card| card.title())
                        >
                            {
                                let letter = card.with_value(|card| card.letter());
                                let image = card.with_value(|card| card.image.clone());
                                move || match (proxy.get(), image.clone()) {
                                    (Some(base), Some(url)) => {
                                        let base = Some(base);
                                        let src = bridge::image(&base, &url, 480);
                                        // Обложка — самая крупная картинка
                                        // страницы: на телефоне во всю ширину
                                        // экрана. Грузится первой
                                        // (`fetchpriority`).
                                        let set = bridge::image_set(&base, &url, &[320, 480, 720]);
                                        view! {
                                            <FadeImage
                                                src=src
                                                srcset=set
                                                sizes="(max-width: 719px) 100vw, 240px"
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
                            // Телефон: обложка продолжается под показателями
                            // и главной кнопкой, размытие нарастает слоями —
                            // копии той же обложки, каждая размыта сильнее
                            // и проявляется ниже предыдущей.
                            <span class="release-blur" aria-hidden="true">
                                <span></span>
                                <span></span>
                                <span></span>
                            </span>
                        </span>

                        <div class="release-headline">
                            // Название и сведения под ним: на телефоне этот
                            // блок стоит поверх нижней части обложки.
                            <div class="release-heading">
                                // ⓘ открывает названия с копированием, «⋮» —
                                // действия над релизом. На телефоне обе —
                                // круглые кнопки поверх обложки справа.
                                <div class="release-name">
                                    // На десктопе — не больше трёх строк;
                                    // полное — в подсказке.
                                    <h2 class="release-title" title=card.with_value(|card| card.title())>
                                        {card.with_value(|card| card.title())}
                                    </h2>
                                    <Titles
                                        ru=Signal::derive(move || {
                                            data.with(|data| title_ru(data, card)).unwrap_or_default()
                                        })
                                        original=Signal::derive(move || {
                                            data.with(|data| original(data, card)).unwrap_or_default()
                                        })
                                    />
                                    // Действия над релизом целиком — из
                                    // `bottom_sheet_release_more` оригинала, но
                                    // только те, что у нас действительно работают.
                                    <ActionMenu
                                        label="Действия над релизом"
                                        items=Signal::derive(|| {
                                            vec![
                                                MenuItem::new("link", "Скопировать ссылку"),
                                                MenuItem::new("comments", "Все комментарии"),
                                                MenuItem::new("reload", "Обновить"),
                                            ]
                                        })
                                        on_pick=Callback::new(move |picked: String| {
                                            match picked.as_str() {
                                                "link" => copy_link(),
                                                "comments" => {
                                                    nav.open_comments(
                                                        Discussion::Release(id),
                                                        card.with_value(|card| card.title()),
                                                    )
                                                }
                                                "reload" => {
                                                    let loaded = data.get_untracked();
                                                    load(loaded.voiceover_id, loaded.source_id);
                                                }
                                                _ => {}
                                            }
                                        })
                                        anchor="release-more"
                                        class="btn btn--ghost release-more"
                                        icon=IconSize::Lg
                                    />
                                </div>
                                // Латинское название, возраст в рамке и «Сериал ·
                                // 2026». На телефоне — двумя строками, на
                                // десктопе — одной, возраст первым.
                                // `div`, а не `p`: это строка сведений, а не
                                // абзац для чтения.
                                <div class="release-original">
                                    <Show when=move || data.with(|data| original(data, card)).is_some()>
                                        <span class="release-latin">
                                            {move || data.with(|data| original(data, card)).unwrap_or_default()}
                                        </span>
                                    </Show>
                                    <span class="release-kind">
                                        {move || {
                                            data.with(age)
                                                .map(|label| {
                                                    view! { <Micro label=label tone="invert" /> }
                                                })
                                        }}
                                        <span class="release-kind-text">
                                            {move || data.with(|data| kind_line(data, card))}
                                        </span>
                                    </span>
                                </div>
                            </div>

                            // Заметки администрации («материал лицензирован», …)
                            // не показываем (F11, правило владельца 2026-11-20).

                            // Строка показателей (DESIGN.md): ячейки через
                            // делитель — оценка, серии, день выхода, студия.
                            // На телефоне видны первые три.
                            <div class="release-stats" role="list">
                                {move || {
                                    data.with(|data| stats_cells(data, card))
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

                            // Главная кнопка 56 с подписью и четыре плитки
                            // под ней. От 720 обёртки `.release-headline` и
                            // `.release-actions` раскрыты (`display:
                            // contents`): их дети — ячейки сетки шапки,
                            // места решает ширина панели (зона R-G).
                            <div class="release-actions">
                                <div class="release-action">
                                    {move || match action.get() {
                                        Action::Loading => {
                                            view! {
                                                <button
                                                    class="btn btn--primary btn--lg"
                                                    type="button"
                                                    disabled=true
                                                >
                                                    "Загрузка…"
                                                </button>
                                            }
                                                .into_any()
                                        }
                                        // Смотреть нечего — серая пилюля того же
                                        // роста с часами и причиной.
                                        Action::Nothing(reason) => {
                                            view! {
                                                <p class="release-unavailable">
                                                    <Icon name="clock" size=IconSize::Md />
                                                    <span class="state-title">{reason}</span>
                                                </p>
                                            }
                                                .into_any()
                                        }
                                        // Одна колонка без своей истории — одно
                                        // слово «Смотреть», и оно же вход в серии,
                                        // как в оригинале (телефон, 2026-11-08).
                                        Action::Play { start: Start::First, .. } if narrow.get() => {
                                            view! {
                                                <EpisodesEntry
                                                    data=data
                                                    on_open=Callback::new(move |()| open_episodes())
                                                />
                                            }
                                                .into_any()
                                        }
                                        // С историей кнопка называет серию и
                                        // запускает её сразу (на телефоне —
                                        // полный экран, ADR-019): «Продолжить N
                                        // серию» у недосмотренной, «Смотреть N
                                        // серию» у следующей за досмотренной.
                                        // Список серий — строкой «Серии» ниже.
                                        Action::Play { position, start } => {
                                            view! {
                                                <button
                                                    class="btn btn--primary btn--lg"
                                                    class:release-continue=start == Start::Resume
                                                    type="button"
                                                    on:click=move |_| start_episode(position)
                                                >
                                                    <Icon name="play" size=IconSize::Md filled=true />
                                                    <span class="btn-label">{watch_label(position, start)}</span>
                                                </button>
                                            }
                                                .into_any()
                                        }
                                    }}
                                    // Вход в серии рядом с главной (вариант
                                    // «Серии кнопкой», `docs/ux/m3/release-layout.html`):
                                    // тональная кнопка 56 вместо плашек «Серии» и
                                    // «Озвучка». Только при одной панели от 720:
                                    // на телефоне — плашки, от 1360 серии стоят
                                    // своей панелью. На узкой панели — один
                                    // значок, имя — в `aria-label`.
                                    {move || {
                                        let shown = match action.get() {
                                            Action::Play { .. } => Some(false),
                                            Action::Loading if card.with_value(rows_expected) => Some(true),
                                            _ => None,
                                        };
                                        let waiting = shown.filter(|_| narrow.get() && !phone.get())?;
                                        Some(view! {
                                            <button
                                                class="btn btn--secondary release-series-button"
                                                type="button"
                                                aria-label="Серии"
                                                title="Серии"
                                                disabled=waiting
                                                on:click=move |_| open_episodes()
                                            >
                                                <Icon name="stack-simple" size=IconSize::Tile />
                                                <span class="release-series-label" aria-hidden="true">"Серии"</span>
                                            </button>
                                        })
                                    }}
                                    // «Ещё случайный» — только у релиза, до
                                    // которого дошли жребием: круглая кнопка с
                                    // одним значком, на телефоне плавающая. Имя —
                                    // в `aria-label` и `title`.
                                    // На десктопе — в ряду главной кнопки, после
                                    // «Серии».
                                    <Show when=move || nav.is_random(id)>
                                        <button
                                            class="btn btn--secondary release-reroll"
                                            type="button"
                                            data-reroll="release"
                                            disabled=move || rerolling.get()
                                            aria-label=move || {
                                                if rerolling.get() {
                                                    "Бросаем ещё раз"
                                                } else {
                                                    "Ещё случайный"
                                                }
                                            }
                                            title=move || {
                                                if rerolling.get() {
                                                    "Бросаем…"
                                                } else {
                                                    "Ещё случайный"
                                                }
                                            }
                                            on:click=move |_| reroll()
                                        >
                                            <Icon name="shuffle" size=IconSize::Md />
                                        </button>
                                    </Show>
                                    // Подпись под кнопкой на всех ширинах
                                    // (`docs/ux/V11.md`, № 2): метка «Новая»
                                    // или мини-полоса, серия либо остаток,
                                    // озвучка. Пока релиз едет, место
                                    // подписи держит пустая строка — плитки
                                    // под кнопкой не прыгают.
                                    {move || {
                                        match caption_words.get() {
                                            Some(words) => {
                                                let tail = caption_tail(&words);
                                                Some(view! {
                                                    <p class="release-caption" use:arrive_on_mount>
                                                        {words.fresh.then(|| view! { <Micro label="Новая" tone="new" /> })}
                                                        {words.started.then(|| view! {
                                                            <span
                                                                class="release-caption-bar"
                                                                aria-hidden="true"
                                                                style=move || format!("--progress: {}%", caption_share.get())
                                                            ></span>
                                                        })}
                                                        <span class="release-caption-text">
                                                            <span class="release-caption-what">{words.text.clone()}</span>
                                                            {tail.map(|tail| view! {
                                                                <span class="release-caption-dot" aria-hidden="true">" · "</span>
                                                                {words.offline.then(|| view! {
                                                                    <Icon name="check-circle" size=IconSize::Sm filled=true />
                                                                })}
                                                                <span class="release-caption-tail">{tail}</span>
                                                            })}
                                                        </span>
                                                    </p>
                                                }
                                                    .into_any())
                                            }
                                            None if matches!(action.get(), Action::Loading)
                                                && card.with_value(rows_expected) =>
                                            {
                                                Some(view! {
                                                    <p class="release-caption release-caption--waiting" aria-hidden="true">
                                                        <span class="skeleton release-caption-skeleton"></span>
                                                    </p>
                                                }
                                                    .into_any())
                                            }
                                            None => None,
                                        }
                                    }}
                                </div>

                                // Четыре плитки (DESIGN.md, «Плитки
                                // действий»; `docs/ux/V11.md`, № 17): «В
                                // список», «Избранное», отзывы числом,
                                // «В коллекцию». Подписи короткие — чтобы
                                // четыре помещались на 360.
                                <div class="release-panel release-panel--four">
                                    <ListTile
                                        in_list=in_list
                                        counts=Signal::derive(move || data.with(list_counts))
                                        on_pick=Callback::new(move |picked: Option<String>| move_to(picked))
                                    />

                                    // «В избранное» — действие, а не счётчик
                                    // (этап 6): подпись словами, включённое —
                                    // залитое сердце на `accent-surface`.
                                    // Число живёт в подсказке и в блоке «В
                                    // списках у людей».
                                    <button
                                        class="release-tile release-chip release-tile--favorite"
                                        class:release-chip--on=move || favorite.get()
                                        type="button"
                                        aria-pressed=move || if favorite.get() { "true" } else { "false" }
                                        // Имя постоянное, состояние — `aria-pressed`
                                        // и залитое сердце.
                                        aria-label=move || {
                                            format!("В избранное · в избранном у {}", grouped(favorites.get()))
                                        }
                                        title=move || {
                                            format!(
                                                "{} · в избранном у {}",
                                                if favorite.get() { "Убрать из избранного" } else { "В избранное" },
                                                grouped(favorites.get()),
                                            )
                                        }
                                        on:click=move |_| toggle_favorite()
                                    >
                                        <Icon name="heart" filled=favorite size=IconSize::Tile />
                                        <span class="release-tile-label">
                                            {move || if favorite.get() { "В избранном" } else { "Избранное" }}
                                        </span>
                                    </button>

                                    <button
                                        class="release-tile release-chip"
                                        type="button"
                                        aria-label=move || match data.with(comment_count) {
                                            Some(count) => format!("Комментарии: {}", grouped(count)),
                                            None => "Комментарии".to_string(),
                                        }
                                        title="Комментарии"
                                        on:click=move |_| {
                                            nav.open_comments(Discussion::Release(id), card.with_value(|card| card.title()))
                                        }
                                    >
                                        <Icon name="chat-circle" size=IconSize::Tile />
                                        // Число — только из ответа: в карточке
                                        // его нет, до ответа здесь слово. С
                                        // числом слова нет: плиток четыре, и
                                        // «Отзывы · 606» в четверть ряда на 360
                                        // не помещается.
                                        {move || match data.with(comment_count) {
                                            Some(count) => {
                                                view! {
                                                    <span class="release-tile-label">
                                                        <span class="release-tile-text">
                                                            <span class="release-chip-count">{grouped(count)}</span>
                                                        </span>
                                                    </span>
                                                }
                                                    .into_any()
                                            }
                                            None => view! {
                                                <span class="release-tile-label">"Отзывы"</span>
                                            }
                                                .into_any(),
                                        }}
                                    </button>

                                    <CollectionTile
                                        release_id=id
                                        title=card.with_value(|card| card.title())
                                    />
                                </div>
                            </div>

                            // «Серии» и «Озвучка» (DESIGN.md, «Строки списка»)
                            // — только на телефоне: две связанные плашки,
                            // первая ведёт на страницу серий, вторая — к
                            // выбору озвучки. От 720 их место заняла кнопка
                            // «Серии» рядом с главной, а от 1360 — панель.
                            {move || match rows_text.get().filter(|_| phone.get()) {
                                Some((voice_text, fresh, count)) => {
                                    Some(view! {
                                        <div class="release-rows">
                                            <button
                                                class="release-row release-all-episodes"
                                                type="button"
                                                on:click=move |_| open_episodes()
                                            >
                                                <Icon name="stack-simple" size=IconSize::Lg />
                                                <span class="release-row-text">
                                                    <span class="release-row-title">"Серии"</span>
                                                    {match fresh {
                                                        Some(fresh) => view! {
                                                            <span class="release-row-note release-last">
                                                                <span>{fresh}</span>
                                                            </span>
                                                        }
                                                            .into_any(),
                                                        None => view! {
                                                            <span class="release-row-note">{count}</span>
                                                        }
                                                            .into_any(),
                                                    }}
                                                </span>
                                                <Icon name="caret-right" size=IconSize::Lg />
                                            </button>
                                            {voice_text.map(|text| view! {
                                                <button
                                                    class="release-row release-voice"
                                                    type="button"
                                                    aria-label=format!("Озвучка: {text}. Выбрать другую")
                                                    on:click=move |_| open_voice()
                                                >
                                                    <Icon name="microphone" size=IconSize::Lg />
                                                    <span class="release-row-text">
                                                        <span class="release-row-title" aria-hidden="true">"Озвучка"</span>
                                                        <span class="release-row-note release-voice-text">{text.clone()}</span>
                                                    </span>
                                                    <Icon name="caret-right" size=IconSize::Lg />
                                                </button>
                                            })}
                                        </div>
                                    }
                                    .into_any())
                                }
                                // Ответа ещё нет. Плашки держат своё место
                                // заготовкой: иначе «Об аниме» уезжало вниз
                                // на две плашки по 64 (ревью 2026-12-05).
                                // Только когда серии по карточке ожидаются —
                                // у анонса плашек не будет, и место
                                // схлопнулось бы обратно.
                                None if phone.get()
                                    && matches!(action.get(), Action::Loading)
                                    && card.with_value(rows_expected) =>
                                {
                                    Some(view! {
                                        <div class="release-rows release-rows--skeleton" aria-hidden="true">
                                            {(0..2)
                                                .map(|_| view! {
                                                    <div class="release-row release-row--skeleton">
                                                        <span class="skeleton release-row-skeleton-icon"></span>
                                                        <span class="release-row-text">
                                                            <span class="skeleton release-row-skeleton-title"></span>
                                                            <span class="skeleton release-row-skeleton-note"></span>
                                                        </span>
                                                    </div>
                                                })
                                                .collect_view()}
                                        </div>
                                    }
                                    .into_any())
                                }
                                None => None,
                            }}
                        </div>
                    </header>

                    // Плеер во всю ширину: смотреть — главное, ради чего сюда пришли.
                    <Show when=move || playing.with(|value| value.is_some())>
                        <Player episode=Signal::derive(move || playing.get()) hooks=hooks />
                    </Show>

                    // «Об аниме»: описание и жанры чипами. Сведения строками
                    // (сезон, страна, студия, автор…) — за стрелкой раздела:
                    // раскрываются на месте, без анимации высоты.
                    <section class="release-section release-info">
                        <div class="section-head">
                            <div class="section-head-text">
                                <h3 class="section-title">"Об аниме"</h3>
                            </div>
                            <Show when=move || !data.with(facts_rows).is_empty()>
                                <button
                                    class="section-action release-facts-toggle"
                                    type="button"
                                    aria-controls=format!("release-facts-{id}")
                                    aria-expanded=move || if facts_open.get() { "true" } else { "false" }
                                    aria-label=move || if facts_open.get() { "Свернуть сведения" } else { "Все сведения" }
                                    title=move || if facts_open.get() { "Свернуть сведения" } else { "Все сведения" }
                                    on:click=move |_| facts_open.update(|open| *open = !*open)
                                >
                                    <Icon name="caret-right" size=IconSize::Lg />
                                </button>
                            </Show>
                        </div>

                        // Пока релиз едет — заготовка описания.
                        <Show when=move || loading.get() && data.with(|data| data.release.is_none())>
                            <SkeletonReleaseBody />
                        </Show>

                        <Show when=move || {
                            data.with(|data| {
                                data.release
                                    .as_ref()
                                    .and_then(|release| release.description.as_deref())
                                    .is_some_and(|text| !text.trim().is_empty())
                            })
                        }>
                            <CollapsibleText prefix="release" text=Signal::derive(move || {
                                data.with(|data| {
                                    data.release
                                        .as_ref()
                                        .and_then(|release| release.description.clone())
                                        .unwrap_or_default()
                                })
                            }) />
                        </Show>

                        <div class="chip-row">
                            <For
                                each=move || data.with(genres)
                                key=|genre| genre.clone()
                                children=move |genre| view! { <Chip label=genre /> }
                            />
                        </div>

                        // Факты строками со значками: пустое не рисуется —
                        // «Студия: —» ничего не сообщает.
                        <ul
                            class="release-facts"
                            id=format!("release-facts-{id}")
                            hidden=move || !facts_open.get()
                        >
                            {move || {
                                data.with(facts_rows)
                                    .into_iter()
                                    .map(|(icon, fact)| {
                                        view! {
                                            <li class="release-fact">
                                                <Icon name=icon size=IconSize::Md />
                                                <span>{fact}</span>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </ul>
                    </section>

                    // «Оценки» и «В списках у людей»: на десктопе — в две
                    // колонки, на телефоне — друг под другом. `auto-fit`:
                    // если второго нет, первый разворачивается на всю строку.
                    // Пока релиз едет, блоков нет: пустой рейтинг писал
                    // «Недостаточно голосов» — пустоту, которой нет.
                    <Show when=move || figures_shown.get()>
                        <div class="release-figures" use:arrive_on_mount>
                            // Телефон: одна группа «Оценки и списки» из трёх
                            // связанных плашек (`docs/ux/V11.md`, № 3); свои
                            // заголовки блоков там скрыты каскадом. Десктоп —
                            // пара в ряд со своими заголовками, этого нет.
                            <div class="section-head figures-head">
                                <div class="section-head-text">
                                    <h3 class="section-title">"Оценки и списки"</h3>
                                </div>
                            </div>
                            <Rating data=data card=card release_id=id on_voted=on_voted />
                            <ListStats data=data favorites=favorites />
                        </div>
                    </Show>

                    <Show when=move || {
                        data.with(|data| {
                            data.release.as_ref().is_some_and(|release| !release.screenshots.is_empty())
                        })
                    }>
                        <div class="section-head">
                            <div class="section-head-text">
                                <h3 class="section-title">"Кадры"</h3>
                            </div>
                        </div>
                        // Своя горизонтальная прокрутка — значит, её надо
                        // сохранять при уходе с экрана.
                        <Rail keep="shots" kind="shots">
                            <For
                                each=move || {
                                    data.with(|data| {
                                        data.release
                                            .as_ref()
                                            .map(|release| release.screenshots.clone())
                                            .unwrap_or_default()
                                    })
                                }
                                key=|url| url.clone()
                                children=move |url| {
                                    // Через прокси: прямая ссылка на CDN
                                    // наружу не отдаётся (ADR-005).
                                    let shot = url.clone();
                                    view! {
                                        <span class="shot">
                                            {move || {
                                                proxy
                                                    .get()
                                                    .map(|base| {
                                                        let src = bridge::image(
                                                            &Some(base),
                                                            &shot,
                                                            480,
                                                        );
                                                        view! {
                                                            <FadeImage src=src />
                                                        }
                                                    })
                                            }}
                                        </span>
                                    }
                                }
                            />
                        </Rail>
                    </Show>

                    // Дальше — то, что объясняет релиз чужими глазами:
                    // франшиза, похожее, коллекции и разговор о нём. Порядок
                    // тот же, что в оригинале, и каждый блок пропадает
                    // целиком, если данных под него не приехало.
                    <Related data=data release_id=id />
                    <Recommended data=data />
                    <ReleaseCollections data=data release_id=id />

                    // Комментарии — последними на странице, как в оригинале
                    // (`fragment_release`). Серии больше не стоят лентой под
                    // содержимым (страница при одной колонке, панель от
                    // 1360), поэтому блок живёт в основной панели.
                    <CommentsBlock of=Discussion::Release(id) title=card.with_value(|card| card.title()) />
                </div>

                // Серии своей панелью от 1360 — частью страницы, без своей
                // прокрутки (F1); на одной колонке — страницей серий.
                <Episodes
                    data=data
                    episodes=episodes
                    marks=marks
                    selected=selected
                    loading=loading
                    release_id=id
                    page=episodes_page
                    on_play=Callback::new(move |position| {
                        // Плеера на странице нет (Android): серия идёт в
                        // полном экране, а «назад» из него возвращает к
                        // тому же списку — как экран серий оригинала.
                        if !crate::player::fullscreen_only() {
                            close_episodes(true);
                        }
                        start(position);
                    })
                    on_close=Callback::new(move |()| close_episodes(false))
                    on_pick=Callback::new(move |(voiceover, source)| load(Some(voiceover), source))
                    voice_request=voice_request
                />
            </div>
        </div>
    }
}

/// Серии: заголовок, массовые действия и сам список.
///
/// На десктопе — своя колонка рядом со страницей релиза. На телефоне —
/// страница внутри экрана релиза (`page`): заголовок со стрелкой назад,
/// строки «Озвучка ›» и «Источник ›», как в настройках, переход к серии по
/// номеру у длинных релизов и список, прокрученный к текущей серии.
#[component]
fn Episodes(
    data: RwSignal<ReleaseScreenData>,
    episodes: Signal<Vec<Episode>>,
    marks: Signal<Vec<EpisodeMark>>,
    selected: RwSignal<Option<i32>>,
    loading: RwSignal<bool>,
    release_id: i64,
    /// Открыта ли страница серий (одна колонка: телефон и узкое окно).
    page: RwSignal<bool>,
    on_play: Callback<i32>,
    on_close: Callback<()>,
    on_pick: Callback<(i64, Option<i64>)>,
    /// Просьба открыть выбор озвучки из героя (строка под главной кнопкой,
    /// N1 `docs/ux/DESIGN-FINDINGS.md`): растёт на единицу при каждой.
    voice_request: RwSignal<u32>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let narrow = single_column();
    let shown = Signal::derive(move || !narrow.get() || page.get());
    let paged = Signal::derive(move || narrow.get() && page.get());
    let resume = Memo::new(move |_| marks.with(|marks| resume_from(marks)));
    // Источник и озвучка показанного списка — строкам, одним значением на
    // всех: иначе каждая строка читала бы `data` на каждую отметку прогресса.
    let ids = Memo::new(move |_| data.with(|loaded| (loaded.source_id, loaded.voiceover_id)));
    // Колонка серий (от 1360) — часть страницы, без своей прокрутки и
    // липкости (F1, `docs/ux/DESIGN-FINDINGS.md`): «как сбоку прилеплены» —
    // владелец, 2026-11-20. У длинных сериалов в ней кусок вокруг текущей
    // серии (иначе той, где остановились), остальное — по «Показать все».
    let expanded = RwSignal::new(false);
    let windowed = Signal::derive(move || {
        !paged.get() && !expanded.get() && episodes.with(|all| all.len() > COLUMN_ROWS)
    });
    let visible = Memo::new(move |_| {
        let windowed = windowed.get();
        episodes.with(|all| {
            if !windowed || all.len() <= COLUMN_ROWS {
                return all.clone();
            }
            // Не выбрано и недосмотренной нет — к серии за последней
            // досмотренной: иначе у того, кто ушёл дальше двенадцатой, в
            // колонке стояли одни просмотренные, а следующая пряталась за
            // «Показать все» (владелец, 2026-12-05).
            let anchor = selected.get().or_else(|| resume.get()).or_else(|| {
                marks.with(|marks| after_watched(marks, all.iter().map(|e| e.position)))
            });
            let index = anchor
                .and_then(|position| all.iter().position(|episode| episode.position == position))
                .unwrap_or(0);
            let start = index
                .saturating_sub(COLUMN_BEFORE)
                .min(all.len() - COLUMN_ROWS);
            all[start..start + COLUMN_ROWS].to_vec()
        })
    });

    // Страница выбора озвучки или источника поверх списка серий. Прокрутка
    // списка запоминается при входе и возвращается при выходе «назад»; после
    // выбора список другой, и экран встаёт к его текущей серии.
    let choosing = RwSignal::new(None::<PickKind>);
    // Выбрали другую озвучку или источник — пока не пришёл ответ, прежний
    // список не показываем: он пару секунд выдавал себя за новый (телефон,
    // 2026-11-08). Вместо него — заготовки строк, а в строке выбора — уже
    // выбранное название.
    let switching = RwSignal::new(None::<(PickKind, String)>);
    // Следит и за `switching`: ответ из памяти экрана приходит без
    // загрузки, и `loading` тогда не меняется вовсе.
    Effect::new(move |_| {
        if !loading.get() && switching.with(|value| value.is_some()) {
            switching.set(None);
            // Новый список встал — к его текущей серии, как при входе.
            if paged.get_untracked() {
                queue_microtask(show_current_episode);
            }
        }
    });
    let list_scroll = StoredValue::new(0);
    Effect::new(move |_| {
        if !shown.get() {
            choosing.set(None);
        }
    });
    let open_choice = Callback::new(move |kind: PickKind| {
        if let Some(screen) = crate::nav::active_screen() {
            list_scroll.set_value(screen.scroll_top());
        }
        choosing.set(Some(kind));
        let page_mode = paged.get_untracked();
        queue_microtask(move || {
            let Some(screen) = crate::nav::active_screen() else {
                return;
            };
            if page_mode {
                screen.set_scroll_top(0);
            } else {
                // Колонка: выбор встаёт на место списка — подводим её верх.
                show_episodes_column(&screen);
            }
            // Сначала выбранная: `query_selector` со списком через запятую
            // отдаёт первую подходящую в документе — то есть всегда первую
            // строку, а не выбранную.
            let option = screen
                .query_selector(".pick-option--on")
                .ok()
                .flatten()
                .or_else(|| screen.query_selector(".pick-option").ok().flatten());
            if let Some(option) = option
                && let Ok(option) = option.dyn_into::<web_sys::HtmlElement>()
            {
                crate::nav::follow_focus(&option);
            }
        });
    });
    let close_choice = move |picked: bool| {
        let Some(kind) = choosing.get_untracked() else {
            return;
        };
        choosing.set(None);
        let page_mode = paged.get_untracked();
        queue_microtask(move || {
            let Some(screen) = crate::nav::active_screen() else {
                return;
            };
            // В колонке после выбора — туда, откуда пришли: страница не
            // прыгает к строке серии посреди чтения.
            if picked && page_mode {
                show_current_episode();
                return;
            }
            screen.set_scroll_top(list_scroll.get_value());
            let selector = format!(".pick-row[data-pick=\"{}\"]", kind.title());
            if let Ok(Some(row)) = screen.query_selector(&selector)
                && let Ok(row) = row.dyn_into::<web_sys::HtmlElement>()
            {
                crate::nav::follow_focus(&row);
            }
        });
    };

    Effect::new(move |previous: Option<u32>| {
        let asked = voice_request.get();
        if previous.is_some_and(|previous| previous != asked) {
            open_choice.run(PickKind::Voiceover);
        }
        asked
    });

    // Свои отметки — циклом по сериям (прогресс локальный, по серии), а на
    // сервер — одним запросом на весь источник (`sync_episodes_watched`,
    // `episode/watch` оригинала); без входа он молча ничего не делает. Один
    // тост в конце. Показанное меняем сами: команда пишет в файл настроек и ничего
    // не возвращает, а перезапрашивать экран ради галочек — лишний круг.
    let mark_all = move |watched: bool| {
        let loaded = data.get_untracked();
        let (Some(source), Some(voiceover)) = (loaded.source_id, loaded.voiceover_id) else {
            return;
        };
        let positions: Vec<i32> = loaded
            .episodes
            .iter()
            .map(|episode| episode.position)
            .collect();
        if positions.is_empty() {
            return;
        }
        let title = loaded
            .release
            .as_ref()
            .map(|release| release.title())
            .unwrap_or_default();
        let image = loaded
            .release
            .as_ref()
            .and_then(|release| release.image.clone());
        // «Досмотрено» ядро считает от длительности, поэтому без неё отметка
        // не встанет вовсе: берём длительность релиза, иначе обычные 24 мин.
        let duration = loaded
            .release
            .as_ref()
            .and_then(|release| release.duration)
            .filter(|minutes| *minutes > 0)
            .map(|minutes| f64::from(minutes) * 60.0)
            .unwrap_or(DEFAULT_DURATION);

        for position in &positions {
            bridge::remember_progress(
                release_id,
                source,
                *position,
                voiceover,
                if watched { duration } else { 0.0 },
                watched.then_some(duration),
                title.clone(),
                image.clone(),
                // Отметки ставим сами ниже — сразу и все разом.
                |_| {},
            );
        }
        data.update(|loaded| {
            loaded.marks = positions
                .iter()
                .map(|position| EpisodeMark {
                    position: *position,
                    percent: if watched { 100 } else { 0 },
                    finished: watched,
                    minutes_left: 0,
                })
                .collect();
        });
        toasts.show(
            if watched {
                "Все серии отмечены просмотренными"
            } else {
                "Отметки сняты"
            },
            None,
        );
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::sync_episodes_watched(release_id, source, watched).await {
                toasts.failure("Отметки не ушли на сервер", &error);
            }
        });
    };

    // «Скачать серии» (V11, № 6): меню не ставит всё в очередь сразу, а
    // открывает диалог — что скачать, в каком качестве и хватит ли места
    // (`downloads::DownloadDialog`; считает ядро).
    let download_ask = RwSignal::new(None::<crate::downloads::BulkAsk>);
    let download_all = move || {
        let loaded = data.get_untracked();
        let (Some(source), Some(voiceover)) = (loaded.source_id, loaded.voiceover_id) else {
            return;
        };
        let title = loaded
            .release
            .as_ref()
            .map(|release| release.title())
            .unwrap_or_default();
        let episodes: Vec<(i32, String)> = loaded
            .episodes
            .iter()
            .filter_map(|episode| episode.url.clone().map(|url| (episode.position, url)))
            .collect();
        if episodes.is_empty() {
            toasts.show("В этой озвучке ещё нет видео — выберите другую", None);
            return;
        }
        let names = episodes_subtitle(&loaded);
        download_ask.set(Some(crate::downloads::BulkAsk {
            release_id,
            source_id: source,
            voiceover_id: voiceover,
            subtitle: if names.is_empty() {
                title.clone()
            } else {
                format!("{title} · {names}")
            },
            // Название релиза, без номера серии: по нему ядро называет
            // каталог, и с «— N серия» каждая серия уезжала в свой —
            // «Скачано» не собиралось в группу.
            title,
            voiceover: voiceover_name(&loaded),
            source: source_name(&loaded),
            episodes,
            watched: loaded
                .marks
                .iter()
                .filter(|mark| mark.finished)
                .map(|mark| mark.position)
                .collect(),
            minutes: loaded
                .release
                .as_ref()
                .and_then(|release| release.duration)
                .and_then(|minutes| u32::try_from(minutes).ok()),
        }));
    };

    let list = move || {
        view! {
            <div
                class="episode-list"
                data-keep-scroll="episodes"
                hidden=move || choosing.with(|value| value.is_some()) || switching.with(|value| value.is_some())
            >
                <For
                    each=move || visible.get()
                    // Ключ — всё, что строка вынимает из серии один раз:
                    // у другой озвучки те же номера, но свои ссылки, имена и
                    // бейджи. С ключом по одному номеру строка переживала
                    // смену озвучки, и «Скачать» ставило в очередь видео
                    // прежней озвучки под именем новой.
                    key=|episode| (
                        episode.position,
                        episode.url.clone(),
                        episode.name.clone(),
                        episode.is_filler,
                        episode.quality.clone(),
                    )
                    children=move |episode| {
                        view! {
                            <EpisodeRow
                                episode=episode
                                marks=marks
                                selected=selected
                                resume=resume
                                ids=ids
                                data=data
                                release_id=release_id
                                on_play=on_play
                            />
                        }
                    }
                />
            </div>
        }
    };

    // Переход к серии по номеру — у длинных релизов: листать двести строк
    // пальцем до сто сорок восьмой незачем.
    let jump = RwSignal::new(String::new());
    let go_to = move || {
        let Ok(position) = jump.get_untracked().trim().parse::<i32>() else {
            return;
        };
        let Some(screen) = crate::nav::active_screen() else {
            return;
        };
        let selector = format!(".episode[data-anchor=\"episode-{position}\"] .episode-open");
        match screen.query_selector(&selector) {
            Ok(Some(row)) => {
                scroll_row_into_view(&screen, &row);
                if let Ok(row) = row.dyn_into::<web_sys::HtmlElement>() {
                    let _ = row.focus();
                }
            }
            _ => toasts.show(format!("Серии {position} в этой озвучке нет"), None),
        }
    };

    let menu = move || {
        view! {
            // Меню действий над сериями — только когда серии есть:
            // «Скачать все» над пустотой обещает то, чего нет.
            <Show when=move || !episodes.with(|value| value.is_empty())>
                <ActionMenu
                    label="Действия над сериями"
                    items=Signal::derive(|| {
                        vec![
                            MenuItem::new("watched", "Все серии просмотрены"),
                            MenuItem::new("clear", "Снять отметки"),
                            MenuItem::new("download", "Скачать серии…"),
                        ]
                    })
                    on_pick=Callback::new(move |picked: String| {
                        match picked.as_str() {
                            "watched" => mark_all(true),
                            "clear" => mark_all(false),
                            "download" => download_all(),
                            _ => {}
                        }
                    })
                    anchor="release-episodes"
                    class="btn btn--ghost release-more"
                    icon=IconSize::Lg
                />
                <crate::downloads::DownloadDialog ask=download_ask />
            </Show>
        }
    };

    // Скрытый, а не снятый: при одной колонке без страницы список лежит
    // в `display: none`. Строки держат отметки и текущую серию, и
    // пересоздавать двести строк при каждом входе на страницу незачем.
    view! {
        <div
            class="release-episodes"
            class:release-episodes--page=move || paged.get()
            hidden=move || !shown.get()
        >
            <span class="release-backdrop" aria-hidden="true">
                <span></span>
            </span>
                {move || match choosing.get() {
                    // Выбор озвучки или источника встаёт на место списка — и
                    // на странице серий, и в колонке от 1360: одна и та же
                    // страница выбора со значками студий вместо мелкой
                    // выпадашки (F2, `docs/ux/DESIGN-FINDINGS.md`).
                    Some(kind) => {
                        view! {
                            <div class="episodes-head" class:episodes-head--page=move || paged.get()>
                                <button
                                    class="btn btn--ghost back-btn episodes-back"
                                    type="button"
                                    data-back-step=""
                                    aria-label="Назад к сериям"
                                    on:click=move |_| close_choice(false)
                                >
                                    // Как у `BackButton` (`shell.rs`): 16 Regular
                                    // под мышью, 24 Light на телефоне — атрибут
                                    // значка и есть видимый размер.
                                    <span class="icon-wide">
                                        <Icon name="arrow-left" size=IconSize::Sm />
                                    </span>
                                    <span class="icon-narrow">
                                        <Icon name="arrow-left" size=IconSize::Lg />
                                    </span>
                                </button>
                                <h2 class="section-title episodes-title">{kind.title()}</h2>
                            </div>
                            <PickPage
                                data=data
                                kind=kind
                                current=Signal::derive(move || selected.get().or_else(|| resume.get()))
                                on_pick=on_pick
                                on_done=Callback::new(move |()| close_choice(true))
                                pending=switching
                            />
                        }
                            .into_any()
                    }
                    None => {
                        view! {
                            <div class="episodes-head" class:episodes-head--page=move || paged.get()>
                                // `data-back-step`: системная «назад» и любая
                                // другая «назад» сперва закрывают страницу
                                // (`nav::press_back_step`). В колонке её нет —
                                // там серии и есть страница релиза.
                                <Show when=move || paged.get()>
                                    <button
                                        class="btn btn--ghost back-btn episodes-back"
                                        type="button"
                                        data-back-step=""
                                        aria-label="Назад к релизу"
                                        on:click=move |_| on_close.run(())
                                    >
                                        <span class="icon-wide">
                                            <Icon name="arrow-left" size=IconSize::Sm />
                                        </span>
                                        <span class="icon-narrow">
                                            <Icon name="arrow-left" size=IconSize::Lg />
                                        </span>
                                    </button>
                                </Show>
                                // На странице под заголовком — в какой озвучке
                                // список: строки выбора уезжают при прокрутке, а
                                // заголовок липнет (у оригинала — подзаголовок
                                // тулбара). В колонке строки выбора и так видны.
                                <div class="episodes-title">
                                    <h2 class="section-title">"Серии"</h2>
                                    <Show when=move || paged.get()>
                                        <p class="episodes-subtitle">{move || data.with(episodes_subtitle)}</p>
                                    </Show>
                                    // В панели — когда вышла последняя серия:
                                    // строки «Серии» с этой подписью там нет.
                                    <Show when=move || {
                                        !paged.get() && data.with(|data| last_episode(data, now())).is_some()
                                    }>
                                        <p class="episodes-subtitle episodes-fresh">
                                            {move || data.with(|data| last_episode(data, now())).unwrap_or_default()}
                                        </p>
                                    </Show>
                                </div>
                                <Workers data=data />
                                {menu()}
                            </div>
                            // Обёртка держит место под строку «Источник» в
                            // колонке: она есть не у каждой озвучки (F1).
                            <div class="episodes-settings-slot">
                                <div class="episodes-settings">
                                    <PickRows data=data on_open=open_choice pending=switching />
                                </div>
                            </div>
                            <Show when=move || { paged.get() && episodes.with(|value| value.len()) >= MANY_EPISODES }>
                                <form
                                    class="episodes-jump"
                                    on:submit=move |event| {
                                        event.prevent_default();
                                        go_to();
                                    }
                                >
                                    <input
                                        class="input"
                                        type="number"
                                        inputmode="numeric"
                                        enterkeyhint="go"
                                        min="1"
                                        placeholder="Номер серии"
                                        aria-label="Перейти к серии по номеру"
                                        prop:value=move || jump.get()
                                        on:input=move |event| jump.set(event_target_value(&event))
                                    />
                                    <button class="btn btn--secondary" type="submit">
                                        "Перейти"
                                    </button>
                                </form>
                            </Show>
                        }
                            .into_any()
                    }
                }}

                // «Нет серий» — только когда озвучки есть, а в выбранной пусто.
                // Анонс, «источников нет» и ошибку уже называет главная кнопка
                // (`Action::Nothing`): второй, другой ответ на том же экране
                // спорил бы с ней.
                <Show when=move || {
                    episodes.with(|value| value.is_empty()) && !loading.get() && !data.with(|data| data.voiceovers.is_empty())
                        && choosing.with(|value| value.is_none())
                }>
                    <p class="muted">"Серий в этой озвучке нет."</p>
                </Show>

                // Заготовка строк — и при смене озвучки, и при первой
                // загрузке: колонка «Серии» не стоит пустой под заголовком.
                <Show when=move || {
                    (switching.with(|value| value.is_some()) || (loading.get() && episodes.with(Vec::is_empty)))
                        && choosing.with(|value| value.is_none())
                }>
                    // Первая загрузка: над списком будет строка «Озвучка» —
                    // её место держит заготовка той же плашки, иначе первая
                    // серия уезжала вниз на высоту строки. При смене
                    // озвучки настоящая строка уже стоит.
                    <Show when=move || switching.with(|value| value.is_none())>
                        <div class="episodes-settings" aria-hidden="true">
                            <div class="pick-row pick-row--skeleton">
                                <span class="pick-icon">
                                    <span class="skeleton pick-skeleton-icon"></span>
                                </span>
                                <span class="skeleton pick-skeleton-label"></span>
                            </div>
                        </div>
                    </Show>
                    // `role="status"`: у блока без роли читалка не произносит
                    // ни `aria-label`, ни `aria-busy`.
                    <div
                        class="episode-list episode-list--loading"
                        role="status"
                        aria-busy="true"
                        aria-label="Загружаем серии"
                    >
                        // В колонке — столько строк, сколько покажет окно
                        // списка; строка — одна надпись «N серия».
                        {move || {
                            (0..if paged.get() { 8 } else { COLUMN_ROWS })
                                .map(|_| view! {
                                    <div class="episode episode--skeleton" aria-hidden="true">
                                        <span class="skeleton episode-skeleton-name"></span>
                                    </div>
                                })
                                .collect_view()
                        }}
                    </div>
                </Show>

                {list}

                // Кусок колонки → весь список на месте (раскрытие без
                // анимации высоты, как «Все сведения»).
                <Show when=move || windowed.get() && choosing.with(|value| value.is_none()) && switching.with(|value| value.is_none())>
                    <button
                        class="btn btn--ghost release-episodes-more"
                        type="button"
                        on:click=move |_| expanded.set(true)
                    >
                        {move || format!("Показать все серии ({})", episodes.with(Vec::len))}
                    </button>
                </Show>
        </div>
    }
}

/// Имя выбранной озвучки — запись очереди хранит его, чтобы «Загрузки»
/// называли озвучку и без сети.
fn voiceover_name(loaded: &ReleaseScreenData) -> Option<String> {
    loaded
        .voiceovers
        .iter()
        .find(|voiceover| Some(voiceover.id) == loaded.voiceover_id)
        .map(|voiceover| voiceover.name.clone())
}

/// Имя выбранного источника («Kodik»): ядро добавляет его к каталогу
/// загрузок, когда у озвучки качают из двух источников.
fn source_name(loaded: &ReleaseScreenData) -> Option<String> {
    loaded
        .sources
        .iter()
        .find(|source| Some(source.id) == loaded.source_id)
        .map(|source| source.name.clone())
}

/// Подзаголовок страницы серий: «AniLiberty, Kodik».
fn episodes_subtitle(loaded: &ReleaseScreenData) -> String {
    let voiceover = loaded
        .voiceovers
        .iter()
        .find(|voiceover| Some(voiceover.id) == loaded.voiceover_id)
        .map(|voiceover| voiceover.name.clone());
    let source = loaded
        .sources
        .iter()
        .find(|source| Some(source.id) == loaded.source_id)
        .map(|source| source.name.clone());
    [voiceover, source]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// Прокручивает экран так, чтобы строка встала на треть высоты от верха:
/// под липкой шапкой страницы и с запасом строк над ней.
fn scroll_row_into_view(screen: &web_sys::HtmlElement, row: &web_sys::Element) {
    let top = row.get_bounding_client_rect().top() - screen.get_bounding_client_rect().top();
    let offset = top - f64::from(screen.client_height()) / 3.0;
    screen.set_scroll_top(screen.scroll_top() + offset as i32);
}

/// Колонка серий (от 1360): её верх — под шапку экрана с отступом. Выбор
/// озвучки встаёт на место списка, и без подводки человек, нажавший строку
/// озвучки под главной кнопкой, его бы не увидел.
fn show_episodes_column(screen: &web_sys::HtmlElement) {
    let Ok(Some(column)) = screen.query_selector(".release-body > .release-episodes") else {
        return;
    };
    let top = column.get_bounding_client_rect().top() - screen.get_bounding_client_rect().top();
    if !(0.0..f64::from(screen.client_height()) / 2.0).contains(&top) {
        screen.set_scroll_top(screen.scroll_top() + top as i32 - 16);
    }
}

/// Страница серий открылась — к текущей серии, иначе к той, на которой
/// человек остановился. Без них — в начало.
fn show_current_episode() {
    let Some(screen) = crate::nav::active_screen() else {
        return;
    };
    screen.set_scroll_top(0);
    let row = screen
        .query_selector(".episode--current .episode-open")
        .ok()
        .flatten()
        .or_else(|| {
            screen
                .query_selector(".episode--resume .episode-open")
                .ok()
                .flatten()
        });
    match row {
        Some(row) => {
            scroll_row_into_view(&screen, &row);
            if let Ok(row) = row.dyn_into::<web_sys::HtmlElement>() {
                crate::nav::follow_focus(&row);
            }
        }
        None => {
            if let Ok(Some(back)) = screen.query_selector(".episodes-back")
                && let Ok(back) = back.dyn_into::<web_sys::HtmlElement>()
            {
                crate::nav::follow_focus(&back);
            }
        }
    }
}

/// «Смотреть» в герое релиза при одной колонке: открывает страницу серий.
#[component]
fn EpisodesEntry(data: RwSignal<ReleaseScreenData>, on_open: Callback<()>) -> impl IntoView {
    view! {
        <Show when=move || {
            data.with(|loaded| !loaded.voiceovers.is_empty() || !loaded.episodes.is_empty())
        }>
            // Одно слово: озвучку и серию выбирают дальше, на странице серий,
            // и подпись «5 серий, AniStar» на кнопке говорила о том, что ещё
            // не выбрано (телефон, 2026-11-08).
            <button
                class="btn btn--primary btn--lg release-episodes-entry"
                type="button"
                on:click=move |_| on_open.run(())
            >
                <Icon name="play" size=IconSize::Md filled=true />
                <span class="release-episodes-entry-title">"Смотреть"</span>
            </button>
        </Show>
    }
}

/// «Над релизом работали»: имена из выбранной озвучки.
///
/// Кнопка есть только там, где есть имена: у большинства озвучек поле пустое,
/// и значок, открывающий пустой диалог, врёт о наличии сведений.
#[component]
fn Workers(data: RwSignal<ReleaseScreenData>) -> impl IntoView {
    let node = NodeRef::<leptos::html::Dialog>::new();
    let text = Signal::derive(move || {
        let loaded = data.read();
        loaded
            .voiceovers
            .iter()
            .find(|voiceover| Some(voiceover.id) == loaded.voiceover_id)
            .and_then(|voiceover| voiceover.workers.clone())
            .map(|workers| workers.trim().to_string())
            .filter(|workers| !workers.is_empty())
    });

    let close = move || {
        if let Some(Some(dialog)) = node.try_get_untracked() {
            dialog.close();
        }
    };
    let active = is_active();
    Effect::new(move |_| {
        if !active.get() {
            close();
        }
    });

    view! {
        <Show when=move || text.with(|value| value.is_some())>
            <button
                class="btn btn--ghost episodes-workers"
                type="button"
                aria-label="Над релизом работали"
                title="Над релизом работали"
                on:click=move |_| {
                    if let Some(Some(dialog)) = node.try_get_untracked() {
                        let _ = dialog.show_modal();
                    }
                }
            >
                <Icon name="users" size=IconSize::Sm />
            </button>
            <dialog class="dialog release-workers" node_ref=node>
                <h2 class="dialog-title">"Над релизом работали"</h2>
                <p class="dialog-body">{move || text.get().unwrap_or_default()}</p>
                <div class="dialog-actions">
                    <button class="btn btn--secondary" type="button" on:click=move |_| close()>
                        "Закрыть"
                    </button>
                </div>
            </dialog>
        </Show>
    }
}

/// Меню действий за одним значком.
///
/// Тот же `popover`, что у `PickMenu`, но кнопка — значок без подписи и без
/// каретки: «⋯» и стрелка рядом означают одно и то же, и два указателя на
/// одно меню читаются как два меню. В строке серии это ещё и вопрос места —
/// пилюля с кареткой занимала 110 px при высоте строки в 44.
#[component]
pub(crate) fn ActionMenu(
    /// Доступное имя кнопки: у значка подписи нет, и без него меню немое.
    #[prop(into)]
    label: String,
    #[prop(into)] items: Signal<Vec<MenuItem>>,
    on_pick: Callback<String>,
    #[prop(into)] anchor: String,
    /// Класс кнопки: строке серии нужен свой размер.
    #[prop(default = "btn btn--ghost")]
    class: &'static str,
    /// Размер значка «⋮»: 24 в шапке релиза и панели серий (цель 48), 16 —
    /// в строке серии.
    #[prop(optional)]
    icon: IconSize,
) -> impl IntoView {
    let unique = next_pick_id();
    let popover_id = format!("acts-{anchor}-{unique}");
    let anchor_style = format!("anchor-name: --acts-{anchor}-{unique}");
    let menu_style = format!("position-anchor: --acts-{anchor}-{unique}");
    let close_id = popover_id.clone();
    let marker = anchor.clone();
    let name = label.clone();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let sheet = NodeRef::<leptos::html::Div>::new();

    view! {
        <button
            class=class
            type="button"
            node_ref=trigger
            style=anchor_style
            popovertarget=popover_id.clone()
            aria-haspopup="menu"
            aria-label=name.clone()
            title=name
        >
            <Icon name="dots-three" size=icon />
        </button>
        <div
            class="menu"
            role="menu"
            popover="auto"
            id=popover_id
            data-menu=marker
            node_ref=sheet
            style=menu_style
            on:toggle=move |_| {
                if css_anchoring() {
                    return;
                }
                let (Some(menu), Some(button)) = (sheet.get_untracked(), trigger.get_untracked())
                else {
                    return;
                };
                queue_microtask(move || put_under(&menu, &button));
            }
        >
            <For
                each=move || items.get()
                key=|item| item.id.clone()
                children=move |item| {
                    let id = item.id.clone();
                    let close = close_id.clone();
                    view! {
                        <button
                            class="menu-item"
                            class:menu-item--danger=item.danger
                            role="menuitem"
                            type="button"
                            on:click=move |_| {
                                on_pick.run(id.clone());
                                close_popover(&close);
                            }
                        >
                            <span class="menu-label">{item.label}</span>
                            {item.hint.map(|hint| view! { <span class="menu-key">{hint}</span> })}
                        </button>
                    }
                }
            />
        </div>
    }
}

/// Пункт выбора озвучки или источника: подпись, числа и бейджи.
#[derive(Clone, PartialEq)]
struct Pick {
    id: i64,
    label: String,
    /// Сколько серий: «24 эп.». Пусто — числа не сообщили.
    episodes: String,
    /// Просмотры. Ноль — не рисуются: у справочника они нулевые.
    views: i64,
    /// Предупреждение второй строкой: «помечен как нерабочий», «до 6 серии».
    warning: Option<String>,
    /// Значок студии (F2): `None` — места под значок нет (источник),
    /// `Some(None)` — заглушка с микрофоном, как у оригинала.
    logo: Option<Option<String>>,
    /// Микро-бейджи: подпись и тон.
    badges: Vec<(String, &'static str)>,
}

/// Номер экземпляра собственных меню релиза.
///
/// Свой счётчик, а не общий с `MenuButton`: тот приватен в `components.rs`.
/// Столкнуться идентификаторы не могут — у них разные приставки.
fn next_pick_id() -> u32 {
    thread_local! {
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    NEXT.with(|next| {
        let value = next.get() + 1;
        next.set(value);
        value
    })
}

/// `CSS.supports` своей привязкой: в `web-sys` пространство имён `CSS` под
/// фичей не отдаётся.
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen::prelude::wasm_bindgen(js_namespace = CSS, js_name = supports)]
    fn pick_css_supports(property: &str, value: &str) -> bool;
}

/// Умеет ли платформа привязывать popover к кнопке средствами CSS.
/// В Android WebView 124 нет ни `anchor-name`, ни `position-area`.
fn css_anchoring() -> bool {
    thread_local! {
        static SUPPORTED: std::cell::OnceCell<bool> = const { std::cell::OnceCell::new() };
    }
    SUPPORTED.with(|cell| {
        *cell.get_or_init(|| {
            pick_css_supports("anchor-name", "--x") && pick_css_supports("position-area", "bottom")
        })
    })
}

/// Ставит меню под кнопкой, не выпуская за края окна.
fn put_under(menu: &web_sys::HtmlElement, button: &web_sys::HtmlElement) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let view_width = window
        .inner_width()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    let view_height = window
        .inner_height()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);

    let near = button.get_bounding_client_rect();
    let box_ = menu.get_bounding_client_rect();
    const GAP: f64 = 4.0;

    let left = near.left().min(view_width - box_.width() - GAP).max(GAP);
    let below = near.bottom() + GAP;
    let top = if below + box_.height() <= view_height - GAP {
        below
    } else {
        (near.top() - box_.height() - GAP).max(GAP)
    };

    let style = menu.style();
    let _ = style.set_property("inset", "auto");
    let _ = style.set_property("left", &format!("{left}px"));
    let _ = style.set_property("top", &format!("{top}px"));
}

/// Закрывает поповер после выбора: платформа закрывает его по клику мимо,
/// но не по выбору пункта.
fn close_popover(id: &str) {
    let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(id))
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let _ = element.hide_popover();
}

/// Плитка «В список» с выбором статуса (DESIGN.md, «Выбор статуса»).
///
/// Шесть значений одного переключателя: «Не смотрю» — такой же статус, как
/// остальные пять, и нулевой по счёту (`ReleaseFragment` оригинала). Все
/// строки — в одной карточке с линиями между ними: цветная точка, название,
/// справа число людей в этом списке; у выбранной — вес 500 и галочка.
/// Радиокнопок нет.
///
/// Один `popover` на обе раскладки: под мышью — меню под плиткой (привязка
/// `anchor-name`, без неё — руками), на телефоне каскад кладёт его шторкой
/// к низу экрана с ручкой, заголовком и крестиком.
#[component]
fn ListTile(
    in_list: RwSignal<Option<String>>,
    /// Сколько людей в каждом списке — в порядке `LISTS`.
    counts: Signal<[i64; 5]>,
    on_pick: Callback<Option<String>>,
) -> impl IntoView {
    let unique = next_pick_id();
    let popover_id = format!("menu-release-list-{unique}");
    let anchor_style = format!("anchor-name: --release-list-{unique}");
    let menu_style = format!("position-anchor: --release-list-{unique}");
    let trigger = NodeRef::<leptos::html::Button>::new();
    let sheet = NodeRef::<leptos::html::Div>::new();
    let current = Signal::derive(move || {
        in_list.get().and_then(|current| {
            LISTS
                .iter()
                .find(|(id, _)| *id == current)
                .map(|(id, label)| (*id, *label))
        })
    });
    let close_id = StoredValue::new(popover_id.clone());

    view! {
        <button
            class="release-tile release-tile--list"
            class:release-tile--in=move || current.with(|value| value.is_some())
            type="button"
            node_ref=trigger
            style=anchor_style
            popovertarget=popover_id.clone()
            aria-haspopup="menu"
            aria-label=move || match current.get() {
                Some((_, label)) => format!("В списке: {label}. Изменить"),
                None => "В список".to_string(),
            }
        >
            <Icon
                name="bookmark-simple"
                filled=Signal::derive(move || current.with(|value| value.is_some()))
                size=IconSize::Tile
            />
            <span class="release-tile-label">
                {move || match current.get() {
                    Some((id, label)) => {
                        view! {
                            <span
                                class=format!("status-dot status-dot--{}", id.replace('_', "-"))
                                aria-hidden="true"
                            ></span>
                            {label}
                        }
                            .into_any()
                    }
                    None => "В список".into_any(),
                }}
            </span>
        </button>
        <div
            class="menu status-menu"
            role="menu"
            aria-label="В список"
            popover="auto"
            id=popover_id
            data-menu="release-list"
            node_ref=sheet
            style=menu_style
            on:toggle=move |_| {
                // Шторку на телефоне к низу ставит каскад; меню — привязка,
                // а где её нет (Android WebView 124) — руками.
                if css_anchoring() || phone_width() {
                    return;
                }
                let (Some(menu), Some(button)) = (sheet.get_untracked(), trigger.get_untracked())
                else {
                    return;
                };
                queue_microtask(move || put_under(&menu, &button));
            }
        >
            <span class="status-menu-handle" aria-hidden="true"></span>
            <div class="status-menu-head">
                <span class="status-menu-title" aria-hidden="true">"В список"</span>
                <button
                    class="status-menu-close"
                    type="button"
                    aria-label="Закрыть"
                    on:click=move |_| close_popover(&close_id.get_value())
                >
                    <Icon name="x" size=IconSize::Lg />
                </button>
            </div>
            <div class="choice-card">
                {std::iter::once((NOT_WATCHING.0, NOT_WATCHING.1, None))
                    .chain(
                        LISTS
                            .iter()
                            .enumerate()
                            .map(|(index, (id, label))| (*id, *label, Some(index))),
                    )
                    .map(|(key, label, index)| {
                        let chosen = Signal::derive(move || {
                            in_list.get().as_deref().unwrap_or(NOT_WATCHING.0) == key
                        });
                        view! {
                            <button
                                class="menu-item choice-row"
                                class:menu-item--chosen=move || chosen.get()
                                role="menuitemradio"
                                aria-checked=move || if chosen.get() { "true" } else { "false" }
                                type="button"
                                on:click=move |_| {
                                    on_pick.run((key != NOT_WATCHING.0).then(|| key.to_string()));
                                    close_popover(&close_id.get_value());
                                }
                            >
                                <span
                                    class=format!("status-dot status-dot--{}", key.replace('_', "-"))
                                    aria-hidden="true"
                                ></span>
                                <span class="menu-label">{label}</span>
                                // Справа — число людей в списке, у выбранной
                                // строки вместо него галочка.
                                {move || {
                                    if chosen.get() {
                                        view! {
                                            <span class="choice-check" aria-hidden="true">
                                                <Icon name="check" size=IconSize::Md />
                                            </span>
                                        }
                                            .into_any()
                                    } else {
                                        index
                                            .map(|index| counts.get()[index])
                                            .filter(|count| *count > 0)
                                            .map(|count| view! {
                                                <span class="choice-count">{grouped(count)}</span>
                                            })
                                            .into_any()
                                    }
                                }}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// С какого числа своих коллекций в шторке появляется поле «Найти среди
/// своих»: шесть строк помещаются без прокрутки, больше — уже искать.
const COLLECTIONS_FIT: usize = 6;

/// Пауза между набором и запросом поиска среди своих коллекций.
const COLLECTION_SEARCH_PAUSE: std::time::Duration = std::time::Duration::from_millis(300);

/// Правка коллекции, сделанная в шторке: номер, название и что стало —
/// релиз лежит в ней (`true`) или убран.
type CollectionEdit = (i64, String, bool);

/// Запоминает правку для тоста с «Отменить». Положил и тут же убрал —
/// правок нет: отменять нечего.
fn record_edit(edits: &mut Vec<CollectionEdit>, id: i64, title: &str, present: bool) {
    match edits.iter().position(|(known, ..)| *known == id) {
        Some(index) if edits[index].2 != present => {
            edits.remove(index);
        }
        Some(_) => {}
        None => edits.push((id, title.to_string(), present)),
    }
}

/// Тост после закрытия шторки: одна правка — с названием коллекции,
/// несколько — числом. `None` — ничего не изменилось.
fn edits_summary(edits: &[CollectionEdit]) -> Option<String> {
    let count = edits.len() as i64;
    match edits {
        [] => None,
        [(_, title, true)] => Some(format!("Добавлено в «{title}»")),
        [(_, title, false)] => Some(format!("Убрано из «{title}»")),
        many if many.iter().all(|(.., present)| *present) => Some(format!(
            "Добавлено в {}",
            counted(count, "коллекцию", "коллекции", "коллекций")
        )),
        many if many.iter().all(|(.., present)| !*present) => Some(format!(
            "Убрано из {}",
            counted(count, "коллекции", "коллекций", "коллекций")
        )),
        _ => Some(format!(
            "Изменено: {}",
            counted(count, "коллекция", "коллекции", "коллекций")
        )),
    }
}

/// Вторая строка коллекции в шторке и можно ли в неё положить релиз.
/// Заполненная (порог от ядра), где релиза ещё нет, — «Заполнена: 100 из
/// 100» и недоступна; где он уже лежит — убрать можно.
fn pick_note(release_count: Option<i64>, has_release: bool, capacity: i64) -> (String, bool) {
    let full = capacity > 0 && release_count.is_some_and(|count| count >= capacity);
    if full && !has_release {
        return (format!("Заполнена: {capacity} из {capacity}"), false);
    }
    let note = release_count
        .map(|count| counted(count, "релиз", "релиза", "релизов"))
        .unwrap_or_default();
    (note, true)
}

/// Почему правка коллекции не прошла — словами для шторки. `None` — прошла.
fn edit_problem(outcome: &str, title: &str, capacity: i64) -> Option<String> {
    match outcome {
        "changed" | "unchanged" => None,
        "full" => Some(format!("«{title}» заполнена: {capacity} из {capacity}")),
        "last_release" => Some("Последний релиз не убрать — удалите коллекцию".to_string()),
        "gone" => Some(format!("Коллекции «{title}» больше нет")),
        _ => Some("Не удалось изменить коллекцию".to_string()),
    }
}

/// Почему коллекция не создалась — словами для формы.
fn create_problem(state: &str) -> &'static str {
    match state {
        "invalid_title" => "Название — от 10 до 60 символов",
        "limit_reached" => "Предел новых коллекций исчерпан — попробуйте позже",
        _ => "Не удалось сохранить коллекцию",
    }
}

/// Плитка «В коллекцию» и выбор своей коллекции (`docs/ux/V11.md`, № 17).
///
/// Тот же `popover`, что у «В список»: под мышью — меню у плитки (360, до
/// 480 в высоту), на телефоне — шторка снизу с ручкой, заголовком и
/// названием релиза. Внутри: поле «Найти среди своих» (когда своих больше,
/// чем помещается), строка «Новая коллекция — с этим релизом» и свои
/// коллекции с миниатюрой и флажком; заполненная приглушена. Флажок
/// меняется сразу и откатывается по отказу; шторка остаётся открытой —
/// релиз можно положить сразу в несколько. Тост «Добавлено в «…»» с
/// «Отменить» выходит, когда шторка закрылась: под её затемнением его не
/// видно.
///
/// Без входа плитка шторку не открывает: сразу «нужен вход» с кнопкой
/// «Войти», как у списков и избранного.
#[component]
fn CollectionTile(release_id: i64, #[prop(into)] title: String) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let account = expect_context::<crate::shell::Account>();
    let proxy = expect_context::<ProxyBase>().0;
    let unique = next_pick_id();
    let popover_id = format!("menu-release-collection-{unique}");
    let anchor_style = format!("anchor-name: --release-collection-{unique}");
    let menu_style = format!("position-anchor: --release-collection-{unique}");
    let trigger = NodeRef::<leptos::html::Button>::new();
    let sheet = NodeRef::<leptos::html::Div>::new();
    let close_id = StoredValue::new(popover_id.clone());
    let target_id = popover_id.clone();

    let rows = RwSignal::new(Vec::<bridge::Collection>::new());
    let capacity = RwSignal::new(0_i64);
    let has_more = RwSignal::new(false);
    let page = StoredValue::new(0_i64);
    let loading = RwSignal::new(false);
    // Пришёл ли хоть один ответ: до него — заготовки строк, а не «пусто».
    let answered = RwSignal::new(false);
    let failure = RwSignal::new(None::<String>);
    let query = RwSignal::new(String::new());
    let searchable = RwSignal::new(false);
    // Что не получилось — строкой в самой шторке: тост под ней не виден.
    let note = RwSignal::new(None::<String>);
    let creating = RwSignal::new(false);
    let new_title = RwSignal::new(String::new());
    let new_private = RwSignal::new(false);
    let saving = RwSignal::new(false);
    // Коллекции, чей запрос ещё идёт: второе нажатие по ним ждёт ответа.
    let busy = RwSignal::new(Vec::<i64>::new());
    let edits = StoredValue::new(Vec::<CollectionEdit>::new());
    let created = StoredValue::new(None::<String>);
    // Состояние трогает только ответ на последний запрос списка.
    let generation = StoredValue::new(0_u32);
    let search_timer = StoredValue::new_local(None::<leptos::leptos_dom::helpers::TimeoutHandle>);

    let load = move |page_no: i64| {
        // Таймер поиска мог пережить экран: тогда хранилища уже нет.
        let Some(mine) = generation.try_update_value(|value| {
            *value += 1;
            *value
        }) else {
            return;
        };
        let asked = query
            .try_get_untracked()
            .map(|text| text.trim().to_string())
            .unwrap_or_default();
        let _ = loading.try_set(true);
        let _ = failure.try_set(None);
        leptos::task::spawn_local(async move {
            let filter = (!asked.is_empty()).then(|| asked.clone());
            let answer = bridge::own_collections_for_release(release_id, filter, page_no).await;
            if generation.try_get_value() != Some(mine) {
                return;
            }
            match answer {
                Ok(own) => {
                    let _ = capacity.try_set(own.capacity);
                    let _ = has_more.try_set(own.page.has_more);
                    let _ = page.try_set_value(page_no);
                    if asked.is_empty()
                        && (own.page.has_more || own.page.content.len() > COLLECTIONS_FIT)
                    {
                        let _ = searchable.try_set(true);
                    }
                    let _ = rows.try_update(|rows| {
                        if page_no == 0 {
                            *rows = own.page.content;
                        } else {
                            for item in own.page.content {
                                if !rows.iter().any(|known| known.id == item.id) {
                                    rows.push(item);
                                }
                            }
                        }
                    });
                    let _ = answered.try_set(true);
                }
                Err(error) => {
                    bridge::log(
                        "warn",
                        &format!(
                            "свои коллекции не загрузились: {} ({})",
                            error.message, error.kind
                        ),
                    );
                    let _ = failure.try_set(Some(error.human()));
                }
            }
            let _ = loading.try_set(false);
        });
    };

    // Ставит флажок коллекции и двигает её число релизов — и при нажатии,
    // и при откате.
    let mark = move |id: i64, present: bool| {
        let _ = rows.try_update(|rows| {
            if let Some(row) = rows.iter_mut().find(|row| row.id == id)
                && (row.has_release == Some(true)) != present
            {
                row.has_release = Some(present);
                row.release_count = row
                    .release_count
                    .map(|count| (count + if present { 1 } else { -1 }).max(0));
            }
        });
    };

    // Шторка закрылась — итог тостом: под её затемнением он был бы не виден.
    // «Отменить» возвращает каждую правку обратным запросом.
    let report = move || {
        if let Some(title) = created.try_update_value(Option::take).flatten() {
            toasts.show(format!("Коллекция «{title}» создана"), None);
        }
        let done = edits.try_update_value(std::mem::take).unwrap_or_default();
        let Some(summary) = edits_summary(&done) else {
            return;
        };
        let undo = Callback::new(move |()| {
            for (id, title, present) in done.clone() {
                leptos::task::spawn_local(async move {
                    match bridge::set_release_in_collection(id, release_id, !present).await {
                        // `Ok` — ещё не успех: коллекция могла заполниться
                        // или исчезнуть, пока тост висел. Исход разбирает
                        // то же правило, что у нажатия в шторке.
                        Ok(update) => {
                            let limit = capacity.try_get_untracked().unwrap_or_default();
                            match edit_problem(&update.outcome, &title, limit) {
                                None => mark(id, !present),
                                Some(problem) => {
                                    if update.outcome == "gone" {
                                        let _ =
                                            rows.try_update(|rows| rows.retain(|row| row.id != id));
                                    }
                                    toasts.show(problem, None);
                                }
                            }
                        }
                        Err(error) => toasts.failure("Не отменилось", &error),
                    }
                });
            }
        });
        toasts.show(summary, Some(undo));
    };
    // Ответ мог прийти уже после закрытия шторки (медленная сеть): тогда
    // закрытие итога не застало, и сказать о нём надо сразу — иначе правка
    // всплыла бы устаревшим тостом при следующем закрытии.
    let report_if_closed = move || {
        let open = sheet
            .try_get_untracked()
            .flatten()
            .is_some_and(|menu| menu.matches(":popover-open").unwrap_or(false));
        if !open {
            report();
        }
    };

    let toggle = move |id: i64| {
        let Some(item) = rows.with_untracked(|rows| rows.iter().find(|row| row.id == id).cloned())
        else {
            return;
        };
        let has = item.has_release == Some(true);
        let want = !has;
        let (_, open) = pick_note(item.release_count, has, capacity.get_untracked());
        if !open || busy.with_untracked(|busy| busy.contains(&id)) {
            return;
        }
        busy.update(|busy| busy.push(id));
        note.set(None);
        mark(id, want);
        leptos::task::spawn_local(async move {
            let answer = bridge::set_release_in_collection(id, release_id, want).await;
            let _ = busy.try_update(|busy| busy.retain(|known| *known != id));
            let limit = capacity.try_get_untracked().unwrap_or_default();
            match answer {
                Ok(update) => match edit_problem(&update.outcome, &item.title, limit) {
                    None => {
                        // Число релизов — как сказал сервер, если сказал.
                        if let Some(count) = update.collection.and_then(|fresh| fresh.release_count)
                        {
                            let _ = rows.try_update(|rows| {
                                if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                    row.release_count = Some(count);
                                }
                            });
                        }
                        if update.outcome == "changed" {
                            let _ = edits.try_update_value(|edits| {
                                record_edit(edits, id, &item.title, want);
                            });
                            report_if_closed();
                        }
                    }
                    Some(problem) => {
                        if update.outcome == "gone" {
                            let _ = rows.try_update(|rows| rows.retain(|row| row.id != id));
                        } else {
                            mark(id, has);
                        }
                        let _ = note.try_set(Some(problem));
                    }
                },
                Err(error) => {
                    bridge::log(
                        "warn",
                        &format!("коллекция не изменена: {} ({})", error.message, error.kind),
                    );
                    mark(id, has);
                    let _ = note.try_set(Some(format!(
                        "Не удалось изменить коллекцию. {}",
                        error.human()
                    )));
                }
            }
        });
    };

    let create = move || {
        if saving.get_untracked() {
            return;
        }
        let wanted = new_title.get_untracked();
        let private = new_private.get_untracked();
        saving.set(true);
        note.set(None);
        leptos::task::spawn_local(async move {
            let answer = bridge::create_collection_with_release(release_id, &wanted, private).await;
            let _ = saving.try_set(false);
            match answer {
                Ok(done) if done.state == "created" => {
                    if let Some(mut collection) = done.collection {
                        collection.has_release = Some(true);
                        collection.release_count = collection.release_count.or(Some(1));
                        let _ = created.try_set_value(Some(collection.title.clone()));
                        let _ = rows.try_update(|rows| {
                            rows.retain(|row| row.id != collection.id);
                            rows.insert(0, collection);
                        });
                    } else {
                        let _ = created.try_set_value(Some(wanted.trim().to_string()));
                    }
                    let _ = answered.try_set(true);
                    let _ = new_title.try_set(String::new());
                    let _ = new_private.try_set(false);
                    let _ = creating.try_set(false);
                    report_if_closed();
                }
                Ok(done) => {
                    let _ = note.try_set(Some(create_problem(&done.state).to_string()));
                }
                Err(error) => {
                    bridge::log(
                        "warn",
                        &format!("коллекция не создана: {} ({})", error.message, error.kind),
                    );
                    let _ = note.try_set(Some(format!(
                        "Не удалось сохранить коллекцию. {}",
                        error.human()
                    )));
                }
            }
        });
    };

    let on_search = move |text: String| {
        query.set(text);
        if let Some(Some(timer)) = search_timer.try_get_value() {
            timer.clear();
        }
        let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || load(0),
            COLLECTION_SEARCH_PAUSE,
        )
        .ok();
        search_timer.set_value(timer);
    };
    on_cleanup(move || {
        if let Some(Some(timer)) = search_timer.try_get_value() {
            timer.clear();
        }
    });

    // Смена входа: чужие коллекции из шторки убираем сами (ADR-011: экран
    // не размонтируется) — следующий вход откроет её со своими.
    expect_context::<Auth>().on_change(move || {
        let _ = rows.try_set(Vec::new());
        let _ = answered.try_set(false);
        let _ = searchable.try_set(false);
    });

    let subtitle = title.clone();
    view! {
        <button
            class="release-tile release-tile--collection"
            type="button"
            node_ref=trigger
            style=anchor_style
            // Без входа у кнопки нет цели: шторка не открывается вовсе.
            popovertarget=move || account.0.get().is_some().then(|| target_id.clone())
            aria-haspopup="dialog"
            aria-label="В коллекцию"
            title="Добавить в свою коллекцию"
            on:click=move |_| {
                if account.0.get_untracked().is_none() {
                    toasts.need_sign_in("Коллекции — после входа в аккаунт");
                }
            }
        >
            <Icon name="stack-plus" size=IconSize::Tile />
            <span class="release-tile-label">"В коллекцию"</span>
        </button>
        <div
            class="menu status-menu collection-menu"
            role="dialog"
            aria-label="В коллекцию"
            popover="auto"
            id=popover_id
            data-menu="release-collection"
            node_ref=sheet
            style=menu_style
            on:toggle=move |_| {
                let Some(menu) = sheet.get_untracked() else {
                    return;
                };
                if !menu.matches(":popover-open").unwrap_or(false) {
                    report();
                    return;
                }
                // Каждое открытие — со свежим списком: коллекции могли
                // измениться на другом экране. Прежние строки стоят, пока
                // едет ответ.
                creating.set(false);
                note.set(None);
                query.set(String::new());
                // Итог прошлого сеанса уже сказан; хвост, если остался,
                // в тост этого сеанса попасть не должен.
                edits.set_value(Vec::new());
                created.set_value(None);
                load(0);
                // Шторку на телефоне к низу ставит каскад; меню — привязка,
                // а где её нет (Android WebView 124) — руками.
                if css_anchoring() || phone_width() {
                    return;
                }
                let Some(button) = trigger.get_untracked() else {
                    return;
                };
                let menu: web_sys::HtmlElement = menu.into();
                let button: web_sys::HtmlElement = button.into();
                queue_microtask(move || put_under(&menu, &button));
            }
        >
            <span class="status-menu-handle" aria-hidden="true"></span>
            <div class="status-menu-head">
                <span class="status-menu-title" aria-hidden="true">"В коллекцию"</span>
                <button
                    class="status-menu-close"
                    type="button"
                    aria-label="Закрыть"
                    on:click=move |_| close_popover(&close_id.get_value())
                >
                    <Icon name="x" size=IconSize::Lg />
                </button>
            </div>
            <p class="collection-menu-release">{subtitle}</p>

            <Show when=move || note.with(|note| note.is_some())>
                <p class="collection-menu-note" role="status">
                    {move || note.get().unwrap_or_default()}
                </p>
            </Show>

            <Show
                when=move || !creating.get()
                fallback=move || view! {
                    // «Новая коллекция»: название и приватность — этого
                    // хватает, чтобы положить релиз; описание и обложку
                    // добавляют потом на странице коллекции.
                    <form
                        class="collection-new"
                        on:submit=move |event| {
                            event.prevent_default();
                            create();
                        }
                    >
                        <p class="collection-new-title">"Новая коллекция"</p>
                        <label class="field">
                            <span class="field-label">"Название"</span>
                            <input
                                class="input"
                                type="text"
                                maxlength="60"
                                enterkeyhint="done"
                                placeholder="Название коллекции"
                                prop:value=move || new_title.get()
                                on:input=move |event| new_title.set(event_target_value(&event))
                            />
                            <span class="collection-new-hint">"От 10 до 60 символов"</span>
                        </label>
                        <label class="switch">
                            <span class="switch-text">
                                <span class="switch-label">"Приватная"</span>
                                <span class="switch-hint">"Другие не смогут открыть коллекцию"</span>
                            </span>
                            <input
                                class="switch-input"
                                type="checkbox"
                                role="switch"
                                prop:checked=move || new_private.get()
                                on:change=move |event| new_private.set(event_target_checked(&event))
                            />
                        </label>
                        <div class="collection-new-actions">
                            <button
                                class="btn btn--ghost"
                                type="button"
                                on:click=move |_| {
                                    note.set(None);
                                    creating.set(false);
                                }
                            >
                                "Отмена"
                            </button>
                            <button
                                class="btn btn--primary"
                                type="submit"
                                disabled=move || {
                                    saving.get() || new_title.with(|title| title.trim().is_empty())
                                }
                            >
                                {move || if saving.get() { "Создаём…" } else { "Создать" }}
                            </button>
                        </div>
                    </form>
                }
            >
                <Show when=move || searchable.get()>
                    <label class="collection-menu-search">
                        <Icon name="magnifying-glass" size=IconSize::Lg />
                        <input
                            class="collection-menu-input"
                            type="search"
                            enterkeyhint="search"
                            placeholder="Найти среди своих"
                            aria-label="Найти среди своих коллекций"
                            prop:value=move || query.get()
                            on:input=move |event| on_search(event_target_value(&event))
                        />
                    </label>
                </Show>
                <div class="collection-menu-list">
                    <button
                        class="collection-pick collection-pick--new"
                        type="button"
                        on:click=move |_| {
                            note.set(None);
                            creating.set(true);
                        }
                    >
                        <span class="collection-pick-thumb collection-pick-thumb--new" aria-hidden="true">
                            <Icon name="plus" size=IconSize::Md />
                        </span>
                        <span class="collection-pick-text">
                            <span class="collection-pick-title">"Новая коллекция"</span>
                            <span class="collection-pick-note">"с этим релизом"</span>
                        </span>
                    </button>
                    // Первый ответ ещё едет — заготовки строк той же формы.
                    <Show when=move || loading.get() && !answered.get()>
                        {(0..3)
                            .map(|_| view! {
                                <div class="collection-pick collection-pick--skeleton" aria-hidden="true">
                                    <span class="skeleton collection-pick-thumb"></span>
                                    <span class="collection-pick-text">
                                        <span class="skeleton collection-pick-skeleton-title"></span>
                                        <span class="skeleton collection-pick-skeleton-note"></span>
                                    </span>
                                </div>
                            })
                            .collect_view()}
                    </Show>
                    <For
                        each=move || rows.get()
                        key=|item| item.id
                        children=move |item| {
                            let id = item.id;
                            // Флажок и число строка читает из списка сама:
                            // с ключом по ним строка пересоздавалась бы на
                            // каждое нажатие и роняла фокус.
                            let state = Memo::new(move |_| {
                                rows.with(|rows| {
                                    rows.iter()
                                        .find(|row| row.id == id)
                                        .map(|row| (row.has_release == Some(true), row.release_count))
                                        .unwrap_or((false, None))
                                })
                            });
                            let said = Memo::new(move |_| {
                                let (has, count) = state.get();
                                pick_note(count, has, capacity.get())
                            });
                            let image = item.image.clone();
                            view! {
                                <button
                                    class="collection-pick"
                                    class:collection-pick--full=move || !said.get().1
                                    type="button"
                                    role="checkbox"
                                    aria-checked=move || if state.get().0 { "true" } else { "false" }
                                    aria-disabled=move || (!said.get().1).then_some("true")
                                    on:click=move |_| toggle(id)
                                >
                                    <span class="collection-pick-thumb">
                                        {move || match (proxy.get(), image.clone()) {
                                            (Some(base), Some(url)) if !url.is_empty() => {
                                                let src = bridge::image(&Some(base), &url, 240);
                                                Some(view! { <FadeImage src=src /> })
                                            }
                                            _ => None,
                                        }}
                                    </span>
                                    <span class="collection-pick-text">
                                        <span class="collection-pick-title">{item.title.clone()}</span>
                                        <span class="collection-pick-note">{move || said.get().0}</span>
                                    </span>
                                    <span
                                        class="collection-pick-box"
                                        class:collection-pick-box--on=move || state.get().0
                                        aria-hidden="true"
                                    >
                                        <Show when=move || state.get().0>
                                            <Icon name="check" size=IconSize::Sm />
                                        </Show>
                                    </span>
                                </button>
                            }
                        }
                    />
                    <Show when=move || failure.with(|failure| failure.is_some())>
                        <div class="collection-menu-state">
                            <p>{move || failure.get().unwrap_or_default()}</p>
                            <button
                                class="btn btn--secondary"
                                type="button"
                                on:click=move |_| load(page.get_value())
                            >
                                "Повторить"
                            </button>
                        </div>
                    </Show>
                    <Show when=move || {
                        answered.get() && !loading.get() && failure.with(|failure| failure.is_none())
                            && rows.with(Vec::is_empty)
                    }>
                        <p class="collection-menu-state">
                            {move || {
                                if query.with(|query| query.trim().is_empty()) {
                                    "У вас пока нет коллекций"
                                } else {
                                    "Среди своих такой нет"
                                }
                            }}
                        </p>
                    </Show>
                    <Show when=move || has_more.get() && failure.with(|failure| failure.is_none())>
                        <button
                            class="btn btn--ghost collection-menu-more"
                            type="button"
                            disabled=move || loading.get()
                            on:click=move |_| load(page.get_value() + 1)
                        >
                            {move || if loading.get() { "Загружаем…" } else { "Показать ещё" }}
                        </button>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

/// Телефонная ли ширина окна сейчас — тот же порог, что у каскада.
fn phone_width() -> bool {
    web_sys::window()
        .and_then(|window| window.match_media("(max-width: 719px)").ok().flatten())
        .is_some_and(|list| list.matches())
}

/// Шторка названий: русское и оригинальное, у каждого кнопка копирования.
///
/// Перенесено из `bottom_sheet_title_info` оригинала: длинное название в
/// заголовке обрезается, а копировать его руками из вебвью неудобно.
/// Альтернативных названий у нас в модели нет — их ядро не пробрасывает.
///
/// На `<dialog>`, а не на `popover`: ловушку фокуса, `Escape` и подложку
/// платформа даёт сама, а `id` диалогу не нужен вовсе. Это важнее, чем
/// кажется: экраны не размонтируются (ADR-011), один и тот же экран релиза
/// живёт сразу в нескольких стеках, и общий `id` молча ломал бы привязку
/// (CLAUDE.md).
#[component]
fn Titles(ru: Signal<String>, original: Signal<String>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let node = NodeRef::<leptos::html::Dialog>::new();

    let close = move || {
        if let Some(Some(dialog)) = node.try_get_untracked() {
            dialog.close();
        }
    };

    // Скрытый экран продолжает жить, а модальный диалог делает inert весь
    // документ. Уйти с открытой шторкой — значит запереть приложение в
    // невидимом диалоге, поэтому уход её закрывает (ADR-011).
    let active = is_active();
    Effect::new(move |_| {
        if !active.get() {
            close();
        }
    });

    let copy = Callback::new(move |value: String| {
        leptos::task::spawn_local(async move {
            if copy_to_clipboard(&value).await {
                toasts.show("Скопировано", None);
            } else {
                toasts.show("Буфер обмена недоступен", None);
            }
        });
    });

    view! {
        // Кнопка видна всегда, даже когда оригинального названия нет:
        // копировать русское — тоже повод её открыть.
        <button
            class="btn btn--ghost release-titles-open"
            type="button"
            aria-label="Названия"
            title="Названия"
            on:click=move |_| {
                if let Some(Some(dialog)) = node.try_get_untracked() {
                    let _ = dialog.show_modal();
                }
            }
        >
            <Icon name="info" size=IconSize::Lg />
        </button>
        <dialog class="dialog release-titles" node_ref=node>
            <h2 class="dialog-title">"Названия"</h2>
            <div class="release-titles-list">
                <Show when=move || !ru.get().trim().is_empty()>
                    <TitleRow kind="Название" value=ru on_copy=copy />
                </Show>
                <Show when=move || !original.get().trim().is_empty()>
                    <TitleRow kind="Оригинальное название" value=original on_copy=copy />
                </Show>
            </div>
            <div class="dialog-actions">
                <button class="btn btn--secondary" type="button" on:click=move |_| close()>
                    "Закрыть"
                </button>
            </div>
        </dialog>
    }
}

/// Одно название в шторке: подпись, значение и кнопка копирования.
#[component]
fn TitleRow(kind: &'static str, value: Signal<String>, on_copy: Callback<String>) -> impl IntoView {
    view! {
        <div class="release-titles-row">
            <div class="release-titles-text">
                <span class="release-titles-kind">{kind}</span>
                <p class="release-titles-value">{move || value.get()}</p>
            </div>
            <button
                class="btn btn--ghost release-titles-copy"
                type="button"
                aria-label=format!("Скопировать: {kind}")
                title="Скопировать"
                on:click=move |_| on_copy.run(value.get_untracked())
            >
                <Icon name="copy" size=IconSize::Sm />
            </button>
        </div>
    }
}

/// Кладёт текст в буфер обмена. `true` — легло.
///
/// Через `Reflect`, а не `web_sys::Clipboard`: ради одного вызова в `web-sys`
/// пришлось бы включить две фичи (`Navigator`, `Clipboard`), а сторожить
/// всё равно надо — в незащищённом контексте `navigator.clipboard` просто
/// нет, и типизированная обёртка это не спасает.
pub(crate) async fn copy_to_clipboard(text: &str) -> bool {
    let key = |name: &str| wasm_bindgen::JsValue::from_str(name);
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(navigator) = js_sys::Reflect::get(&window, &key("navigator")) else {
        return false;
    };
    let Ok(clipboard) = js_sys::Reflect::get(&navigator, &key("clipboard")) else {
        return false;
    };
    let Ok(write) = js_sys::Reflect::get(&clipboard, &key("writeText")) else {
        return false;
    };
    let Ok(write) = write.dyn_into::<js_sys::Function>() else {
        return false;
    };
    let Ok(answer) = write.call1(&clipboard, &key(text)) else {
        return false;
    };
    let Ok(promise) = answer.dyn_into::<js_sys::Promise>() else {
        // Обещания нет — значит и отказа не будет: считаем, что легло.
        return true;
    };
    if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
        return true;
    }
    // Разрешение могли не дать: в Android WebView `clipboard.writeText`
    // отказывает молча, если страница не в фокусе или контекст не признан
    // защищённым. Тогда старый путь — он работает синхронно и от контекста
    // не зависит.
    copy_by_command(text)
}

/// Копирование через `document.execCommand('copy')`.
///
/// Способ устаревший, но единственный, который работает там, где
/// `navigator.clipboard` не отдали: асинхронного API в незащищённом контексте
/// нет вовсе, а сказать «буфер обмена недоступен» там, где он доступен, —
/// значит соврать.
///
/// Через `Reflect`, а не `HtmlTextAreaElement`: ради `value` и `select`
/// пришлось бы включать в `web-sys` ещё одну фичу и тянуть её в бандл.
fn copy_by_command(text: &str) -> bool {
    let key = |name: &str| wasm_bindgen::JsValue::from_str(name);
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let (Ok(area), Some(body)) = (document.create_element("textarea"), document.body()) else {
        return false;
    };
    let _ = js_sys::Reflect::set(&area, &key("value"), &key(text));
    // За краем экрана и без прокрутки: копирование не должно дёргать вёрстку.
    let _ = area.set_attribute(
        "style",
        "position:fixed;top:0;left:-9999px;opacity:0;pointer-events:none",
    );
    let _ = area.set_attribute("readonly", "true");
    if body.append_child(&area).is_err() {
        return false;
    }
    let selected = js_sys::Reflect::get(&area, &key("select"))
        .ok()
        .and_then(|select| select.dyn_into::<js_sys::Function>().ok())
        .is_some_and(|select| select.call0(&area).is_ok());
    // `execCommand` живёт на `HtmlDocument`, а это ещё одна фича `web-sys`
    // ради одного вызова — зовём через `Reflect`, как и сам буфер обмена.
    let done = selected
        && js_sys::Reflect::get(&document, &key("execCommand"))
            .ok()
            .and_then(|command| command.dyn_into::<js_sys::Function>().ok())
            .and_then(|command| command.call1(&document, &key("copy")).ok())
            .and_then(|answer| answer.as_bool())
            .unwrap_or(false);
    let _ = body.remove_child(&area);
    done
}

/// Рейтинг: крупная средняя оценка и распределение голосов по пятибалльной
/// шкале — целиком с экрана релиза оригинала (`res/layout/release_rating.xml`).
///
/// Оттуда же правила: распределение показывается только при `vote_count > 50`,
/// иначе честная фраза вместо пустых полос; доля считается от суммы пяти
/// счётчиков, а не от `vote_count` (они расходятся); последняя цифра оценки
/// набрана мельче остальных. Полосы нейтральные, не акцентные — в оригинале
/// `progressTint` в тёмной теме тоже почти белый.
///
/// Голосования у нас пока нет: в ядре нет такой команды, а рисовать звёзды,
/// которые ничего не делают, хуже, чем не рисовать их вовсе.
#[component]
fn Rating(
    data: RwSignal<ReleaseScreenData>,
    card: StoredValue<Release>,
    release_id: i64,
    /// Оценка поставлена или снята на сервере: экран пишет её в свои ответы.
    on_voted: Callback<Option<u8>>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let account = expect_context::<crate::shell::Account>();
    // Своя оценка: из ответа, а дальше оптимистично — отклик обязан быть
    // виден раньше сети, как у списков и избранного.
    //
    // За ответом идём по одному полю, а не по всему `data`: его будит и
    // отметка прогресса от плеера, и «Все серии просмотрены», и ответ из
    // памяти экрана. Эффект на `data` целиком возвращал оптимистичную
    // оценку к значению из старого ответа через несколько секунд после
    // нажатия — звёзды снова нажимались, и второй `vote/add` падал.
    let mine = RwSignal::new(None::<u8>);
    let answered = Memo::new(move |_| {
        data.with(|data| data.release.as_ref().map(|release| release.your_vote))
    });
    Effect::new(move |_| {
        if let Some(vote) = answered.get() {
            mine.set(vote);
        }
    });
    // Наведение подсвечивает звёзды до курсора: без этого непонятно, куда
    // попадёшь — соседние звёзды разделяют 28 px.
    let hovered = RwSignal::new(None::<u8>);
    // Запрос в полёте. Оценка ставится оптимистично, но сеть бывает
    // медленной, и без этого признака между нажатием и ответом непонятно,
    // ушло ли вообще.
    let pending = RwSignal::new(false);
    // После оценки звёзды становятся `disabled`, и фокус с нажатой уходил
    // на `body`: человек с клавиатуры терял место. Переводим его на
    // «Изменить» — следующее, что с оценкой можно сделать.
    let change_button = NodeRef::<leptos::html::Button>::new();

    // Оценку API принимает только когда прежней нет: повторный `vote/add`
    // отвечает `code=5`. Поэтому звёзды нажимаются, лишь пока оценки нет,
    // а «Изменить» сначала снимает прежнюю — так же устроен и оригинал
    // (`layout_no_voted` и `layout_voted` в `release_rating.xml`).
    let rate = move |score: u8| {
        if mine.with_untracked(|value| value.is_some()) {
            return;
        }
        if account.0.get_untracked().is_none() {
            toasts.need_sign_in("Оценки — после входа в аккаунт");
            return;
        }

        mine.set(Some(score));
        hovered.set(None);
        pending.set(true);
        // Микрозадачей: кнопку «Изменить» рисует `Show` по `mine` в том же
        // обновлении, и до его эффектов её ещё нет.
        leptos::task::spawn_local(async move {
            if let Some(button) = change_button.try_get_untracked().flatten() {
                let _ = button.focus();
            }
        });
        leptos::task::spawn_local(async move {
            let done = bridge::vote_release(release_id, score).await;
            let _ = pending.try_set(false);
            match done {
                // Оценка стоит на сервере — и в ответе экрана, и в его
                // памяти: иначе возврат к виденной озвучке показал бы
                // прежнее. `try_run`: с экрана могли уйти.
                Ok(_) => {
                    on_voted.try_run(Some(score));
                }
                Err(error) => {
                    let _ = mine.try_set(None);
                    toasts.failure("Оценка не поставилась", &error);
                }
            }
        });
    };

    let change = move || {
        let before = mine.get_untracked();
        let Some(_) = before else { return };
        mine.set(None);
        pending.set(true);
        leptos::task::spawn_local(async move {
            let done = bridge::delete_release_vote(release_id).await;
            let _ = pending.try_set(false);
            match done {
                Ok(_) => {
                    on_voted.try_run(None);
                }
                Err(error) => {
                    let _ = mine.try_set(before);
                    toasts.failure("Оценка не убралась", &error);
                }
            }
        });
    };

    let votes = Signal::derive(move || {
        data.read()
            .release
            .as_ref()
            .map(|release| {
                [
                    release.vote_1_count,
                    release.vote_2_count,
                    release.vote_3_count,
                    release.vote_4_count,
                    release.vote_5_count,
                ]
            })
            .unwrap_or_default()
    });
    let count = Signal::derive(move || {
        data.read()
            .release
            .as_ref()
            .map(|release| release.vote_count)
            .unwrap_or_default()
    });
    let known = Signal::derive(move || data.with(|data| grade(data, card)) > 0.0);

    view! {
        <Show when=move || known.get()>
            <section class="rating">
                <div class="section-head">
                    <div class="section-head-text">
                        <h3 class="section-title">"Оценки"</h3>
                    </div>
                </div>
                <Show
                    when=move || { count.get() > FEW_VOTES }
                    fallback=move || {
                        view! {
                            <p class="muted">
                                "Недостаточно голосов для отображения рейтинга"
                            </p>
                        }
                    }
                >
                    <div class="rating-body">
                        <div class="rating-score">
                            <span class="rating-grade">
                                {move || grade_text(data.with(|data| grade(data, card)))}
                            </span>
                            <span class="muted">
                                {move || counted(count.get(), "голос", "голоса", "голосов")}
                            </span>
                        </div>
                        <div class="rating-bars">
                            {move || {
                                let counts = votes.get();
                                let total: i64 = counts.iter().sum();
                                (1..=5_usize)
                                    .rev()
                                    .map(|score| {
                                        // Целыми процентами, как в оригинале.
                                        let share = share(counts[score - 1], total) as i64;
                                        view! {
                                            <div class="rating-row">
                                                <span class="rating-label">{score}</span>
                                                <span
                                                    class="meter"
                                                    role="img"
                                                    aria-label=format!("{score}: {share}%")
                                                >
                                                    <span
                                                        class="meter-fill"
                                                        style=format!("width: {share}%")
                                                    ></span>
                                                </span>
                                            </div>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </div>
                    </div>
                </Show>

                // Моя оценка — из того же блока оригинала (`vote_layout`
                // в `release_rating.xml`) с двумя его состояниями: пока
                // оценки нет, звёзды нажимаются; когда есть — показывают
                // её, а «Изменить» рядом сначала её снимает.
                //
                // Состояние несёт форма звезды, а не цвет и не подпись:
                // пустая или залитая. Метрика у обеих одна, поэтому ряд
                // не дёргается ни при наведении, ни при нажатии.
                <div
                    class="vote"
                    class:vote--set=move || mine.with(|value| value.is_some())
                    class:vote--pending=move || pending.get()
                >
                    // Чья оценка, говорит подпись, а не аватар (DESIGN.md,
                    // «Оценка, распределения, диаграмма»; решение
                    // 2026-11-10). Подпись одна: после выбора в ней же
                    // число — «Ваша оценка · 4».
                    //
                    // Три части — ради телефона (`docs/ux/V11.md`, № 3): там
                    // подпись стоит в одной строке со звёздами и всегда
                    // читается «Ваша оценка» — приглашение «Оцените» и число
                    // каскад на телефоне прячет (число показывают сами звёзды).
                    <span class="vote-who">
                        <span class="vote-who-ask" hidden=move || mine.with(|value| value.is_some())>
                            "Оцените"
                        </span>
                        <span class="vote-who-own" hidden=move || mine.with(|value| value.is_none())>
                            "Ваша оценка"
                        </span>
                        <span class="vote-who-score">
                            {move || mine.get().map(|score| format!(" · {score}")).unwrap_or_default()}
                        </span>
                    </span>
                    <span class="vote-note">"Ваша оценка видна в профиле"</span>

                    <div class="vote-mine">
                    <div
                        class="vote-stars"
                        class:vote-stars--set=move || mine.with(|value| value.is_some())
                        role="radiogroup"
                        aria-label="Ваша оценка"
                        on:mouseleave=move |_| hovered.set(None)
                    >
                        {(1..=5_u8)
                            .map(|score| {
                                // Наведение показывает будущую оценку, но
                                // только пока её нет. С поставленной звёзды
                                // замирают: подсветка вслед за курсором на
                                // том, что нельзя нажать, — просто рябь.
                                let lit = Signal::derive(move || match mine.get() {
                                    Some(set) => score <= set,
                                    None => score <= hovered.get().unwrap_or(0),
                                });
                                let set = Signal::derive(move || mine.with(|value| value.is_some()));
                                view! {
                                    <button
                                        class="vote-star"
                                        class:vote-star--set=move || set.get()
                                        type="button"
                                        role="radio"
                                        aria-checked=move || {
                                            if mine.get() == Some(score) { "true" } else { "false" }
                                        }
                                        disabled=move || set.get()
                                        aria-label=format!("Оценка {score} из 5")
                                        // Сторожим в самом обработчике, а не
                                        // полагаемся на `disabled`: гасит ли
                                        // он события мыши, зависит от движка.
                                        on:mouseenter=move |_| {
                                            if mine.with_untracked(|value| value.is_none()) {
                                                hovered.set(Some(score));
                                            }
                                        }
                                        on:focus=move |_| {
                                            if mine.with_untracked(|value| value.is_none()) {
                                                hovered.set(Some(score));
                                            }
                                        }
                                        on:blur=move |_| hovered.set(None)
                                        on:click=move |_| rate(score)
                                    >
                                        // Сигналом: `Icon` умеет менять
                                        // рисунок, не пересоздавая узел.
                                        <Icon
                                            name="star"
                                            filled=lit
                                            size=IconSize::Lg
                                        />
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    </div>

                    // Крутилка в своей клетке: место под неё есть всегда,
                    // иначе её появление двигало бы кнопку.
                    <span
                        class="vote-spin"
                        class:vote-spin--on=move || pending.get()
                        role="status"
                        aria-label="Отправляем оценку"
                    ></span>
                    <Show when=move || mine.with(|value| value.is_some())>
                        <button
                            class="btn btn--secondary vote-change"
                            type="button"
                            node_ref=change_button
                            on:click=move |_| change()
                        >
                            "Изменить"
                        </button>
                    </Show>
                </div>
            </section>
        </Show>
    }
}

/// Доля в процентах. Ноль при пустой сумме: делить не на что, а полоса
/// во всю ширину при нуле голосов врёт громче, чем пустая.
fn share(count: i64, total: i64) -> f64 {
    if total <= 0 || count <= 0 {
        return 0.0;
    }
    count as f64 * 100.0 / total as f64
}

/// Средняя оценка крупным числом: один знак после запятой, с округлением и
/// запятой вместо точки — 4.29 → «4,3», 4.662912 → «4,7», 4.0 → «4,0»
/// (`docs/ux/V11.md`, № 3).
///
/// Знак после запятой есть всегда: «4» рядом с «4,3» читалось бы как другая
/// величина, а ширина числа прыгала бы от релиза к релизу. Округляем сами,
/// а не форматом: `{:.1}` округляет к чётному по двоичному представлению,
/// и 4.25 выходило бы то «4,2», то «4,3».
///
/// Оригинал набирает два знака отсечением, а сотую долю — на 70 % размера
/// (`RelativeSizeSpan`). Уменьшенную цифру пробовали и убрали: на нашем
/// кегле она отрывается от числа и читается как приклеившаяся буква —
/// «4.4з»; без неё сотая только шум.
fn grade_text(grade: f64) -> String {
    let tenths = (grade * 10.0).round() / 10.0;
    format!("{tenths:.1}").replace('.', ",")
}

/// «В списках у людей»: доли пяти списков одной полосой и легенда с числами.
///
/// Компонент с экрана релиза оригинала (`res/layout/release_stats.xml`):
/// та же полоса высотой 28 px со скруглением в пилюлю, те же пять тонов,
/// та же легенда «квадратик — название — число».
///
/// Легенда у нас в одну колонку, а не в две: у оригинала под неё вся ширина
/// телефона, у нас боковая колонка в 240 px, и две колонки там пришлось бы
/// сжимать до нечитаемого.
#[component]
fn ListStats(
    data: RwSignal<ReleaseScreenData>,
    /// Сколько людей держат релиз в избранном: число с плитки «В избранное»
    /// переехало сюда (этап 6) и двигается вместе с ней.
    favorites: RwSignal<i64>,
) -> impl IntoView {
    let counts = Signal::derive(move || {
        data.read()
            .release
            .as_ref()
            .map(|release| {
                [
                    release.watching_count,
                    release.plan_count,
                    release.completed_count,
                    release.hold_on_count,
                    release.dropped_count,
                ]
            })
            .unwrap_or_default()
    });
    let total = Signal::derive(move || counts.get().iter().sum::<i64>());

    view! {
        // Блок стоит, пока есть что сказать: списки или избранное. Раньше
        // его целиком прятала нулевая сумма списков — и у релиза, который
        // лежит только в избранном, пропадала строка «В избранном у N».
        <Show when=move || { total.get() > 0 || favorites.get() > 0 }>
            <section class="in-lists">
                <div class="section-head">
                    <div class="section-head-text">
                        <h3 class="section-title">"В списках у людей"</h3>
                    </div>
                    // Итог справа от заголовка — только в группе телефона
                    // (`docs/ux/V11.md`, № 3); на десктопе его прячет каскад.
                    <Show when=move || { total.get() > 0 }>
                        <span class="in-lists-total">{move || grouped(total.get())}</span>
                    </Show>
                </div>
                // Легенда и «В избранном» — одним потоком: на телефоне это
                // пункты одной строки с переносом, на десктопе обёртка
                // прозрачна (`display: contents`).
                <div class="in-lists-body">
                <Show when=move || { total.get() > 0 }>
                <div class="in-lists-bar">
                    {move || {
                        let values = counts.get();
                        let sum = total.get();
                        LISTS
                            .iter()
                            .enumerate()
                            .map(|(index, (id, label))| {
                                let share = share(values[index], sum);
                                view! {
                                    <span
                                        class=format!(
                                            "in-lists-part in-lists-part--{}",
                                            id.replace('_', "-"),
                                        )
                                        style=format!("width: {share:.4}%")
                                        title=format!("{label}: {}", grouped(values[index]))
                                    ></span>
                                }
                            })
                            .collect_view()
                    }}
                </div>
                // Порядок легенды не как у полосы: две колонки по два
                // списка, а «Просмотрено» — во всю ширину под ними. Так же
                // расставлено в оригинале, и так вдвое ниже: столбиком
                // из пяти строк легенда была выше самой полосы втрое.
                <dl class="legend">
                    {move || {
                        let values = counts.get();
                        LEGEND
                            .iter()
                            .map(|index| {
                                let (id, label) = LISTS[*index];
                                view! {
                                    <div class="legend-row">
                                        <span
                                            class=format!(
                                                "legend-dot legend-dot--{}",
                                                id.replace('_', "-"),
                                            )
                                            aria-hidden="true"
                                        ></span>
                                        <dt class="legend-name">{label}</dt>
                                        <dd class="legend-count">{grouped(values[*index])}</dd>
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </dl>
                </Show>
                <Show when=move || { favorites.get() > 0 }>
                    <p class="in-lists-favorites">
                        <Icon name="heart" filled=true size=IconSize::Sm />
                        <span>
                            "В избранном"
                            // «у» — только в отдельной строке десктопа; в
                            // легенде телефона пункт читается «В избранном N».
                            <span class="in-lists-favorites-at">" у"</span>
                            " "
                            <span class="in-lists-favorites-count">
                                {move || grouped(favorites.get())}
                            </span>
                        </span>
                    </p>
                </Show>
                </div>
            </section>
        </Show>
    }
}

/// Строка серии: номер, название, отметка, действия.
#[component]
fn EpisodeRow(
    episode: Episode,
    marks: Signal<Vec<EpisodeMark>>,
    selected: RwSignal<Option<i32>>,
    /// Серия, на которой остановились (`resume_from`): к ней прокручивается
    /// страница серий на телефоне.
    #[prop(into)]
    resume: Signal<Option<i32>>,
    /// Источник и озвучка показанного списка.
    ids: Memo<(Option<i64>, Option<i64>)>,
    data: RwSignal<ReleaseScreenData>,
    release_id: i64,
    on_play: Callback<i32>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let position = episode.position;
    let name = episode_title(position, &episode.name.clone().unwrap_or_default());
    let url = episode.url.clone();
    // Филлер и качество — те же микро-бейджи, что в `item_episode`
    // оригинала: серию выбирают по ним, а не по названию.
    let filler = episode.is_filler;
    let quality = episode.quality.clone();

    // Запомнена: на отметку прогресса перерисовывается одна строка, а не
    // все, и список отметок ради неё не клонируется.
    let mark = Memo::new(move |_| {
        marks.with(|marks| marks.iter().find(|mark| mark.position == position).copied())
    });

    let download_now = move || {
        let loaded = data.get_untracked();
        let (Some(source), Some(voiceover)) = (loaded.source_id, loaded.voiceover_id) else {
            return;
        };
        let Some(url) = url.clone() else {
            toasts.show(
                "У этой серии пока нет видео — попробуйте другую озвучку",
                None,
            );
            return;
        };
        let voiceover_name = voiceover_name(&loaded);
        let source_name = source_name(&loaded);
        let title = loaded
            .release
            .map(|release| release.title())
            .unwrap_or_default();
        leptos::task::spawn_local(async move {
            match bridge::enqueue_download(
                release_id,
                voiceover,
                source,
                position,
                title,
                url,
                voiceover_name,
                source_name,
            )
            .await
            {
                Ok(_) => toasts.show(format!("{position} серия в очереди загрузок"), None),
                Err(error) => toasts.failure("Не встало в очередь", &error),
            }
        });
    };

    let download = Callback::new(move |()| download_now());
    // Что с этой серией на диске — из общей очереди приложения: «скачана»
    // должно быть видно там, где серию выбирают, а не только в «Загрузках».
    let queue = use_context::<crate::downloads::Queue>().map(|queue| queue.0);
    let local = Memo::new(move |_| {
        let queue = queue?;
        let (source, voiceover) = ids.get();
        queue.with(|entries| {
            // Вид, включая «на паузе» (`docs/ux/V11.md`, № 7), называет
            // общее правило очереди — то же, что у строки «Загрузок».
            crate::downloads::episode_state(entries, release_id, source, voiceover, position)
        })
    });
    let local_kind = Memo::new(move |_| local.get().map(|(kind, _, id)| (kind, id)));
    let local_share = Memo::new(move |_| local.get().map_or(0, |(_, share, _)| share));
    // Касание кнопки-значка: что делать, решает `download_badge`.
    let act = move |tap: Tap, id: u64| {
        if tap == Tap::Open {
            expect_context::<crate::nav::Nav>().select(crate::nav::Tab::Downloads);
            return;
        }
        leptos::task::spawn_local(async move {
            let (done, failed) = match tap {
                Tap::Pause => (bridge::pause_download(id).await, "Не приостановилось"),
                Tap::Resume => (bridge::resume_download(id).await, "Не продолжилось"),
                _ => (bridge::retry_download(id).await, "Не повторилось"),
            };
            if let Err(error) = done {
                toasts.failure(failed, &error);
            }
        });
    };

    view! {
        <div
            class="episode"
            class:episode--current=move || selected.get() == Some(position)
            class:episode--resume=move || resume.get() == Some(position)
            class:episode--watched=move || mark.get().is_some_and(|mark| mark.finished)
            data-anchor=format!("episode-{position}")
        >
            // «1 серия» — как «Серия 1» у `item_episode` оригинала: голая
            // цифра в строке во всю ширину читалась как пустая строка (три
            // ревью снимков телефона, 2026-11-08). Второй строкой — своё имя
            // серии, если оно есть, или сколько просмотрено. Номер — своим
            // элементом: по нему строку находят и самопроверка, и озвучка.
            <button
                class="episode-open"
                type="button"
                aria-label=episode_label(position, &name)
                aria-current=move || (selected.get() == Some(position)).then_some("true")
                on:click=move |_| on_play.run(position)
            >
                <span class="episode-text">
                    // «N серия» и под ней, второй строкой и приглушённо, —
                    // докуда досмотрено: «осталось 12 мин», «просмотрена»
                    // (`docs/ux/V11.md`, № 8). У правого края подпись
                    // спорила за место со значком загрузки.
                    <span class="episode-main">
                        <span class="episode-title">
                            // Текущая серия — плашка на `accent-surface` и вес
                            // 500 (DESIGN.md версии 2, «Серии»); значка «▶» перед
                            // номером больше нет.
                            <span class="episode-number">{position}</span>
                            " серия"
                        </span>
                        <span class="episode-mark">
                            {move || match mark.get() {
                                Some(mark) if mark.finished => {
                                    view! { <span class="episode-seen">"просмотрена"</span> }.into_any()
                                }
                                Some(mark) if mark.percent > 0 => {
                                    view! { <span class="episode-left">{left_text(&mark)}</span> }.into_any()
                                }
                                _ => ().into_any(),
                            }}
                        </span>
                    </span>
                    <span class="episode-name" title=name.clone()>
                        {(name != EPISODE_FALLBACK).then(|| name.clone())}
                    </span>
                </span>
                <span class="episode-badges">
                    {filler.then(|| view! { <Micro label="Филлер" tone="mute" /> })}
                    {quality
                        .clone()
                        .map(|quality| {
                            view! { <Micro label=quality_badge(&quality) tone="quality" /> }
                        })}
                </span>
            </button>
            // Докуда досмотрено — полосой по низу строки: слова «осталось
            // 11 мин» не говорят, середина это или конец, а «просмотрена»
            // терялась среди строк (владелец, 2026-12-05). Досмотренная —
            // полная приглушённая, начатая — доля акцентом на дорожке.
            {move || {
                mark.get()
                    .filter(|mark| mark.finished || mark.percent > 0)
                    .map(|mark| {
                        let share = if mark.finished { 100 } else { mark.percent.min(100) };
                        view! {
                            <span
                                class="episode-progress"
                                class:episode-progress--done=mark.finished
                                aria-hidden="true"
                                style=format!("--progress: {share}%")
                            ></span>
                        }
                    })
            }}
            // Справа — одна кнопка-значок загрузки (`docs/ux/V11.md`, № 8):
            // нет на устройстве — «Скачать»; в очереди — часы; качается —
            // кольцо с долей (касание — пауза); на паузе — кольцо
            // «продолжить»; скачана — галочка в круге цветом текста строки,
            // не зелёным; сбой — значок ошибки, касание повторяет. Меню «⋯»
            // у строки больше нет. «Скачать» под мышью по-прежнему
            // проявляется наведением и фокусом строки (двадцать одинаковых
            // значков подряд — шум, ADR-018); состояние серии с загрузкой
            // видно и в покое: это сведение о серии. Слова («Скачана»,
            // «37 %») — в подсказке и для чтения с экрана.
            // Кнопка пересоздаётся только при смене состояния: доля идёт
            // своей привязкой, иначе каждый процент ронял бы с неё фокус.
            {move || local_kind.get().map(|(kind, id)| {
                let badge = download_badge(kind, 0, position);
                let tap = badge.tap;
                view! {
                    <button
                        class="episode-state"
                        type="button"
                        data-local=kind
                        aria-label=move || download_badge(kind, local_share.get(), position).label
                        title=move || download_badge(kind, local_share.get(), position).hint
                        on:click=move |_| act(tap, id)
                    >
                        {match badge.glyph {
                            Glyph::Icon(icon) => view! {
                                <Icon name=icon size=IconSize::Lg filled=badge.filled />
                            }
                                .into_any(),
                            Glyph::Ring { paused, .. } => view! {
                                <DownloadRing share=local_share paused=paused />
                            }
                                .into_any(),
                        }}
                    </button>
                }
            })}
            <Show when=move || local.with(|value| value.is_none())>
                <button
                    class="episode-download"
                    type="button"
                    aria-label=format!("Скачать {position} серию")
                    title="Скачать"
                    on:click=move |_| download.run(())
                >
                    <Icon name="download-simple" size=IconSize::Lg />
                </button>
            </Show>
        </div>
    }
}

/// Что делает касание кнопки-значка загрузки в строке серии.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tap {
    /// Открыть «Загрузки»: в очереди и скачана.
    Open,
    Pause,
    Resume,
    Retry,
}

/// Что нарисовано в кнопке-значке.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Glyph {
    Icon(&'static str),
    /// Кольцо с долей; внутри — «пауза» у идущей и «▶» у приостановленной.
    Ring {
        share: u32,
        paused: bool,
    },
}

/// Кнопка-значок загрузки: рисунок, действие и слова для подсказки.
#[derive(Clone, PartialEq, Debug)]
struct DownloadBadge {
    glyph: Glyph,
    filled: bool,
    tap: Tap,
    /// Для чтения с экрана: состояние и что сделает нажатие.
    label: String,
    /// Подсказка под мышью: то слово, что раньше стояло рядом со значком.
    hint: String,
}

/// Состояние серии на диске → кнопка-значок (`docs/ux/V11.md`, № 8,
/// «Справка: что показывает кнопка-значок»).
fn download_badge(kind: &str, share: u32, position: i32) -> DownloadBadge {
    let share = share.min(100);
    match kind {
        "done" => DownloadBadge {
            glyph: Glyph::Icon("check-circle"),
            filled: true,
            tap: Tap::Open,
            label: format!("{position} серия скачана. Открыть загрузки"),
            hint: "Скачана".to_string(),
        },
        "running" => DownloadBadge {
            glyph: Glyph::Ring {
                share,
                paused: false,
            },
            filled: false,
            tap: Tap::Pause,
            label: format!("{position} серия загружается, {share}\u{a0}%. Приостановить"),
            hint: format!("{share}\u{a0}% — приостановить"),
        },
        "paused" => DownloadBadge {
            glyph: Glyph::Ring {
                share,
                paused: true,
            },
            filled: false,
            tap: Tap::Resume,
            label: format!("Загрузка {position} серии на паузе, {share}\u{a0}%. Продолжить"),
            hint: format!("На паузе, {share}\u{a0}% — продолжить"),
        },
        "queued" => DownloadBadge {
            glyph: Glyph::Icon("clock"),
            filled: false,
            tap: Tap::Open,
            label: format!("{position} серия в очереди загрузок. Открыть загрузки"),
            hint: "В очереди".to_string(),
        },
        _ => DownloadBadge {
            glyph: Glyph::Icon("warning-circle"),
            filled: false,
            tap: Tap::Retry,
            label: format!("{position} серия не скачалась. Повторить загрузку"),
            hint: "Не скачалась — повторить".to_string(),
        },
    }
}

/// Длина окружности кольца загрузки: радиус 10 в сетке 24.
const RING_LENGTH: f64 = 2.0 * std::f64::consts::PI * 10.0;

/// Штрих кольца для доли: «пройдено, всего».
fn ring_dash(share: u32) -> String {
    let done = RING_LENGTH * f64::from(share.min(100)) / 100.0;
    format!("{done:.1} {RING_LENGTH:.2}")
}

/// Кольцо загрузки 24: дорожка, дуга доли от двенадцати часов и значок
/// действия внутри — «пауза» у идущей загрузки, «▶» у приостановленной.
#[component]
fn DownloadRing(#[prop(into)] share: Signal<u32>, paused: bool) -> impl IntoView {
    view! {
        <svg
            class="episode-ring"
            width="24"
            height="24"
            viewBox="0 0 24 24"
            aria-hidden="true"
            focusable="false"
        >
            <circle class="episode-ring-track" cx="12" cy="12" r="10" fill="none" stroke-width="2.5" />
            <circle
                class="episode-ring-arc"
                cx="12"
                cy="12"
                r="10"
                fill="none"
                stroke="currentColor"
                stroke-width="2.5"
                stroke-linecap="round"
                stroke-dasharray=move || ring_dash(share.get())
                transform="rotate(-90 12 12)"
            />
            {if paused {
                view! { <path d="M10 8.2v7.6l6-3.8z" fill="currentColor" /> }.into_any()
            } else {
                view! {
                    <rect x="9" y="8.5" width="2.2" height="7" rx="0.6" fill="currentColor" />
                    <rect x="12.8" y="8.5" width="2.2" height="7" rx="0.6" fill="currentColor" />
                }
                    .into_any()
            }}
        </svg>
    }
}

/// Выбор озвучки и источника.
///
/// В строке каждой озвучки — то, по чему её и выбирают: число серий,
/// просмотры, субтитры, качество и «новинка». Признака новизны у API нет:
/// оригинал подсвечивает ту озвучку, чей идентификатор совпал с
/// `episode_last_update.last_episode_type_update_id` релиза (`docs/API.md`),
/// и у источника — то же самое со своим полем.
/// Подписи и пункты выбора озвучки и источника — одни и те же для меню
/// в герое и для страницы выбора внутри страницы серий.
#[derive(Clone, Copy)]
struct PickSets {
    voiceover_label: Signal<String>,
    source_label: Signal<String>,
    voiceovers: Signal<Vec<Pick>>,
    sources: Signal<Vec<Pick>>,
}

/// `current` — серия, которую смотрят (иначе та, где остановились): у озвучек
/// без неё — помета «до N серии» (N2): узнать об этом до выбора, а не тостом
/// после.
fn pick_sets(data: RwSignal<ReleaseScreenData>, current: Signal<Option<i32>>) -> PickSets {
    let voiceover_label = Signal::derive(move || {
        let loaded = data.read();
        loaded
            .voiceovers
            .iter()
            .find(|voiceover| Some(voiceover.id) == loaded.voiceover_id)
            .map(|voiceover| {
                // Фразой, а не через « · » (ревью 2026-10-28, раздел 4);
                // слово «Озвучка» уже стоит подписью перед значением.
                if voiceover.episodes_count > 0 {
                    format!("{}, {} эп.", voiceover.name, voiceover.episodes_count)
                } else {
                    voiceover.name.clone()
                }
            })
            .unwrap_or_else(|| "не выбрана".into())
    });
    let source_label = Signal::derive(move || {
        let loaded = data.read();
        loaded
            .sources
            .iter()
            .find(|source| Some(source.id) == loaded.source_id)
            .map(|source| source.name.clone())
            .unwrap_or_else(|| "не выбран".into())
    });

    // Пара «свежая озвучка, свежий источник» — оттуда же, откуда дата
    // последней серии. Ноль значит «не сообщили», и бейджа тогда нет.
    let fresh = Signal::derive(move || {
        data.read()
            .release
            .as_ref()
            .and_then(|release| release.episode_last_update.as_ref())
            .map(|update| {
                (
                    update.last_episode_type_update_id,
                    update.last_episode_source_update_id,
                )
            })
            .unwrap_or((0, 0))
    });

    let voiceovers = Signal::derive(move || {
        let (new_type, _) = fresh.get();
        let loaded = data.read();
        loaded
            .voiceovers
            .iter()
            .map(|voiceover| {
                let mut badges = Vec::new();
                // «Субтитры | CR» уже говорит о себе названием — бейдж рядом
                // повторял то же слово (кросс-ревью 2026-11-08).
                if voiceover.is_sub && !voiceover.name.to_lowercase().contains("субтитр") {
                    badges.push(("Субтитры".to_string(), "mute"));
                }
                if let Some(quality) = voiceover.quality.as_deref() {
                    badges.push((quality_badge(quality), "quality"));
                }
                if new_type > 0 && voiceover.id == new_type {
                    badges.push(("Новинка".to_string(), "new"));
                }
                let short = current.get().filter(|position| {
                    voiceover.episodes_count > 0 && voiceover.episodes_count < *position
                });
                Pick {
                    id: voiceover.id,
                    label: voiceover.name.clone(),
                    episodes: if voiceover.episodes_count > 0 {
                        format!("{} эп.", voiceover.episodes_count)
                    } else {
                        String::new()
                    },
                    views: voiceover.view_count,
                    warning: short.map(|_| format!("до {} серии", voiceover.episodes_count)),
                    logo: Some(voiceover.icon.clone().filter(|icon| !icon.is_empty())),
                    badges,
                }
            })
            .collect::<Vec<_>>()
    });

    let sources = Signal::derive(move || {
        let (_, new_source) = fresh.get();
        let loaded = data.read();
        loaded
            .sources
            .iter()
            .map(|source| {
                let mut badges = Vec::new();
                if let Some(quality) = source.quality.as_deref() {
                    badges.push((quality_badge(quality), "quality"));
                }
                if new_source > 0 && source.id == new_source {
                    badges.push(("Новинка".to_string(), "new"));
                }
                Pick {
                    id: source.id,
                    label: source.name.clone(),
                    episodes: if source.episodes_count > 0 {
                        format!("{} эп.", source.episodes_count)
                    } else {
                        String::new()
                    },
                    views: 0,
                    // Нерабочность, записанная в названии, — не повод прятать
                    // источник, но повод предупредить.
                    warning: source
                        .name
                        .to_lowercase()
                        .contains("не работает")
                        .then(|| "помечен как нерабочий".to_string()),
                    logo: None,
                    badges,
                }
            })
            .collect::<Vec<_>>()
    });

    PickSets {
        voiceover_label,
        source_label,
        voiceovers,
        sources,
    }
}

/// Что выбирают на странице выбора внутри страницы серий.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PickKind {
    Voiceover,
    Source,
}

impl PickKind {
    fn title(self) -> &'static str {
        match self {
            Self::Voiceover => "Озвучка",
            Self::Source => "Источник",
        }
    }
}

/// Строки «Озвучка ›» и «Источник ›» на странице серий. Каждая ведёт на
/// страницу выбора во всю ширину (`PickPage`), а не в меню: из строки во
/// всю ширину выезжало узкое меню (замечание пользователя, 2026-11-08), а
/// длинное название озвучки в нём переносилось.
#[component]
fn PickRows(
    data: RwSignal<ReleaseScreenData>,
    on_open: Callback<PickKind>,
    /// Выбранное, но ещё не загруженное: показать сразу, а не прежнее.
    pending: RwSignal<Option<(PickKind, String)>>,
) -> impl IntoView {
    let sets = pick_sets(data, Signal::derive(|| None));
    let row = move |kind: PickKind, loaded: Signal<String>| {
        let label = Signal::derive(move || match pending.get() {
            Some((which, label)) if which == kind => label,
            // Сменили озвучку — источник у неё будет свой, прежний не врёт
            // только пока не пришёл ответ.
            Some((PickKind::Voiceover, _)) if kind == PickKind::Source => "…".to_string(),
            _ => loaded.get(),
        });
        view! {
            // Источник — слово устройства системы (Kodik), а не мира
            // человека: строкой поменьше под озвучкой и только когда их
            // несколько (N4).
            <button
                class="pick-row"
                class:pick-row--minor=kind == PickKind::Source
                type="button"
                aria-label=move || format!("{}: {}", kind.title(), label.get())
                data-pick=kind.title()
                on:click=move |_| on_open.run(kind)
            >
                // Плашка строки списка (DESIGN.md версии 2, «Строки списка»):
                // значок 24, название, под ним значение, справа стрелка. В
                // панели серий от 1360 значение встаёт в ту же строку.
                <span class="pick-icon" aria-hidden="true">
                    <Icon
                        name=if kind == PickKind::Voiceover { "microphone" } else { "film-strip" }
                        size=IconSize::Lg
                    />
                </span>
                <span class="pick-kind" aria-hidden="true">{kind.title()}</span>
                <span class="btn-label">{label}</span>
                <span class="pick-go" aria-hidden="true">
                    <Icon name="caret-right" size=IconSize::Lg />
                </span>
            </button>
        }
    };
    view! {
        <Show when=move || !data.with(|data| data.voiceovers.is_empty())>
            {row(PickKind::Voiceover, sets.voiceover_label)}
        </Show>
        <Show when=move || { data.with(|data| data.sources.len() > 1) }>
            {row(PickKind::Source, sets.source_label)}
        </Show>
    }
}

/// Страница выбора озвучки или источника внутри страницы серий: строки
/// во всю ширину с числом серий, просмотрами и бейджами, выбранная — с
/// галочкой справа, как варианты длинных полей фильтра.
#[component]
fn PickPage(
    data: RwSignal<ReleaseScreenData>,
    kind: PickKind,
    /// Серия, которую смотрят: у озвучек без неё — «до N серии» (N2).
    current: Signal<Option<i32>>,
    on_pick: Callback<(i64, Option<i64>)>,
    on_done: Callback<()>,
    /// Сюда — что выбрали, пока не пришёл ответ.
    pending: RwSignal<Option<(PickKind, String)>>,
) -> impl IntoView {
    let sets = pick_sets(data, current);
    let items = match kind {
        PickKind::Voiceover => sets.voiceovers,
        PickKind::Source => sets.sources,
    };
    let selected = Signal::derive(move || {
        data.with(|loaded| match kind {
            PickKind::Voiceover => loaded.voiceover_id,
            PickKind::Source => loaded.source_id,
        })
    });
    let choose = move |id: i64| {
        if selected.get_untracked() != Some(id) {
            let label = items
                .get_untracked()
                .into_iter()
                .find(|item| item.id == id)
                .map(|item| match (kind, item.episodes.is_empty()) {
                    (PickKind::Voiceover, false) => format!("{}, {}", item.label, item.episodes),
                    _ => item.label,
                })
                .unwrap_or_default();
            pending.set(Some((kind, label)));
            match kind {
                // Источник сбрасываем: у другой озвучки он свой.
                PickKind::Voiceover => on_pick.run((id, None)),
                PickKind::Source => {
                    if let Some(voiceover) = data.get_untracked().voiceover_id {
                        on_pick.run((voiceover, Some(id)));
                    }
                }
            }
        }
        on_done.run(());
    };

    view! {
        <div class="pick-options" role="radiogroup" aria-label=kind.title() data-pick-page=kind.title()>
            <For
                each=move || items.get()
                key=|item| item.id
                children=move |item| {
                    let id = item.id;
                    let chosen = Signal::derive(move || selected.get() == Some(id));
                    view! {
                        <button
                            class="pick-option"
                            class:pick-option--on=move || chosen.get()
                            type="button"
                            role="radio"
                            aria-checked=move || if chosen.get() { "true" } else { "false" }
                            on:click=move |_| choose(id)
                        >
                            <PickText item=item />
                            <span class="pick-option-mark" aria-hidden="true">
                                <Show when=move || chosen.get()>
                                    <Icon name="check" size=IconSize::Lg />
                                </Show>
                            </span>
                        </button>
                    }
                }
            />
        </div>
    }
}

/// Текст пункта выбора: название с бейджами, второй строкой — серии,
/// просмотры и предупреждение.
#[component]
fn PickText(item: Pick) -> impl IntoView {
    let views = item.views;
    let episodes = item.episodes.clone();
    let warning = item.warning.clone();
    let second = !episodes.is_empty() || views > 0 || warning.is_some();
    let proxy = expect_context::<bridge::ProxyBase>().0;
    // Значок студии — то, по чему озвучку узнают с первого взгляда (у
    // оригинала — логотипы в списке). Только через прокси (ADR-005).
    let logo = item.logo.clone().map(|icon| {
        view! {
            <span class="pick-logo" aria-hidden="true">
                {match icon {
                    Some(url) => {
                        let src = move || {
                            proxy.get().map(|base| bridge::image(&Some(base), &url, 96))
                        };
                        view! { <img src=src alt="" loading="lazy" decoding="async" /> }.into_any()
                    }
                    None => view! { <Icon name="microphone" size=IconSize::Md /> }.into_any(),
                }}
            </span>
        }
    });
    view! {
        {logo}
        <span class="pick-text">
            <span class="pick-line">
                <span class="menu-label">{item.label}</span>
                {item
                    .badges
                    .into_iter()
                    .map(|(text, tone)| view! { <Micro label=text tone=tone /> })
                    .collect_view()}
            </span>
            {second
                .then(|| {
                    view! {
                        <span class="pick-note">
                            {(!episodes.is_empty())
                                .then(|| {
                                    view! { <span class="pick-episodes">{episodes.clone()}</span> }
                                })}
                            {(views > 0)
                                .then(|| {
                                    view! {
                                        <span class="pick-views">
                                            {counted(views, "просмотр", "просмотра", "просмотров")}
                                        </span>
                                    }
                                })}
                            {warning.map(|warning| view! { <span class="pick-warn">{warning}</span> })}
                        </span>
                    }
                })}
        </span>
    }
}

/// Оценка: из полного ответа, а пока его нет — из карточки каталога.
fn grade(data: &ReleaseScreenData, card: StoredValue<Release>) -> f64 {
    data.release
        .as_ref()
        .map(|release| release.grade)
        .unwrap_or_else(|| card.with_value(|card| card.grade))
}

fn original(data: &ReleaseScreenData, card: StoredValue<Release>) -> Option<String> {
    data.release
        .as_ref()
        .and_then(|release| release.title_original.clone())
        .or_else(|| card.with_value(|card| card.title_original.clone()))
        .filter(|title| !title.trim().is_empty())
}

/// Русское название: из полного ответа, а пока его нет — из карточки.
fn title_ru(data: &ReleaseScreenData, card: StoredValue<Release>) -> Option<String> {
    trimmed(
        &data
            .release
            .as_ref()
            .and_then(|release| release.title_ru.clone())
            .or_else(|| card.with_value(|card| card.title_ru.clone())),
    )
}

/// Подпись серии рядом с её номером.
///
/// API кладёт в имя серии тот же номер: у большинства релизов это «1 серия»,
/// и рядом с колонкой номера строка читалась «1 1 серия». Номер из начала
/// имени убираем — он уже напечатан слева, — а остаток показываем как есть.
/// Пустой остаток превращается в «серия»: голое число ничего не называет,
/// а в оригинале строка и читается «Серия 1».
///
/// Число снимается только целиком: у первой серии имя «12 серия» — это не
/// «1» плюс «2 серия», а чужая подпись, и трогать её нельзя.
fn episode_title(position: i32, name: &str) -> String {
    let name = name.trim();
    let rest = match name.strip_prefix(&position.to_string()) {
        Some(rest) if !rest.starts_with(|first: char| first.is_ascii_digit()) => rest
            .trim_start_matches(['.', ')', '-', '\u{2013}', '\u{2014}', ':', ' '])
            .trim(),
        _ => name,
    };
    if rest.is_empty() {
        EPISODE_FALLBACK.to_string()
    } else {
        rest.to_string()
    }
}

/// Слово, которым подписана серия без собственного названия.
const EPISODE_FALLBACK: &str = "серия";

/// Ссылка на релиз, которую не стыдно отправить.
///
/// Веб-адрес оригинала, а не наша схема `anixart://`: скопированное чаще
/// всего уходит в чужой мессенджер, где своя схема не станет ссылкой вовсе.
pub fn release_link(id: i64) -> String {
    format!("https://anixart-app.com/release/{id}")
}

/// Доступное имя строки серии.
///
/// «Серия 1: серия» — это дубль: у большинства релизов собственных названий
/// у серий нет вовсе, и `episode_title` подставляет слово «серия». Вслух оно
/// повторяет то, что уже сказано номером, и на двухстах строках превращает
/// список в двести одинаковых фраз. Имя добавляется только тогда, когда оно
/// действительно что-то называет.
fn episode_label(position: i32, name: &str) -> String {
    if name == EPISODE_FALLBACK {
        format!("Серия {position}")
    } else {
        format!("Серия {position}: {name}")
    }
}

/// Возрастное ограничение подписью: «16+». Код в подпись переводит ядро,
/// а «не указано» превращает в `None` — бейджа тогда нет вовсе.
fn age(data: &ReleaseScreenData) -> Option<String> {
    trimmed(
        &data
            .release
            .as_ref()
            .and_then(|release| release.age_rating.clone()),
    )
}

/// Заметка администрации над фактами. Пустая строка — это «не заполнено».
/// Сколько у релиза комментариев — число для чипа панели.
/// Число комментариев, когда релиз пришёл; до ответа — неизвестно.
fn comment_count(data: &ReleaseScreenData) -> Option<i64> {
    data.release.as_ref().map(|release| release.comment_count)
}

/// «Вышла 148-я, вчера» — подпись строки «Серии».
///
/// Сведение из оригинала (`last_episode_update_info`) и его же правило: оно
/// показывается только у выходящих. У вышедшего «последняя серия» — это финал
/// трёхлетней давности, и сообщать о нём как о новости незачем; у анонса
/// последней серии нет вовсе.
///
/// Дата относительная: «вчера» и «3 дня назад» отвечают на вопрос «успел ли
/// я пропустить», а «9 сентября» заставляет считать в уме.
fn last_episode(data: &ReleaseScreenData, now: i64) -> Option<String> {
    let release = data.release.as_ref()?;
    let ongoing = release
        .status
        .as_ref()
        .is_some_and(|status| status.name.contains("Выходит"));
    if !ongoing {
        return None;
    }
    let update = release.episode_last_update.as_ref()?;
    let when = ago(update.last_episode_update_date, now);
    if when.is_empty() {
        return None;
    }
    // «Вышла 9-я, 2 часа назад» — подпись строки «Серии» (DESIGN.md, «Строки
    // списка»). Озвучку здесь не называем: она стоит строкой ниже.
    Some(match trimmed(&update.last_episode_update_name) {
        Some(name) => format!("Вышла {}, {when}", ordinal_episode(&name)),
        None => format!("Новая серия вышла {when}"),
    })
}

/// «4 серия» из API — «4-я» во фразе «Вышла 4-я, вчера»: слово «Серии»
/// уже стоит названием строки. Настоящее название не трогаем.
fn ordinal_episode(name: &str) -> String {
    match name.strip_suffix(" серия") {
        Some(number) if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) => {
            format!("{number}-я")
        }
        _ => name.to_string(),
    }
}

/// Факты одной строкой через запятую: «Сериал, 2002, вышел».
///
/// Фразой, а не через « · » — точки-разделители между словами примета
/// шаблона (`frontend-design`, ревью 2026-10-28, раздел 4). После запятой
/// слово со строчной: статус («Вышел», «Выходит», «Анонс») внутри фразы
/// не начинает предложения. Первое слово остаётся как пришло — категория
/// бывает аббревиатурой («ТВ», «OVA»).
fn phrase(parts: &[String]) -> String {
    parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                return part.clone();
            }
            let mut chars = part.chars();
            match chars.next() {
                // Аббревиатуру («OVA») не опускаем: строчной у неё нет.
                Some(first) if !chars.clone().all(|c| c.is_uppercase()) => {
                    first.to_lowercase().chain(chars).collect()
                }
                _ => part.clone(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Ячейка строки показателей: значение и подпись под ним.
#[derive(Clone, PartialEq, Debug)]
struct Stat {
    value: String,
    label: String,
    /// Звезда после значения — у оценки.
    star: bool,
}

impl Stat {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            star: false,
        }
    }
}

/// Анонс ли это: смотреть ещё нечего, и показатели у него свои.
/// Ждать ли плашек «Серии» и «Озвучка» по одной карточке, до ответа: у
/// вышедшего релиза с сериями они будут, у анонса — нет.
fn rows_expected(release: &Release) -> bool {
    !announced(release) && release.episodes_released.is_some_and(|count| count > 0)
}

fn announced(release: &Release) -> bool {
    release
        .status
        .as_ref()
        .is_some_and(|status| status.name.contains("Анонс"))
}

/// Строка показателей под названием (DESIGN.md, «Строка показателей»).
///
/// До четырёх ячеек; телефон показывает первые три, десктоп — все.
/// Порядок и замены:
/// 1. оценка со звездой и число голосов — если оценка есть;
/// 2. серии: «9 из 13» и «по 23 мин» (без длительности — «серий»); у
///    единственной серии с известной длительностью — «104 мин»,
///    «длительность»;
/// 3. день выхода («Четверг», «новые серии») — он приходит только у
///    выходящих; иначе статус («Вышел», «статус»), а без статуса — сезон;
/// 4. студия.
///
/// У анонса оценки и дня выхода нет: срок выхода (сезон и год), число серий
/// и студия. Пустое не рисуется — ячеек может быть меньше.
fn stats_cells(data: &ReleaseScreenData, card: StoredValue<Release>) -> Vec<Stat> {
    match data.release.as_ref() {
        Some(release) => stats_of(release, true),
        // До ответа — то, что знает карточка каталога: голосов в ней нет.
        None => card.with_value(|card| stats_of(card, false)),
    }
}

fn stats_of(release: &Release, full: bool) -> Vec<Stat> {
    let mut cells = Vec::new();
    let studio = trimmed(&release.studio).map(|studio| Stat::new(studio, "студия"));
    let season = trimmed(&release.season).map(|season| match trimmed(&release.year) {
        Some(year) => format!("{season} {year}"),
        None => season,
    });

    if announced(release) {
        if let Some(when) = season.or_else(|| trimmed(&release.year)) {
            cells.push(Stat::new(when, "выход"));
        }
        if let Some(total) = release.episodes_total.filter(|count| *count > 0) {
            cells.push(Stat::new(
                total.to_string(),
                plural(i64::from(total), "серия", "серии", "серий"),
            ));
        }
        cells.extend(studio);
        return cells;
    }

    if release.grade > 0.0 {
        cells.push(Stat {
            value: short_grade(release.grade),
            label: if full && release.vote_count > 0 {
                counted(release.vote_count, "голос", "голоса", "голосов")
            } else {
                "оценка".to_string()
            },
            star: true,
        });
    }

    let released = release.episodes_released.filter(|count| *count > 0);
    let total = release.episodes_total.filter(|count| *count > 0);
    let duration = release.duration.filter(|minutes| *minutes > 0);
    // С длительностью подпись — «по 23 мин»: что это серии, говорит число
    // над ней, а длинное «серий по 23 мин» в четверти колонки обрезалось.
    let word = |count: i32| match duration {
        Some(minutes) => format!("по {minutes} мин"),
        None => plural(i64::from(count), "серия", "серии", "серий").to_string(),
    };
    let weekday = trimmed(&release.broadcast).and_then(|key| weekday_name(&key));
    let airing = weekday.is_some()
        || release
            .status
            .as_ref()
            .is_some_and(|status| status.name.contains("Выходит"));
    match (released, total, duration) {
        (Some(released), Some(total), _) if released < total => {
            // «12 из 24» · «по 23 мин»; без длительности — слово в
            // родительном падеже после «из»: «серий».
            let label = match duration {
                Some(minutes) => format!("по {minutes} мин"),
                None => genitive(i64::from(total), "серии", "серий").to_string(),
            };
            cells.push(Stat::new(format!("{released} из {total}"), label));
        }
        (released, total, Some(minutes)) if single_feature(released, total, airing) => {
            cells.push(Stat::new(format!("{minutes} мин"), "длительность"));
        }
        (released, total, _) => {
            if let Some(count) = total.or(released) {
                cells.push(Stat::new(count.to_string(), word(count)));
            }
        }
    }

    let status = release
        .status
        .as_ref()
        .map(|status| status.name.trim().to_string())
        .filter(|name| !name.is_empty());
    if let Some(day) = weekday {
        cells.push(Stat::new(day, "новые серии"));
    } else if let Some(status) = status {
        cells.push(Stat::new(status, "статус"));
    } else if let Some(season) = season {
        cells.push(Stat::new(season, "сезон"));
    }

    cells.extend(studio);
    cells
}

/// Одна серия — это фильм (или спешл), и вместо «1 серия по 104 мин»
/// ячейка говорит длительность. Всего одна серия — да. Вышла одна, а общее
/// число неизвестно — только если релиз не выходит: у онгоинга на первой
/// неделе API отдаёт ровно это, и «23 мин · длительность» выдавало сериал
/// за фильм.
fn single_feature(released: Option<i32>, total: Option<i32>, airing: bool) -> bool {
    match (released, total) {
        (_, Some(total)) => total == 1,
        (Some(1), None) => !airing,
        _ => false,
    }
}

/// «Сериал · 2026» под названием; у анонса вместо года — «анонс».
fn kind_line(data: &ReleaseScreenData, card: StoredValue<Release>) -> String {
    let line = |release: &Release| {
        let category = release
            .category
            .as_ref()
            .map(|named| named.name.trim().to_string())
            .filter(|name| !name.is_empty());
        let when = if announced(release) {
            Some("анонс".to_string())
        } else {
            trimmed(&release.year)
        };
        [category, when]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    };
    match data.release.as_ref() {
        Some(release) => line(release),
        None => card.with_value(line),
    }
}

/// У скольких людей релиз в каждом списке — в порядке `LISTS`.
fn list_counts(data: &ReleaseScreenData) -> [i64; 5] {
    data.release
        .as_ref()
        .map(|release| {
            [
                release.watching_count,
                release.plan_count,
                release.completed_count,
                release.hold_on_count,
                release.dropped_count,
            ]
        })
        .unwrap_or_default()
}

/// Подпись строки «Серии», когда свежей серии нет: сколько их в озвучке.
fn episodes_count_line(data: &ReleaseScreenData) -> String {
    counted(data.episodes.len() as i64, "серия", "серии", "серий")
}

/// С какой серии продолжать — или `None`, если продолжать нечего.
///
/// Одно правило на главную кнопку и на свёрнутую строку серий: две подписи
/// из разных источников рядом говорили разное («Смотреть» на кнопке и
/// «Продолжить 1» строкой ниже). Недосмотренная — только с долей больше
/// нуля: отметка «0 %» приходит и без всякой истории (снятая отметка,
/// анонимный вход), и кнопка обещала продолжить то, чего не начинали.
fn resume_from(marks: &[EpisodeMark]) -> Option<i32> {
    marks
        .iter()
        .filter(|mark| !mark.finished && mark.percent > 0)
        .map(|mark| mark.position)
        .max()
}

/// Чем серия главной кнопки является для человека.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Start {
    /// Недосмотренная: «Продолжить N серию».
    Resume,
    /// Следующая за досмотренной: «Смотреть N серию». `fresh` — она же
    /// последняя из вышедших у выходящего релиза: метка «Новая».
    Next { fresh: bool },
    /// Своей истории нет (или досмотрено всё): «Смотреть», с первой.
    First,
}

/// Какую серию запустит главная кнопка (`docs/ux/V11.md`, № 2).
///
/// Недосмотренная важнее всего; без неё — первая за последней досмотренной
/// (раньше кнопка в этом случае говорила «Смотреть» и начинала с первой:
/// досмотревшему девять серий предлагали первую). «Новая» — только когда
/// следующая и есть последняя вышедшая, а релиз ещё выходит: финал давно
/// вышедшего сериала — не новость. Досмотрено всё — снова «Смотреть».
fn watch_plan(marks: &[EpisodeMark], positions: &[i32], ongoing: bool) -> (i32, Start) {
    if let Some(position) = resume_from(marks) {
        return (position, Start::Resume);
    }
    let first = positions.iter().copied().min().unwrap_or(1);
    let watched = marks
        .iter()
        .filter(|mark| mark.finished)
        .map(|mark| mark.position)
        .max();
    let next = watched.and_then(|watched| {
        positions
            .iter()
            .copied()
            .filter(|position| *position > watched)
            .min()
    });
    match next {
        Some(position) => {
            let last = positions.iter().copied().max() == Some(position);
            (
                position,
                Start::Next {
                    fresh: ongoing && last,
                },
            )
        }
        None => (first, Start::First),
    }
}

/// Подпись главной кнопки.
fn watch_label(position: i32, start: Start) -> String {
    match start {
        Start::Resume => format!("Продолжить {position} серию"),
        Start::Next { .. } => format!("Смотреть {position} серию"),
        Start::First => "Смотреть".to_string(),
    }
}

/// Выходит ли релиз сейчас.
fn ongoing(data: &ReleaseScreenData) -> bool {
    data.release
        .as_ref()
        .and_then(|release| release.status.as_ref())
        .is_some_and(|status| status.name.contains("Выходит"))
}

/// Слова подписи под главной кнопкой — всё, кроме доли просмотра.
#[derive(Clone, PartialEq, Debug)]
struct CaptionWords {
    /// Метка «Новая» перед текстом.
    fresh: bool,
    /// Серия начата: перед текстом мини-полоса, а текст — остаток.
    started: bool,
    /// «10 серия», «осталось 12 мин», «просмотрено 40 %».
    text: String,
    /// Озвучка. Пусто — её не назвали.
    voice: Option<String>,
    /// Серия скачана: вместо озвучки — «без сети».
    offline: bool,
}

/// Подпись под главной кнопкой целиком.
#[derive(Clone, PartialEq, Debug)]
struct Caption {
    words: CaptionWords,
    /// Доля для мини-полосы 40×4; есть только у начатой серии.
    progress: Option<u8>,
}

/// Что написать под главной кнопкой (`docs/ux/V11.md`, № 2).
///
/// Четыре случая макета: вышла серия, которую ещё не смотрел — «Новая ·
/// 10 серия · озвучка»; серия начата — мини-полоса и «осталось 12 мин ·
/// озвучка» (доля словами, когда длительность неизвестна); ещё не начинал —
/// «1 серия · озвучка»; серия скачана — вместо озвучки «без сети».
fn watch_caption(
    position: i32,
    start: Start,
    mark: Option<EpisodeMark>,
    voice: Option<String>,
    offline: bool,
) -> Caption {
    let (text, progress) = match (start, mark) {
        (Start::Resume, Some(mark)) => (left_text(&mark), Some(mark.percent.min(100))),
        _ => (format!("{position} серия"), None),
    };
    Caption {
        words: CaptionWords {
            fresh: matches!(start, Start::Next { fresh: true }),
            started: progress.is_some(),
            text,
            voice,
            offline,
        },
        progress,
    }
}

/// «осталось 11 мин» — то, что решает, досмотреть ли сейчас; доля — только
/// когда длительность неизвестна. Минуты считает ядро (`EpisodeMark`).
fn left_text(mark: &EpisodeMark) -> String {
    if mark.minutes_left > 0 {
        format!("осталось {} мин", mark.minutes_left)
    } else {
        format!("просмотрено {} %", mark.percent)
    }
}

/// Хвост подписи: озвучка, а у скачанной серии — «без сети» вместо неё.
/// `None` — сказать нечего, и точка-разделитель не нужна.
fn caption_tail(words: &CaptionWords) -> Option<String> {
    if words.offline {
        Some("без сети".to_string())
    } else {
        words.voice.clone()
    }
}

/// Плашка «Озвучка» при одной колонке: озвучка и качество серии главной
/// кнопки. Остаток здесь больше не повторяется — он в подписи под кнопкой.
fn voice_plate(voice: &str, quality: Option<&str>) -> String {
    match quality.map(str::trim).filter(|quality| !quality.is_empty()) {
        Some(quality) => format!("{voice} · {quality}"),
        None => voice.to_string(),
    }
}

/// Серия, к которой подводить колонку, когда недосмотренной нет: первая за
/// последней досмотренной, а если досмотрено всё — последняя. `None` — пока
/// не досмотрено ничего.
fn after_watched(marks: &[EpisodeMark], positions: impl Iterator<Item = i32>) -> Option<i32> {
    let watched = marks
        .iter()
        .filter(|mark| mark.finished)
        .map(|mark| mark.position)
        .max()?;
    let (mut next, mut last) = (None::<i32>, None::<i32>);
    for position in positions {
        if position > watched {
            next = Some(next.map_or(position, |found| found.min(position)));
        }
        last = Some(last.map_or(position, |found| found.max(position)));
    }
    next.or(last)
}

/// Одна ли колонка у страницы релиза сейчас.
///
/// По `matchMedia`, как у каталога и списков (`catalog::media_signal`), а не
/// по событию `resize`: в прогоне за перекрытым окном `resize` иногда не
/// доходил вовсе, и страница оставалась в трёх колонках на 380 px, хотя
/// каскад уже перестроился. Смена медиа-запроса приходит при каждом
/// пересечении порога.
fn single_column() -> Signal<bool> {
    crate::catalog::media_signal(SINGLE_COLUMN_QUERY).into()
}

/// Медиа-запрос одной колонки — тот же порог, что у `.release-body` в CSS.
/// 1360, а не 1280: при появлении панели «Серии» (360 и зазор 16) основной
/// остаётся не меньше 800 содержимого — шапка не откатывается в более узкое
/// состояние, чем было у одной панели.
const SINGLE_COLUMN_QUERY: &str = "(max-width: 1359px)";

/// Две панели — обратный запрос к `SINGLE_COLUMN_QUERY`.
const TWO_PANES_QUERY: &str = "(min-width: 1360px)";

/// Факты строками: иконка и значение. Пустое не рисуется — «Студия: —»
/// ничего не сообщает.
///
/// Каждая строка отвечает на свой вопрос: что это и когда, сколько смотреть,
/// по каким дням выходит, в какой сезон, где сняли, кто снял, по чему.
/// Категория, год и статус идут вместе: порознь это три строки по два слова,
/// а вместе — «Сериал, 2026, вышел».
///
/// Сезон дополняется годом («Лето 2026»): «Лето» само по себе не отвечает ни
/// на какой вопрос. День выхода приходит только у выходящих — это правило
/// оригинала, и держит его ядро (`docs/API.md`), а не фронт.
///
/// Иконка возвращается **именем** из набора, а не компонентом: `Icon` — это
/// компонент Leptos, из чистой функции его не вернуть и обычным `#[test]`
/// не проверить. Имя — данные, и оно проверяемо.
fn facts_rows(data: &ReleaseScreenData) -> Vec<(&'static str, String)> {
    let Some(release) = data.release.as_ref() else {
        return Vec::new();
    };
    let mut rows = Vec::new();

    // Порядок — по важности (`docs/archive/UX-PASS-2.md`, 4.3): что это и вышло ли,
    // сколько смотреть, когда новая серия, сезон, страна, люди. При одной
    // колонке видны первые три — они и решают, смотреть ли.
    let kind = [
        release.category.as_ref().map(|named| named.name.clone()),
        release.year.clone(),
        release.status.as_ref().map(|named| named.name.clone()),
    ]
    .iter()
    .filter_map(trimmed)
    .collect::<Vec<_>>();
    if !kind.is_empty() {
        rows.push(("calendar-blank", phrase(&kind)));
    }

    if let Some(episodes) = episodes_fact(release) {
        rows.push(("stack-simple", episodes));
    }

    if let Some(day) = trimmed(&release.broadcast).and_then(|key| every_weekday(&key)) {
        rows.push(("clock", format!("Выходит {day}")));
    }

    if let Some(season) = trimmed(&release.season) {
        rows.push((
            "sun",
            match trimmed(&release.year) {
                Some(year) => format!("{season} {year}"),
                None => season,
            },
        ));
    }

    if let Some(country) = trimmed(&release.country) {
        rows.push(("globe-simple", country));
    }

    if let Some(studio) = trimmed(&release.studio) {
        rows.push(("film-strip", studio));
    }

    if let Some(author) = trimmed(&release.author) {
        rows.push(("pencil-simple", format!("Автор: {author}")));
    }

    if let Some(director) = trimmed(&release.director) {
        rows.push(("user", format!("Режиссёр: {director}")));
    }

    if let Some(source) = trimmed(&release.source) {
        rows.push(("article", format!("Первоисточник: {source}")));
    }

    rows
}

/// Непустое значение без окружающих пробелов. Пробелы в ответах встречаются —
/// студия приходила строкой из трёх пробелов.
fn trimmed(value: &Option<String>) -> Option<String> {
    value
        .as_ref()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// «12 эпизодов по 24 мин»: сколько вышло, сколько всего и сколько идёт одна.
///
/// Ноль считается за «неизвестно», а не за «нисколько»: у анонсов оба поля
/// приходят нулями, и «0 эпизодов» там — не факт, а отсутствие факта.
/// Длительность без числа серий не показывается: «по 24 мин» само по себе
/// не отвечает ни на какой вопрос.
fn episodes_fact(release: &Release) -> Option<String> {
    let word = |count: i32| counted(i64::from(count), "эпизод", "эпизода", "эпизодов");
    let released = release.episodes_released.filter(|count| *count > 0);
    let total = release.episodes_total.filter(|count| *count > 0);
    let mut fact = match (released, total) {
        (Some(released), Some(total)) if released >= total => word(total),
        // После «из» — родительный: «9 из 21 эпизода», «3 из 12 эпизодов».
        (Some(released), Some(total)) => format!(
            "{} из {} {}",
            grouped(i64::from(released)),
            grouped(i64::from(total)),
            genitive(i64::from(total), "эпизода", "эпизодов")
        ),
        (Some(released), None) => word(released),
        (None, Some(total)) => format!("всего {}", word(total)),
        (None, None) => return None,
    };
    if let Some(duration) = release.duration.filter(|minutes| *minutes > 0) {
        fact.push_str(&format!(" по {duration} мин"));
    }
    Some(fact)
}

/// Жанры: в ответе они одной строкой через запятую.
fn genres(data: &ReleaseScreenData) -> Vec<String> {
    data.release
        .as_ref()
        .and_then(|release| release.genres.clone())
        .map(|genres| {
            genres
                .split(',')
                .map(|genre| genre.trim().to_string())
                .filter(|genre| !genre.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{
        CaptionWords, Start, caption_tail, voice_plate, watch_caption, watch_label, watch_plan,
    };
    use super::{
        episode_label, episode_title, facts_rows, genres, grade_text, last_episode,
        ordinal_episode, phrase, release_link, resume_from, share,
    };
    use crate::bridge::{EpisodeMark, EpisodeUpdate, Named, Release, ReleaseScreenData};

    fn seen(position: i32) -> EpisodeMark {
        EpisodeMark {
            position,
            percent: 100,
            finished: true,
            minutes_left: 0,
        }
    }

    fn begun(position: i32, percent: u8, minutes_left: u32) -> EpisodeMark {
        EpisodeMark {
            position,
            percent,
            finished: false,
            minutes_left,
        }
    }

    #[test]
    fn plan_prefers_the_unfinished_episode() {
        let marks = [seen(1), seen(2), begun(3, 48, 12)];
        let positions: Vec<i32> = (1..=10).collect();
        assert_eq!(watch_plan(&marks, &positions, true), (3, Start::Resume));
        assert_eq!(watch_label(3, Start::Resume), "Продолжить 3 серию");
    }

    #[test]
    fn plan_offers_the_next_after_watched_and_marks_it_new() {
        let marks: Vec<EpisodeMark> = (1..=9).map(seen).collect();
        let positions: Vec<i32> = (1..=10).collect();
        // Десятая — последняя вышедшая у выходящего релиза: «Новая».
        let plan = watch_plan(&marks, &positions, true);
        assert_eq!(plan, (10, Start::Next { fresh: true }));
        assert_eq!(watch_label(plan.0, plan.1), "Смотреть 10 серию");
        // Тот же финал у вышедшего сериала — не новость.
        assert_eq!(
            watch_plan(&marks, &positions, false),
            (10, Start::Next { fresh: false })
        );
        // Следующая, но не последняя: вышло больше, чем досмотрено на одну.
        assert_eq!(
            watch_plan(&marks[..3], &positions, true),
            (4, Start::Next { fresh: false })
        );
    }

    #[test]
    fn plan_starts_from_the_first_without_history_or_after_everything() {
        let positions = [1, 2, 3];
        assert_eq!(watch_plan(&[], &positions, true), (1, Start::First));
        // Отметка «0 %» без истории — не история.
        assert_eq!(
            watch_plan(&[begun(2, 0, 0)], &positions, true),
            (1, Start::First)
        );
        // Досмотрено всё — следующей нет, снова «Смотреть».
        let all: Vec<EpisodeMark> = positions.iter().map(|p| seen(*p)).collect();
        assert_eq!(watch_plan(&all, &positions, true), (1, Start::First));
        assert_eq!(watch_label(1, Start::First), "Смотреть");
        // Нумерация с нуля (спешл «0 серия») — первая и есть нулевая.
        assert_eq!(watch_plan(&[], &[0, 1, 2], false), (0, Start::First));
    }

    #[test]
    fn caption_covers_the_four_cases_of_the_mockup() {
        let voice = || Some("AniLiberty".to_string());
        // Вышла серия, которую ещё не смотрел.
        let new = watch_caption(10, Start::Next { fresh: true }, None, voice(), false);
        assert!(new.words.fresh && !new.words.started);
        assert_eq!(new.words.text, "10 серия");
        assert_eq!(new.progress, None);
        assert_eq!(caption_tail(&new.words).as_deref(), Some("AniLiberty"));
        // Серия начата.
        let started = watch_caption(3, Start::Resume, Some(begun(3, 48, 12)), voice(), false);
        assert!(started.words.started && !started.words.fresh);
        assert_eq!(started.words.text, "осталось 12 мин");
        assert_eq!(started.progress, Some(48));
        // Длительность неизвестна — доля словами.
        let blind = watch_caption(3, Start::Resume, Some(begun(3, 40, 0)), voice(), false);
        assert_eq!(blind.words.text, "просмотрено 40 %");
        // Ещё не начинал.
        let first = watch_caption(1, Start::First, None, voice(), false);
        assert!(!first.words.fresh && !first.words.started);
        assert_eq!(first.words.text, "1 серия");
        // Серия скачана: вместо озвучки — «без сети».
        let offline = watch_caption(3, Start::Resume, Some(begun(3, 48, 12)), voice(), true);
        assert_eq!(caption_tail(&offline.words).as_deref(), Some("без сети"));
        // Озвучку не назвали — хвоста нет, и точка-разделитель не нужна.
        let bare = watch_caption(1, Start::First, None, None, false);
        assert_eq!(caption_tail(&bare.words), None);
    }

    #[test]
    fn download_badge_follows_the_legend_of_the_mockup() {
        use super::{Glyph, Tap, download_badge, ring_dash};
        let done = download_badge("done", 100, 1);
        assert_eq!(done.glyph, Glyph::Icon("check-circle"));
        assert!(done.filled);
        assert_eq!(done.tap, Tap::Open);
        assert_eq!(done.hint, "Скачана");
        let running = download_badge("running", 37, 2);
        assert_eq!(
            running.glyph,
            Glyph::Ring {
                share: 37,
                paused: false
            }
        );
        assert_eq!(running.tap, Tap::Pause);
        assert!(running.label.contains("37\u{a0}%"));
        let paused = download_badge("paused", 37, 2);
        assert_eq!(
            paused.glyph,
            Glyph::Ring {
                share: 37,
                paused: true
            }
        );
        assert_eq!(paused.tap, Tap::Resume);
        let queued = download_badge("queued", 0, 3);
        assert_eq!(queued.glyph, Glyph::Icon("clock"));
        assert_eq!(queued.tap, Tap::Open);
        // Всё незнакомое — сбой: касание повторяет.
        let failed = download_badge("failed", 12, 4);
        assert_eq!(failed.glyph, Glyph::Icon("warning-circle"));
        assert_eq!(failed.tap, Tap::Retry);
        // Доля не выходит за сто, кольцо — «пройдено, всего» окружности.
        assert_eq!(
            download_badge("running", 250, 1).glyph,
            Glyph::Ring {
                share: 100,
                paused: false
            }
        );
        assert_eq!(ring_dash(0), "0.0 62.83");
        assert_eq!(ring_dash(50), "31.4 62.83");
        assert_eq!(ring_dash(100), "62.8 62.83");
    }

    #[test]
    fn collection_edits_cancel_out_and_sum_up() {
        use super::{edits_summary, record_edit};
        let mut edits = Vec::new();
        assert_eq!(edits_summary(&edits), None);
        record_edit(&mut edits, 1, "Посмотреть зимой", true);
        assert_eq!(
            edits_summary(&edits).as_deref(),
            Some("Добавлено в «Посмотреть зимой»")
        );
        // Положил и убрал — отменять нечего.
        record_edit(&mut edits, 1, "Посмотреть зимой", false);
        assert_eq!(edits_summary(&edits), None);
        record_edit(&mut edits, 2, "С роботами", false);
        assert_eq!(
            edits_summary(&edits).as_deref(),
            Some("Убрано из «С роботами»")
        );
        record_edit(&mut edits, 3, "Школа", false);
        assert_eq!(
            edits_summary(&edits).as_deref(),
            Some("Убрано из 2 коллекций")
        );
        record_edit(&mut edits, 4, "Зима", true);
        assert_eq!(
            edits_summary(&edits).as_deref(),
            Some("Изменено: 3 коллекции")
        );
        let added = vec![(1, "А".to_string(), true), (2, "Б".to_string(), true)];
        assert_eq!(
            edits_summary(&added).as_deref(),
            Some("Добавлено в 2 коллекции")
        );
    }

    #[test]
    fn full_collection_is_closed_only_for_adding() {
        use super::{create_problem, edit_problem, pick_note};
        assert_eq!(
            pick_note(Some(14), false, 100),
            ("14 релизов".to_string(), true)
        );
        assert_eq!(
            pick_note(Some(21), true, 100),
            ("21 релиз".to_string(), true)
        );
        assert_eq!(
            pick_note(Some(100), false, 100),
            ("Заполнена: 100 из 100".to_string(), false)
        );
        // Релиз уже лежит в заполненной — убрать его можно.
        assert_eq!(
            pick_note(Some(100), true, 100),
            ("100 релизов".to_string(), true)
        );
        // Числа или порога нет — не выдумываем.
        assert_eq!(pick_note(None, false, 100), (String::new(), true));
        assert_eq!(
            pick_note(Some(500), false, 0),
            ("500 релизов".to_string(), true)
        );

        assert_eq!(edit_problem("changed", "Зима", 100), None);
        assert_eq!(edit_problem("unchanged", "Зима", 100), None);
        assert_eq!(
            edit_problem("full", "Зима", 100).as_deref(),
            Some("«Зима» заполнена: 100 из 100")
        );
        assert!(edit_problem("last_release", "Зима", 100).is_some());
        assert!(edit_problem("gone", "Зима", 100).is_some());
        assert_eq!(
            create_problem("invalid_title"),
            "Название — от 10 до 60 символов"
        );
        assert_eq!(
            create_problem("что-то новое"),
            "Не удалось сохранить коллекцию"
        );
    }

    #[test]
    fn voice_row_does_not_repeat_the_caption() {
        // Плашка при одной колонке: озвучка и качество, без остатка.
        assert_eq!(
            voice_plate("AniLiberty", Some("1080p")),
            "AniLiberty · 1080p"
        );
        assert_eq!(voice_plate("AniLiberty", Some(" ")), "AniLiberty");
        assert_eq!(voice_plate("AniLiberty", None), "AniLiberty");
    }

    #[test]
    fn resume_needs_real_progress() {
        let mark = |position, percent, finished| EpisodeMark {
            position,
            percent,
            finished,
            minutes_left: 0,
        };
        // «0 %» — не история: продолжать нечего.
        assert_eq!(resume_from(&[mark(1, 0, false)]), None);
        assert_eq!(resume_from(&[mark(1, 100, true)]), None);
        assert_eq!(
            resume_from(&[mark(1, 100, true), mark(2, 40, false), mark(5, 10, false)]),
            Some(5)
        );
        assert_eq!(resume_from(&[]), None);
    }

    #[test]
    fn column_follows_the_watched() {
        use super::after_watched;
        let mark = |position, percent, finished| EpisodeMark {
            position,
            percent,
            finished,
            minutes_left: 0,
        };
        let marks = [mark(1, 100, true), mark(13, 100, true), mark(14, 0, false)];
        assert_eq!(after_watched(&marks, 1..=24), Some(14));
        // Досмотрено всё — хвост списка.
        assert_eq!(after_watched(&marks, 1..=13), Some(13));
        // Ничего не досмотрено — колонка с начала.
        assert_eq!(after_watched(&[mark(1, 30, false)], 1..=24), None);
    }

    #[test]
    fn phrase_joins_with_commas_and_lowercases_inside() {
        let parts = |items: &[&str]| {
            items
                .iter()
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            phrase(&parts(&["Сериал", "2002", "Вышел"])),
            "Сериал, 2002, вышел"
        );
        assert_eq!(phrase(&parts(&["2024", "Анонс"])), "2024, анонс");
        // Первое слово и аббревиатуры не трогаем.
        assert_eq!(phrase(&parts(&["Выходит"])), "Выходит");
        assert_eq!(phrase(&parts(&["2010", "OVA"])), "2010, OVA");
    }

    #[test]
    fn ordinal_episode_only_for_plain_numbers() {
        assert_eq!(ordinal_episode("4 серия"), "4-я");
        assert_eq!(ordinal_episode("148 серия"), "148-я");
        assert_eq!(ordinal_episode("Финал"), "Финал");
        assert_eq!(ordinal_episode(" серия"), " серия");
    }

    fn loaded(release: Release) -> ReleaseScreenData {
        ReleaseScreenData {
            release: Some(release),
            ..Default::default()
        }
    }

    #[test]
    fn grade_has_one_decimal_after_a_comma() {
        // Один знак, округлением, запятая (`docs/ux/V11.md`, № 3).
        assert_eq!(grade_text(4.29), "4,3");
        assert_eq!(grade_text(4.662912274), "4,7");
        assert_eq!(grade_text(4.64), "4,6");
        assert_eq!(grade_text(4.5), "4,5");
        // Знак есть и у целого: ширина числа не прыгает между релизами.
        assert_eq!(grade_text(4.0), "4,0");
        assert_eq!(grade_text(5.0), "5,0");
        // Половина — вверх, а не «к чётному».
        assert_eq!(grade_text(4.25), "4,3");
        assert_eq!(grade_text(4.96), "5,0");
        // Сотой доли и точки не бывает.
        for grade in [1.0, 2.345, 3.999, 4.051] {
            let text = grade_text(grade);
            assert_eq!(text.chars().count(), 3, "{text}");
            assert!(!text.contains('.'), "{text}");
        }
    }

    #[test]
    fn share_is_zero_when_there_is_nothing_to_divide() {
        assert_eq!(share(0, 0), 0.0);
        assert_eq!(share(5, 0), 0.0);
        assert_eq!(share(0, 10), 0.0);
        assert_eq!(share(-1, 10), 0.0);
    }

    #[test]
    fn shares_of_the_whole_add_up() {
        let counts = [1848_i64, 1003, 3844, 13653, 73764];
        let total: i64 = counts.iter().sum();
        let sum: f64 = counts.iter().map(|count| share(*count, total)).sum();
        assert!((sum - 100.0).abs() < 1e-9, "доли дали {sum}");
        assert_eq!(share(counts[4], total) as i64, 78);
    }

    #[test]
    fn facts_rows_gather_what_is_known() {
        let release = Release {
            category: Some(Named {
                name: "ТВ".into()
            }),
            year: Some("2013".into()),
            country: Some("Япония".into()),
            studio: Some("Wit Studio".into()),
            episodes_released: Some(25),
            episodes_total: Some(25),
            duration: Some(24),
            status: Some(Named {
                name: "Вышел".into(),
            }),
            ..Default::default()
        };
        assert_eq!(
            facts_rows(&loaded(release)),
            vec![
                ("calendar-blank", "ТВ, 2013, вышел".to_string()),
                ("stack-simple", "25 эпизодов по 24 мин".to_string()),
                ("globe-simple", "Япония".to_string()),
                ("film-strip", "Wit Studio".to_string()),
            ]
        );
    }

    #[test]
    fn episodes_fact_takes_genitive_after_of() {
        use super::episodes_fact;
        let fact = |released: i32, total: i32| {
            episodes_fact(&Release {
                episodes_released: Some(released),
                episodes_total: Some(total),
                ..Default::default()
            })
            .unwrap_or_default()
        };
        assert_eq!(fact(9, 21), "9 из 21 эпизода");
        assert_eq!(fact(12, 22), "12 из 22 эпизодов");
        assert_eq!(fact(12, 24), "12 из 24 эпизодов");
        assert_eq!(fact(3, 11), "3 из 11 эпизодов");
        // Вышли все — счётная форма, без «из».
        assert_eq!(fact(21, 21), "21 эпизод");
    }

    #[test]
    fn facts_rows_skip_what_is_missing() {
        // Пустая строка — не факт: строки под неё не заводится, а соседние
        // не склеиваются в «, ,».
        let bare = Release {
            year: Some("2024".into()),
            studio: Some("   ".into()),
            episodes_released: Some(3),
            episodes_total: Some(12),
            ..Default::default()
        };
        assert_eq!(
            facts_rows(&loaded(bare)),
            vec![
                ("calendar-blank", "2024".to_string()),
                ("stack-simple", "3 из 12 эпизодов".to_string()),
            ]
        );

        assert!(facts_rows(&ReleaseScreenData::default()).is_empty());
    }

    #[test]
    fn facts_rows_count_episodes_the_way_russian_does() {
        let with = |released: Option<i32>, total: Option<i32>, duration: Option<i32>| {
            facts_rows(&loaded(Release {
                episodes_released: released,
                episodes_total: total,
                duration,
                ..Default::default()
            }))
        };

        assert_eq!(
            with(Some(1), Some(1), None),
            vec![("stack-simple", "1 эпизод".into())]
        );
        assert_eq!(
            with(Some(3), Some(3), None),
            vec![("stack-simple", "3 эпизода".into())]
        );
        assert_eq!(
            with(Some(11), Some(11), None),
            vec![("stack-simple", "11 эпизодов".into())]
        );
        assert_eq!(
            with(None, Some(12), None),
            vec![("stack-simple", "всего 12 эпизодов".into())]
        );
        assert_eq!(
            with(Some(4), None, Some(24)),
            vec![("stack-simple", "4 эпизода по 24 мин".into())]
        );

        // Ноль у анонса — не «нисколько», а «неизвестно»: строки нет вовсе,
        // и длительность одна её не заводит.
        assert!(with(Some(0), Some(0), Some(24)).is_empty());
    }

    #[test]
    fn facts_rows_tell_about_season_schedule_and_people() {
        let release = Release {
            season: Some("Лето".into()),
            year: Some("2026".into()),
            broadcast: Some("friday".into()),
            author: Some("Гэгэ Акутами".into()),
            director: Some("Сунхо Пак".into()),
            source: Some("манга".into()),
            ..Default::default()
        };
        assert_eq!(
            facts_rows(&loaded(release)),
            vec![
                ("calendar-blank", "2026".to_string()),
                ("clock", "Выходит каждую пятницу".to_string()),
                ("sun", "Лето 2026".to_string()),
                ("pencil-simple", "Автор: Гэгэ Акутами".to_string()),
                ("user", "Режиссёр: Сунхо Пак".to_string()),
                ("article", "Первоисточник: манга".to_string()),
            ]
        );
    }

    #[test]
    fn facts_rows_go_by_importance() {
        // Все восемь: тип-год-статус, серии, день, сезон, страна, студия,
        // автор, режиссёр — при одной колонке видны первые три.
        let release = Release {
            category: Some(Named {
                name: "ТВ".into()
            }),
            year: Some("2026".into()),
            status: Some(Named {
                name: "Выходит".into(),
            }),
            episodes_released: Some(5),
            episodes_total: Some(12),
            broadcast: Some("friday".into()),
            season: Some("Лето".into()),
            country: Some("Япония".into()),
            studio: Some("MAPPA".into()),
            author: Some("Гэгэ Акутами".into()),
            director: Some("Сунхо Пак".into()),
            ..Default::default()
        };
        let icons: Vec<&str> = facts_rows(&loaded(release))
            .into_iter()
            .map(|(icon, _)| icon)
            .collect();
        assert_eq!(
            icons,
            vec![
                "calendar-blank",
                "stack-simple",
                "clock",
                "sun",
                "globe-simple",
                "film-strip",
                "pencil-simple",
                "user",
            ]
        );
    }

    #[test]
    fn facts_rows_keep_quiet_about_unknown_days_and_seasons() {
        // Ядро гасит день выхода у всех, кроме выходящих, а незнакомый ключ
        // строкой не становится: выдумывать день не из чего.
        let release = Release {
            season: Some("   ".into()),
            broadcast: Some("тыква".into()),
            ..Default::default()
        };
        assert!(facts_rows(&loaded(release)).is_empty());
    }

    /// Полдень 12 сентября 2026 года по UTC — та же точка, что в
    /// `release_blocks`.
    const NOW: i64 = 1_789_214_400;

    #[test]
    fn last_episode_speaks_only_about_ongoing() {
        let update = EpisodeUpdate {
            last_episode_update_date: NOW - 86_400,
            last_episode_update_name: Some("148 серия".into()),
            last_episode_type_update_name: Some("AniLibria".into()),
            ..Default::default()
        };
        let ongoing = Release {
            status: Some(Named {
                name: "Выходит".into(),
            }),
            episode_last_update: Some(update.clone()),
            ..Default::default()
        };
        assert_eq!(
            last_episode(&loaded(ongoing), NOW).as_deref(),
            Some("Вышла 148-я, вчера")
        );

        // Вышедший: «последняя серия» там — финал, а не новость.
        let finished = Release {
            status: Some(Named {
                name: "Вышел".into(),
            }),
            episode_last_update: Some(update),
            ..Default::default()
        };
        assert_eq!(last_episode(&loaded(finished), NOW), None);
    }

    #[test]
    fn stats_follow_what_is_known() {
        use super::{Stat, stats_of};
        let pairs = |cells: Vec<Stat>| {
            cells
                .into_iter()
                .map(|cell| format!("{}|{}", cell.value, cell.label))
                .collect::<Vec<_>>()
        };
        let named = |name: &str| Some(Named { name: name.into() });
        // Выходящий: оценка, серии, день выхода, студия.
        let ongoing = Release {
            grade: 4.8,
            vote_count: 1173,
            episodes_released: Some(9),
            episodes_total: Some(13),
            duration: Some(23),
            broadcast: Some("thursday".into()),
            status: named("Выходит"),
            studio: Some("Studio KAI".into()),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&ongoing, true)),
            [
                "4.8|1\u{a0}173 голоса",
                "9 из 13|по 23 мин",
                "Четверг|новые серии",
                "Studio KAI|студия",
            ]
        );
        // До ответа голосов нет — подпись говорит, что это.
        assert_eq!(pairs(stats_of(&ongoing, false))[0], "4.8|оценка");

        // После «из» слово стоит в родительном и идёт за общим числом:
        // «из 21 серии», «из 22 серий», «из 24 серий», «из 11 серий».
        let of_total = |released: i32, total: i32, duration: Option<i32>| {
            pairs(stats_of(
                &Release {
                    episodes_released: Some(released),
                    episodes_total: Some(total),
                    duration,
                    ..Default::default()
                },
                true,
            ))
        };
        assert_eq!(of_total(9, 21, Some(23)), ["9 из 21|по 23 мин"]);
        assert_eq!(of_total(12, 22, Some(23)), ["12 из 22|по 23 мин"]);
        assert_eq!(of_total(12, 24, Some(23)), ["12 из 24|по 23 мин"]);
        assert_eq!(of_total(3, 11, None), ["3 из 11|серий"]);
        assert_eq!(of_total(100, 101, None), ["100 из 101|серии"]);

        // Вышедший: дня выхода нет — третьей ячейкой статус.
        let finished = Release {
            grade: 4.29,
            vote_count: 2104,
            episodes_released: Some(24),
            episodes_total: Some(24),
            duration: Some(23),
            status: named("Вышел"),
            season: Some("Зима".into()),
            year: Some("2026".into()),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&finished, true)),
            ["4.3|2\u{a0}104 голоса", "24|по 23 мин", "Вышел|статус"]
        );

        // Фильм: одна серия — длительностью.
        let film = Release {
            episodes_total: Some(1),
            duration: Some(104),
            ..Default::default()
        };
        assert_eq!(pairs(stats_of(&film, true)), ["104 мин|длительность"]);
        // Вышла одна, общего числа нет, релиз не выходит — тоже фильм.
        let special = Release {
            episodes_released: Some(1),
            duration: Some(48),
            status: named("Вышел"),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&special, true)),
            ["48 мин|длительность", "Вышел|статус"]
        );
        // Онгоинг на первой неделе: общее число не пришло, вышла одна
        // серия — это сериал, а не 23-минутный фильм.
        let first_week = Release {
            episodes_released: Some(1),
            duration: Some(23),
            broadcast: Some("thursday".into()),
            status: named("Выходит"),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&first_week, true)),
            ["1|по 23 мин", "Четверг|новые серии"]
        );
        // То же без дня выхода: статус «Выходит» сам говорит, что сериал.
        let no_day = Release {
            episodes_released: Some(1),
            duration: Some(23),
            status: named("Выходит"),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&no_day, true)),
            ["1|по 23 мин", "Выходит|статус"]
        );

        // Анонс: срок, число серий, студия — без оценки.
        let announce = Release {
            grade: 3.0,
            status: named("Анонс"),
            season: Some("Зима".into()),
            year: Some("2027".into()),
            episodes_total: Some(12),
            studio: Some("Studio KAI".into()),
            ..Default::default()
        };
        assert_eq!(
            pairs(stats_of(&announce, true)),
            ["Зима 2027|выход", "12|серий", "Studio KAI|студия"]
        );
        // Ничего не известно — ячеек нет.
        assert!(stats_of(&Release::default(), true).is_empty());
    }

    #[test]
    fn last_episode_needs_a_date() {
        // Ноль в ответе — «не заполнено»: строки нет вовсе.
        let release = Release {
            status: Some(Named {
                name: "Выходит".into(),
            }),
            episode_last_update: Some(EpisodeUpdate::default()),
            ..Default::default()
        };
        assert_eq!(last_episode(&loaded(release), NOW), None);
        assert_eq!(last_episode(&ReleaseScreenData::default(), NOW), None);
    }

    #[test]
    fn episode_title_prints_the_number_once() {
        // Обычный случай: имя из API — это номер и слово.
        assert_eq!(episode_title(1, "1 серия"), "серия");
        assert_eq!(episode_title(12, "12 серия"), "серия");
        assert_eq!(episode_title(3, "3. Начало пути"), "Начало пути");
        // Имени нет вовсе — слово всё равно нужно: «1» ничего не называет.
        assert_eq!(episode_title(1, ""), "серия");
        assert_eq!(episode_title(1, "   "), "серия");
        // Настоящее название не трогаем.
        assert_eq!(episode_title(3, "Начало пути"), "Начало пути");
        // Число снимается только целиком: «12 серия» у первой — чужая подпись.
        assert_eq!(episode_title(1, "12 серия"), "12 серия");
    }

    #[test]
    fn release_link_is_a_web_address() {
        // Веб-адрес, а не `anixart://`: отправленное должно открываться у
        // того, у кого нашего приложения нет.
        assert_eq!(release_link(609), "https://anixart-app.com/release/609");
    }

    #[test]
    fn episode_label_does_not_repeat_the_word() {
        // Названия нет — вслух только номер: «Серия 1: серия» это дубль.
        assert_eq!(episode_label(1, "серия"), "Серия 1");
        assert_eq!(episode_label(137, "серия"), "Серия 137");
        // Настоящее название читается вслух целиком.
        assert_eq!(episode_label(3, "Начало пути"), "Серия 3: Начало пути");
    }

    #[test]
    fn genres_come_apart_by_commas() {
        let release = Release {
            genres: Some("Экшен,  Драма , ".into()),
            ..Default::default()
        };
        assert_eq!(genres(&loaded(release)), vec!["Экшен", "Драма"]);
        assert!(genres(&ReleaseScreenData::default()).is_empty());
    }
}
