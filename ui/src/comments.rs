//! Запись комментариев: поле ввода, правка, голос (`docs/SOCIAL.md`, §1).
//!
//! Карточку комментария рисует `release_blocks::CommentCard`; здесь — то,
//! что пишет на сервер. Новый комментарий не рисуется оптимистично: у
//! сервера свои проверки длины и лимитов, и показывать то, что не
//! записалось, хуже, чем подождать ответ. Голос — оптимистично, с откатом.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, Comment};
use crate::components::{Avatar, Toasts};
use crate::icon::{Icon, IconSize};
use crate::nav::Discussion;

/// Голос после нажатия: повторное нажатие той же стрелки снимает голос.
/// Коды как у сервера: 0 — нет, 1 — минус, 2 — плюс.
pub fn next_vote(current: i32, up: bool) -> i32 {
    match (up, current) {
        (true, 2) | (false, 1) => 0,
        (true, _) => 2,
        (false, _) => 1,
    }
}

/// На сколько меняется счёт при смене голоса.
pub fn vote_delta(before: i32, after: i32) -> i64 {
    let weight = |vote: i32| match vote {
        2 => 1,
        1 => -1,
        _ => 0,
    };
    weight(after) - weight(before)
}

/// Подпись под именем автора: что успело выйти, когда писали комментарий
/// (`comment_context_episode` оригинала 11, `docs/ux/V11.md`, № 15).
///
/// Прежнее «на 16 серии» читалось двояко: комментарий к 16-й серии или
/// написан, когда их вышло 16. Число не склоняет слово: «выхода 1 серии»,
/// «выхода 21 серии» — родительный единственного при порядковом смысле.
pub fn posted_caption(position: i32) -> String {
    format!("На момент выхода {position} серии")
}

/// Имя голоса для моста.
pub fn vote_name(vote: i32) -> &'static str {
    match vote {
        2 => "up",
        1 => "down",
        _ => "none",
    }
}

/// Что сказать, когда комментарий не записался: причина и что делать.
pub fn comment_problem(kind: &str, message: &str) -> String {
    match kind {
        "empty" => "Напишите что-нибудь — пустой комментарий не отправить.".into(),
        "comment_too_short" => "Комментарий слишком короткий — напишите подробнее.".into(),
        "comment_too_long" => "Комментарий слишком длинный — сократите его.".into(),
        "comment_limit" => "Достигнут лимит комментариев — попробуйте позже.".into(),
        "comment_blocked" => "Автор добавил вас в чёрный список — ответить нельзя.".into(),
        "comment_gone" => "Комментарий уже удалён.".into(),
        "comment_not_owned" => "Изменять и удалять можно только свои комментарии.".into(),
        "comment_target" => "Релиз или коллекция больше недоступны.".into(),
        "network" => "Сервер не ответил — проверьте интернет и попробуйте ещё раз.".into(),
        _ if message.is_empty() => "Не получилось — попробуйте ещё раз.".into(),
        _ => format!("Не получилось: {message}. Попробуйте ещё раз."),
    }
}

/// Кому отвечаем: корень ветки и автор комментария.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// Корневой комментарий: ответы у сервера одноуровневые.
    pub root: i64,
    pub profile: i64,
    pub login: String,
}

fn text_of(event: &web_sys::Event) -> String {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
        .map(|area| area.value())
        .unwrap_or_default()
}

/// Поле растёт по тексту: высота — по содержимому, но не больше
/// `--composer-max` (дальше — своя прокрутка). `field-sizing: content` в
/// нашем WebKit и вебвью 133 ещё нет, поэтому руками.
fn grow(area: &web_sys::HtmlTextAreaElement) {
    let style = web_sys::HtmlElement::style(area);
    let _ = style.set_property("height", "auto");
    let _ = style.set_property("height", &format!("{}px", area.scroll_height()));
}

/// Редактор комментария — общий у нового, ответа и правки.
///
/// Анатомия повторяет комментарий в ленте: аватар слева, текст справа, тем
/// же кеглем и интерлиньяжем, что опубликованный, — пишешь то, что увидят
/// другие. В покое (`open = false`) — одна строка-приглашение; по фокусу
/// раскрывается, растёт по тексту, а под ним появляется панель: спойлер —
/// переключателем, справа «Отмена» и главное действие. Главное действие
/// неактивно, пока писать нечего (`disabled-states`).
#[component]
fn Editor(
    text: RwSignal<String>,
    spoiler: RwSignal<bool>,
    busy: RwSignal<bool>,
    problem: RwSignal<String>,
    open: RwSignal<bool>,
    #[prop(into)] label: String,
    #[prop(into)] placeholder: String,
    #[prop(into)] submit: String,
    on_submit: Callback<()>,
    on_cancel: Callback<()>,
    /// Кто пишет: логин и аватар. `None` — без аватара (правка на месте).
    #[prop(default = None)]
    author: Option<(String, Option<String>)>,
    /// Ответ и правка — компактнее: аватар меньше, поле открыто сразу.
    #[prop(optional)]
    compact: bool,
    #[prop(optional)] autofocus: bool,
) -> impl IntoView {
    let area = NodeRef::<leptos::html::Textarea>::new();
    if autofocus {
        Effect::new(move |_| {
            if let Some(area) = area.get() {
                // Курсор в конец: у ответа текст начинается с обращения.
                let _ = area.focus();
                let end = area.value().encode_utf16().count() as u32;
                let _ = area.set_selection_range(end, end);
                grow(&area);
            }
        });
    }
    let submit = StoredValue::new(submit);
    let empty = Signal::derive(move || text.get().trim().is_empty());
    let hint = crate::shell::command_hint("Enter");
    view! {
        <form
            class="composer"
            class:composer--open=move || open.get()
            class:composer--compact=compact
            class:composer--spoiler=move || spoiler.get()
            novalidate=true
            on:submit=move |event| {
                event.prevent_default();
                on_submit.run(());
            }
        >
            {author.map(|(login, avatar)| view! {
                <span class="composer-avatar" aria-hidden="true">
                    <Avatar name=login src=avatar width=72 />
                </span>
            })}
            <div class="composer-body">
                <textarea
                    class="composer-field"
                    node_ref=area
                    rows="1"
                    aria-label=label
                    placeholder=placeholder
                    aria-invalid=move || if problem.with(|value| value.is_empty()) { "false" } else { "true" }
                    prop:value=move || text.get()
                    on:focus=move |_| open.set(true)
                    on:input=move |event| {
                        text.set(text_of(&event));
                        if let Some(area) = area.get_untracked() {
                            grow(&area);
                        }
                    }
                    // Cmd/Ctrl+Enter — отправить; обычный Enter — новая строка.
                    on:keydown=move |event: web_sys::KeyboardEvent| {
                        if event.key() == "Enter" && (event.meta_key() || event.ctrl_key()) {
                            event.prevent_default();
                            on_submit.run(());
                        }
                    }
                ></textarea>
                <Show when=move || open.get()>
                    <p class="error comment-error" role="alert">{move || problem.get()}</p>
                    <div class="composer-bar">
                        <button
                            class="composer-spoiler"
                            type="button"
                            aria-pressed=move || if spoiler.get() { "true" } else { "false" }
                            title="Текст спрячется под плашку «Может быть спойлер»"
                            on:click=move |_| spoiler.update(|on| *on = !*on)
                        >
                            <Icon name="eye-slash" size=IconSize::Sm />
                            "Спойлер"
                        </button>
                        <span class="composer-hint" aria-hidden="true">{format!("{hint} — отправить")}</span>
                        <span class="composer-actions">
                            <button class="btn btn--ghost" type="button" on:click=move |_| on_cancel.run(())>
                                "Отмена"
                            </button>
                            <button
                                class="btn btn--primary"
                                type="submit"
                                disabled=move || busy.get() || empty.get()
                            >
                                {move || if busy.get() { "Отправляем…".to_owned() } else { submit.get_value() }}
                            </button>
                        </span>
                    </div>
                </Show>
            </div>
        </form>
    }
}

/// Новый комментарий или ответ. Без входа — приглашение войти вместо поля.
#[component]
pub fn Composer(
    of: Discussion,
    on_sent: Callback<Comment>,
    #[prop(default = None)] reply: Option<Reply>,
    #[prop(default = None)] on_cancel: Option<Callback<()>>,
) -> impl IntoView {
    let account = expect_context::<crate::shell::Account>().0;
    let toasts = expect_context::<Toasts>();
    let nav = expect_context::<crate::nav::Nav>();
    let replying = reply.is_some();
    let text = RwSignal::new(
        reply
            .as_ref()
            .map(|reply| format!("{}, ", reply.login))
            .unwrap_or_default(),
    );
    let spoiler = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let problem = RwSignal::new(String::new());
    let target = StoredValue::new(reply);

    let send = move || {
        if busy.get_untracked() {
            return;
        }
        let message = text.get_untracked().trim().to_owned();
        let prefix_only = target.with_value(|reply| {
            reply
                .as_ref()
                .is_some_and(|reply| message.trim_end_matches(',') == reply.login)
        });
        if message.is_empty() || prefix_only {
            problem.set(comment_problem("empty", ""));
            return;
        }
        let (parent, profile) = target.with_value(|reply| {
            reply.as_ref().map_or((None, None), |reply| {
                (Some(reply.root), Some(reply.profile))
            })
        });
        let hidden = spoiler.get_untracked();
        busy.set(true);
        problem.set(String::new());
        leptos::task::spawn_local(async move {
            match bridge::add_comment(of, &message, hidden, parent, profile).await {
                Ok(Some(comment)) => {
                    let _ = text.try_set(String::new());
                    let _ = spoiler.try_set(false);
                    // `try_run`: колбэк живёт у владельца блока, а тот мог уйти,
                    // пока шёл ответ («назад», «Отмена» у ответа).
                    on_sent.try_run(comment);
                }
                Ok(None) => toasts.show("Комментарий отправлен", None),
                Err(error) if error.kind == "not_signed_in" => {
                    toasts.need_sign_in("Писать комментарии — после входа в аккаунт");
                }
                Err(error) => {
                    let _ = problem.try_set(comment_problem(&error.kind, &error.message));
                }
            }
            let _ = busy.try_set(false);
        });
    };

    // Поле в покое свёрнуто до строки; у ответа открыто сразу. «Отмена»
    // у нового комментария стирает набранное и сворачивает, у ответа —
    // закрывает поле ответа.
    let open = RwSignal::new(replying);
    let cancel = move || match on_cancel {
        Some(cancel) => cancel.run(()),
        None => {
            text.set(String::new());
            spoiler.set(false);
            problem.set(String::new());
            open.set(false);
        }
    };

    view! {
        <Show
            when=move || account.with(|value| value.is_some())
            fallback=move || view! {
                // Вход вместо поля: кнопка, а не тупик «нельзя».
                <div class="comment-sign-in">
                    // На экране комментариев приглашение стоит пилюлей на
                    // месте поля — там короткий текст макета: длинный
                    // обрезался многоточием на 390. Какой показан, решает
                    // каскад (`.comments` против `.comments-block`).
                    <span class="muted comment-sign-in-long">"Войдите, чтобы писать комментарии."</span>
                    <span class="muted comment-sign-in-short">"Войдите, чтобы писать"</span>
                    <button
                        class="btn btn--secondary"
                        type="button"
                        on:click=move |_| crate::settings::open_sign_in(nav)
                    >
                        "Войти"
                    </button>
                </div>
            }
        >
            {move || {
                let me = account.get().map(|me| (me.login, me.avatar));
                view! {
                    <Editor
                        text=text
                        spoiler=spoiler
                        busy=busy
                        problem=problem
                        open=open
                        label=if replying { "Ваш ответ" } else { "Ваш комментарий" }
                        placeholder=if replying { "Ваш ответ" } else { "Написать комментарий…" }
                        submit=if replying { "Ответить" } else { "Отправить" }
                        on_submit=Callback::new(move |()| send())
                        on_cancel=Callback::new(move |()| cancel())
                        author=me
                        compact=replying
                        autofocus=replying
                    />
                }
            }}
        </Show>
    }
}

/// Правка своего комментария: тот же редактор на месте текста.
#[component]
pub fn EditBox(
    of: Discussion,
    comment_id: i64,
    message: RwSignal<String>,
    spoiler: RwSignal<bool>,
    edited: RwSignal<bool>,
    on_close: Callback<()>,
) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let text = RwSignal::new(message.get_untracked());
    let hidden = RwSignal::new(spoiler.get_untracked());
    let busy = RwSignal::new(false);
    let problem = RwSignal::new(String::new());

    let save = move || {
        if busy.get_untracked() {
            return;
        }
        let next = text.get_untracked().trim().to_owned();
        if next.is_empty() {
            problem.set(comment_problem("empty", ""));
            return;
        }
        let flag = hidden.get_untracked();
        busy.set(true);
        problem.set(String::new());
        leptos::task::spawn_local(async move {
            match bridge::edit_comment(of, comment_id, &next, flag).await {
                Ok(()) => {
                    let _ = message.try_set(next);
                    let _ = spoiler.try_set(flag);
                    let _ = edited.try_set(true);
                    toasts.show("Комментарий изменён", None);
                    on_close.try_run(());
                }
                Err(error) => {
                    let _ = problem.try_set(comment_problem(&error.kind, &error.message));
                }
            }
            let _ = busy.try_set(false);
        });
    };

    let open = RwSignal::new(true);
    view! {
        <Editor
            text=text
            spoiler=hidden
            busy=busy
            problem=problem
            open=open
            label="Изменить комментарий"
            placeholder="Текст комментария"
            submit="Сохранить"
            on_submit=Callback::new(move |()| save())
            on_cancel=on_close
            compact=true
            autofocus=true
        />
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posted_caption_names_the_episode_that_was_out() {
        assert_eq!(posted_caption(16), "На момент выхода 16 серии");
        // Слово не склоняется по числу: это «серии номер N», а не «N серий».
        assert_eq!(posted_caption(1), "На момент выхода 1 серии");
        assert_eq!(posted_caption(21), "На момент выхода 21 серии");
        assert_eq!(posted_caption(1128), "На момент выхода 1128 серии");
    }

    #[test]
    fn same_arrow_twice_takes_the_vote_back() {
        assert_eq!(next_vote(0, true), 2);
        assert_eq!(next_vote(2, true), 0);
        assert_eq!(next_vote(2, false), 1, "передумал — сразу минус");
        assert_eq!(next_vote(1, false), 0);
    }

    #[test]
    fn score_moves_by_the_vote_difference() {
        assert_eq!(vote_delta(0, 2), 1);
        assert_eq!(vote_delta(2, 1), -2, "плюс на минус — счёт на два");
        assert_eq!(vote_delta(1, 0), 1);
        assert_eq!(vote_name(2), "up");
    }
}
