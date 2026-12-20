//! Регистрация по почте и восстановление пароля.
//!
//! Обе дороги — два шага, как у оригинала: форма, потом код из письма.
//! Между шагами всё, кроме кода, держит ядро (`sign_up`, `restore_password`):
//! фронт не хранит пароль, пока человек ходит за письмом. Успешный второй
//! шаг — это сразу вход.
//!
//! Тексты ошибок — по `kind` от ядра, с полем, которое виновато
//! (`error-clarity`, `focus-management`): причина и как исправить, курсор —
//! в это поле.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, CodeSent};
use crate::components::{PasswordField, Toasts};

/// Через сколько секунд можно запросить код ещё раз.
const RESEND_WAIT_SECONDS: u32 = 60;

/// Ограничения оригинала (`SignUpFragment`): длиннее не пускает поле.
pub const LOGIN_MAX: usize = 20;
pub const PASSWORD_MAX: usize = 32;

/// Какое поле виновато в ошибке.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Login,
    Email,
    Password,
    Repeat,
    Code,
    /// «Никнейм или почта» восстановления.
    Data,
}

/// Что сказать и какое поле подсветить. `None` — ошибка не про поле.
pub fn auth_problem(kind: &str, message: &str) -> (String, Option<Field>) {
    use Field::*;
    let (text, field): (&str, Option<Field>) = match kind {
        "empty_login" => ("Введите никнейм.", Some(Login)),
        "empty_email" => ("Введите почту.", Some(Email)),
        "empty_password" => ("Введите пароль.", Some(Password)),
        "empty_code" => ("Введите код из письма.", Some(Code)),
        "empty_data" => ("Введите никнейм или почту.", Some(Data)),
        "password_mismatch" => (
            "Пароли не совпадают — введите тот же ещё раз.",
            Some(Repeat),
        ),
        "login_too_long" => ("Никнейм длиннее 20 символов — сократите его.", Some(Login)),
        "password_too_long" => (
            "Пароль длиннее 32 символов — сократите его.",
            Some(Password),
        ),
        "login_invalid" => (
            "Такой никнейм не подходит — попробуйте другой.",
            Some(Login),
        ),
        "login_taken" => ("Этот никнейм уже занят — придумайте другой.", Some(Login)),
        "email_invalid" => ("Проверьте почту — в адресе ошибка.", Some(Email)),
        "email_taken" => (
            "На эту почту уже есть аккаунт — войдите или восстановите пароль.",
            Some(Email),
        ),
        "email_disallowed" => (
            "С этой почтой зарегистрироваться нельзя — укажите другую.",
            Some(Email),
        ),
        "password_invalid" => (
            "Пароль слишком короткий — сделайте длиннее.",
            Some(Password),
        ),
        "code_invalid" => ("Неверный код — проверьте письмо.", Some(Code)),
        "code_expired" => ("Код больше не действует — отправьте новый.", Some(Code)),
        "code_already_sent" => (
            "Код уже отправлен — проверьте почту, в том числе папку «Спам».",
            None,
        ),
        "code_cannot_send" => (
            "Код не отправился. Попробуйте ещё раз через несколько минут.",
            None,
        ),
        "too_many" => ("Слишком много регистраций — попробуйте позже.", None),
        "hash_invalid" => ("Проверка не прошла — начните заново.", None),
        "profile_not_found" => (
            "Профиль с таким никнеймом или почтой не найден.",
            Some(Data),
        ),
        "network" => (
            "Сервер не ответил. Проверьте подключение к интернету и попробуйте ещё раз.",
            None,
        ),
        _ => {
            return (
                if message.is_empty() {
                    "Не получилось — попробуйте ещё раз.".to_owned()
                } else {
                    format!("Не получилось: {message}. Попробуйте ещё раз.")
                },
                None,
            );
        }
    };
    (text.to_owned(), field)
}

/// Проверки до запроса: пустые поля, длина, повтор пароля. Сервер на пустое
/// ответил бы «некорректно», и это было бы неправдой.
pub fn check_sign_up(
    login: &str,
    email: &str,
    password: &str,
    repeat: &str,
) -> Option<&'static str> {
    if login.trim().is_empty() {
        Some("empty_login")
    } else if login.trim().chars().count() > LOGIN_MAX {
        Some("login_too_long")
    } else if email.trim().is_empty() {
        Some("empty_email")
    } else if !email.contains('@') {
        Some("email_invalid")
    } else {
        check_password(password, repeat)
    }
}

pub fn check_password(password: &str, repeat: &str) -> Option<&'static str> {
    if password.is_empty() {
        Some("empty_password")
    } else if password.chars().count() > PASSWORD_MAX {
        Some("password_too_long")
    } else if password != repeat {
        Some("password_mismatch")
    } else {
        None
    }
}

fn value_of(event: &web_sys::Event) -> String {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|input| input.value())
        .unwrap_or_default()
}

fn focus(node: NodeRef<leptos::html::Input>) {
    queue_microtask(move || {
        queue_microtask(move || {
            // `try_`: фокус просят и после `await`, а форму к тому времени
            // могли снять вместе с её `NodeRef`.
            if let Some(input) = node.try_get_untracked().flatten() {
                let _ = input.focus();
            }
        });
    });
}

/// Состояние ошибки формы: текст, виноватое поле и куда ставить курсор.
#[derive(Clone, Copy)]
struct Problem {
    text: RwSignal<String>,
    field: RwSignal<Option<Field>>,
}

impl Problem {
    fn new() -> Self {
        Self {
            text: RwSignal::new(String::new()),
            field: RwSignal::new(None),
        }
    }

    fn clear(self) {
        let _ = self.text.try_set(String::new());
        let _ = self.field.try_set(None);
    }

    fn show(self, kind: &str, message: &str, inputs: &[(Field, NodeRef<leptos::html::Input>)]) {
        let (text, field) = auth_problem(kind, message);
        let _ = self.text.try_set(text);
        let _ = self.field.try_set(field);
        if let Some(node) = field.and_then(|field| {
            inputs
                .iter()
                .find(|(which, _)| *which == field)
                .map(|(_, node)| *node)
        }) {
            focus(node);
        }
    }

    fn invalid(self, field: Field) -> Signal<bool> {
        Signal::derive(move || self.field.get() == Some(field))
    }

    fn described(self, id: &'static str) -> Signal<Option<String>> {
        Signal::derive(move || (!self.text.with(|value| value.is_empty())).then(|| id.to_owned()))
    }
}

/// Текстовое поле формы с подписью.
#[component]
fn TextField(
    #[prop(into)] label: String,
    id: &'static str,
    value: RwSignal<String>,
    node_ref: NodeRef<leptos::html::Input>,
    invalid: Signal<bool>,
    described_by: Signal<Option<String>>,
    #[prop(default = "text")] kind: &'static str,
    #[prop(default = "off")] autocomplete: &'static str,
    #[prop(default = "text")] inputmode: &'static str,
    #[prop(optional)] maxlength: Option<usize>,
) -> impl IntoView {
    view! {
        <div class="field">
            <label class="field-label" for=id>{label}</label>
            <input
                class="input"
                class:input--invalid=move || invalid.get()
                id=id
                node_ref=node_ref
                type=kind
                autocomplete=autocomplete
                inputmode=inputmode
                autocapitalize="off"
                spellcheck="false"
                placeholder=" "
                maxlength=maxlength.map(|max| max.to_string())
                aria-invalid=move || if invalid.get() { "true" } else { "false" }
                aria-describedby=move || described_by.get()
                prop:value=move || value.get()
                on:input=move |event| value.set(value_of(&event))
            />
        </div>
    }
}

/// Шаг «введите код из письма» — общий у регистрации и восстановления.
/// Восстановлению вместе с кодом нужен новый пароль — его поля приходят
/// детьми.
#[component]
fn CodeStep(
    note: Signal<String>,
    code: RwSignal<String>,
    code_input: NodeRef<leptos::html::Input>,
    problem: Problem,
    error_id: &'static str,
    code_id: &'static str,
    busy: RwSignal<bool>,
    /// Повторная отправка — своим признаком: пока она идёт, главная кнопка
    /// не должна говорить «Проверяем…» — ничего не проверяется.
    resending: RwSignal<bool>,
    #[prop(into)] submit_label: String,
    on_submit: Callback<()>,
    on_resend: Callback<()>,
    on_back: Callback<()>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let submit_label = StoredValue::new(submit_label);
    // Повтор — не раньше чем через минуту, со счётчиком в подписи: сразу
    // же сервер ответил бы «код уже отправлен» или «слишком часто».
    let wait = RwSignal::new(RESEND_WAIT_SECONDS);
    let tick = set_interval_with_handle(
        move || {
            let _ = wait.try_update(|left| *left = left.saturating_sub(1));
        },
        std::time::Duration::from_secs(1),
    )
    .ok();
    on_cleanup(move || {
        if let Some(tick) = tick {
            tick.clear();
        }
    });
    // Сравнение — до разметки: в `view!` голое `>` закрывает тег.
    let waiting = Signal::derive(move || wait.get() > 0);
    view! {
        <form
            class="sign-in"
            novalidate=true
            on:submit=move |event| {
                event.prevent_default();
                on_submit.run(());
            }
        >
            <p class="muted" role="status">{move || note.get()}</p>
            <TextField
                label="Код из письма"
                id=code_id
                value=code
                node_ref=code_input
                invalid=problem.invalid(Field::Code)
                described_by=problem.described(error_id)
                autocomplete="one-time-code"
                inputmode="numeric"
            />
            {children.map(|children| children())}
            <p class="error sign-in-error" id=error_id role="alert">
                {move || problem.text.get()}
            </p>
            <div class="row">
                <button class="btn btn--primary sign-in-submit" type="submit" disabled=move || busy.get()>
                    {move || if busy.get() { "Проверяем…".to_owned() } else { submit_label.get_value() }}
                </button>
                <button
                    class="btn btn--ghost"
                    type="button"
                    disabled=move || busy.get() || resending.get() || waiting.get()
                    on:click=move |_| {
                        wait.set(RESEND_WAIT_SECONDS);
                        on_resend.run(());
                    }
                >
                    {move || {
                        if resending.get() {
                            "Отправляем…".to_owned()
                        } else if waiting.get() {
                            format!("Ещё раз через {} с", wait.get())
                        } else {
                            "Отправить код ещё раз".to_owned()
                        }
                    }}
                </button>
            </div>
            <button class="btn btn--ghost sign-in-alt" type="button" on:click=move |_| on_back.run(())>
                "Назад ко входу"
            </button>
        </form>
    }
}

const SIGN_UP_ERROR: &str = "settings-sign-up-error";

/// Регистрация: никнейм, почта, пароль дважды — потом код из письма.
#[component]
pub fn SignUpForm(on_done: Callback<()>, on_back: Callback<()>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let login = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let shown = RwSignal::new(false);
    let shown_repeat = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let resending = RwSignal::new(false);
    let sent = RwSignal::new(None::<CodeSent>);
    let problem = Problem::new();
    let login_input = NodeRef::<leptos::html::Input>::new();
    let email_input = NodeRef::<leptos::html::Input>::new();
    let password_input = NodeRef::<leptos::html::Input>::new();
    let repeat_input = NodeRef::<leptos::html::Input>::new();
    let code_input = NodeRef::<leptos::html::Input>::new();
    let inputs = move || {
        [
            (Field::Login, login_input),
            (Field::Email, email_input),
            (Field::Password, password_input),
            (Field::Repeat, repeat_input),
            (Field::Code, code_input),
        ]
    };
    focus(login_input);

    let submit = move || {
        if busy.get_untracked() {
            return;
        }
        let (name, mail, secret) = (
            login.get_untracked(),
            email.get_untracked(),
            password.get_untracked(),
        );
        if let Some(kind) = check_sign_up(&name, &mail, &secret, &repeat.get_untracked()) {
            problem.show(kind, "", &inputs());
            return;
        }
        busy.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::sign_up(&name, &mail, &secret).await {
                Ok(code_sent) => {
                    // Пароль больше не нужен фронту: дальше его держит ядро.
                    let _ = password.try_set(String::new());
                    let _ = repeat.try_set(String::new());
                    let _ = sent.try_set(Some(code_sent));
                    focus(code_input);
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = busy.try_set(false);
        });
    };

    let verify = move || {
        if busy.get_untracked() {
            return;
        }
        let entered = code.get_untracked().trim().to_owned();
        if entered.is_empty() {
            problem.show("empty_code", "", &inputs());
            return;
        }
        busy.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::sign_up_verify(&entered).await {
                Ok(()) => {
                    toasts.show("Аккаунт создан — вы вошли", None);
                    on_done.try_run(());
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = busy.try_set(false);
        });
    };

    let resend = move || {
        resending.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::sign_up_resend().await {
                Ok(code_sent) => {
                    toasts.show("Код отправлен ещё раз", None);
                    let _ = sent.try_set(Some(code_sent));
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = resending.try_set(false);
        });
    };

    view! {
        <Show
            when=move || sent.with(|value| value.is_some())
            fallback=move || view! {
                <form
                    class="sign-in"
                    novalidate=true
                    on:submit=move |event| {
                        event.prevent_default();
                        submit();
                    }
                >
                    <p class="muted">"Регистрация по почте — это займёт меньше минуты."</p>
                    <TextField
                        label="Никнейм"
                        id="settings-sign-up-login"
                        value=login
                        node_ref=login_input
                        invalid=problem.invalid(Field::Login)
                        described_by=problem.described(SIGN_UP_ERROR)
                        autocomplete="username"
                        maxlength=LOGIN_MAX
                    />
                    <TextField
                        label="Почта"
                        id="settings-sign-up-email"
                        value=email
                        node_ref=email_input
                        invalid=problem.invalid(Field::Email)
                        described_by=problem.described(SIGN_UP_ERROR)
                        kind="email"
                        autocomplete="email"
                        inputmode="email"
                    />
                    <div class="field">
                        <label class="field-label" for="settings-sign-up-password">"Пароль"</label>
                        <PasswordField
                            id="settings-sign-up-password"
                            value=password
                            node_ref=password_input
                            invalid=problem.invalid(Field::Password)
                            described_by=problem.described(SIGN_UP_ERROR)
                            shown=shown
                            autocomplete="new-password"
                        />
                    </div>
                    <div class="field">
                        <label class="field-label" for="settings-sign-up-repeat">"Пароль ещё раз"</label>
                        <PasswordField
                            id="settings-sign-up-repeat"
                            value=repeat
                            node_ref=repeat_input
                            invalid=problem.invalid(Field::Repeat)
                            described_by=problem.described(SIGN_UP_ERROR)
                            shown=shown_repeat
                            autocomplete="new-password"
                        />
                    </div>
                    <p class="error sign-in-error" id=SIGN_UP_ERROR role="alert">
                        {move || problem.text.get()}
                    </p>
                    <button class="btn btn--primary sign-in-submit" type="submit" disabled=move || busy.get()>
                        {move || if busy.get() { "Отправляем код…" } else { "Зарегистрироваться" }}
                    </button>
                    <button class="btn btn--ghost sign-in-alt" type="button" on:click=move |_| on_back.run(())>
                        "Уже есть аккаунт? Войти"
                    </button>
                </form>
            }
        >
            <CodeStep
                note=Signal::derive(move || {
                    sent.get()
                        .map(|sent| format!("Мы отправили код на {}. Введите его ниже.", sent.to))
                        .unwrap_or_default()
                })
                code=code
                code_input=code_input
                problem=problem
                error_id=SIGN_UP_ERROR
                code_id="settings-sign-up-code"
                busy=busy
                resending=resending
                submit_label="Подтвердить"
                on_submit=Callback::new(move |()| verify())
                on_resend=Callback::new(move |()| resend())
                on_back=on_back
            >
            </CodeStep>
        </Show>
    }
}

const RESTORE_ERROR: &str = "settings-restore-error";

/// Восстановление: никнейм или почта — потом код и новый пароль.
#[component]
pub fn RestoreForm(on_done: Callback<()>, on_back: Callback<()>) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let data = RwSignal::new(String::new());
    let code = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let shown = RwSignal::new(false);
    let shown_repeat = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let resending = RwSignal::new(false);
    let sent = RwSignal::new(None::<CodeSent>);
    let problem = Problem::new();
    let data_input = NodeRef::<leptos::html::Input>::new();
    let code_input = NodeRef::<leptos::html::Input>::new();
    let password_input = NodeRef::<leptos::html::Input>::new();
    let repeat_input = NodeRef::<leptos::html::Input>::new();
    let inputs = move || {
        [
            (Field::Data, data_input),
            (Field::Code, code_input),
            (Field::Password, password_input),
            (Field::Repeat, repeat_input),
        ]
    };
    focus(data_input);

    let request = move || {
        if busy.get_untracked() {
            return;
        }
        let who = data.get_untracked().trim().to_owned();
        if who.is_empty() {
            problem.show("empty_data", "", &inputs());
            return;
        }
        busy.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::restore_password(&who).await {
                Ok(code_sent) => {
                    let _ = sent.try_set(Some(code_sent));
                    focus(code_input);
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = busy.try_set(false);
        });
    };

    let verify = move || {
        if busy.get_untracked() {
            return;
        }
        let entered = code.get_untracked().trim().to_owned();
        let secret = password.get_untracked();
        let kind = if entered.is_empty() {
            Some("empty_code")
        } else {
            check_password(&secret, &repeat.get_untracked())
        };
        if let Some(kind) = kind {
            problem.show(kind, "", &inputs());
            return;
        }
        busy.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::restore_verify(&entered, &secret).await {
                Ok(()) => {
                    let _ = password.try_set(String::new());
                    let _ = repeat.try_set(String::new());
                    toasts.show("Пароль изменён — вы вошли", None);
                    on_done.try_run(());
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = busy.try_set(false);
        });
    };

    let resend = move || {
        resending.set(true);
        problem.clear();
        leptos::task::spawn_local(async move {
            match bridge::restore_resend().await {
                Ok(code_sent) => {
                    toasts.show("Код отправлен ещё раз", None);
                    let _ = sent.try_set(Some(code_sent));
                }
                Err(error) => problem.show(&error.kind, &error.message, &inputs()),
            }
            let _ = resending.try_set(false);
        });
    };

    view! {
        <Show
            when=move || sent.with(|value| value.is_some())
            fallback=move || view! {
                <form
                    class="sign-in"
                    novalidate=true
                    on:submit=move |event| {
                        event.prevent_default();
                        request();
                    }
                >
                    <p class="muted">
                        "Укажите никнейм или почту, к которой привязан профиль, — пришлём код."
                    </p>
                    <TextField
                        label="Никнейм или почта"
                        id="settings-restore-data"
                        value=data
                        node_ref=data_input
                        invalid=problem.invalid(Field::Data)
                        described_by=problem.described(RESTORE_ERROR)
                        autocomplete="username"
                    />
                    <p class="error sign-in-error" id=RESTORE_ERROR role="alert">
                        {move || problem.text.get()}
                    </p>
                    <button class="btn btn--primary sign-in-submit" type="submit" disabled=move || busy.get()>
                        {move || if busy.get() { "Отправляем код…" } else { "Отправить код" }}
                    </button>
                    <button class="btn btn--ghost sign-in-alt" type="button" on:click=move |_| on_back.run(())>
                        "Назад ко входу"
                    </button>
                </form>
            }
        >
            <CodeStep
                note=Signal::derive(move || {
                    sent.get()
                        .map(|sent| {
                            format!(
                                "Мы отправили код на почту профиля {}. Введите его и новый пароль.",
                                sent.to
                            )
                        })
                        .unwrap_or_default()
                })
                code=code
                code_input=code_input
                problem=problem
                error_id=RESTORE_ERROR
                code_id="settings-restore-code"
                busy=busy
                resending=resending
                submit_label="Сохранить и войти"
                on_submit=Callback::new(move |()| verify())
                on_resend=Callback::new(move |()| resend())
                on_back=on_back
            >
                <div class="field">
                    <label class="field-label" for="settings-restore-password">"Новый пароль"</label>
                    <PasswordField
                        id="settings-restore-password"
                        value=password
                        node_ref=password_input
                        invalid=problem.invalid(Field::Password)
                        described_by=problem.described(RESTORE_ERROR)
                        shown=shown
                        autocomplete="new-password"
                    />
                </div>
                <div class="field">
                    <label class="field-label" for="settings-restore-repeat">"Новый пароль ещё раз"</label>
                    <PasswordField
                        id="settings-restore-repeat"
                        value=repeat
                        node_ref=repeat_input
                        invalid=problem.invalid(Field::Repeat)
                        described_by=problem.described(RESTORE_ERROR)
                        shown=shown_repeat
                        autocomplete="new-password"
                    />
                </div>
            </CodeStep>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_before_request_name_the_field() {
        assert_eq!(check_sign_up("", "a@b", "x", "x"), Some("empty_login"));
        assert_eq!(
            check_sign_up(&"я".repeat(21), "a@b", "x", "x"),
            Some("login_too_long")
        );
        assert_eq!(
            check_sign_up("кто", "почта", "x", "x"),
            Some("email_invalid")
        );
        assert_eq!(
            check_sign_up("кто", "a@b", "x", "y"),
            Some("password_mismatch")
        );
        assert_eq!(
            check_sign_up("кто", "a@b", &"p".repeat(33), &"p".repeat(33)),
            Some("password_too_long")
        );
        assert_eq!(check_sign_up("кто", "a@b", "пароль", "пароль"), None);
    }

    #[test]
    fn server_codes_become_advice_with_field() {
        let (text, field) = auth_problem("login_taken", "");
        assert!(text.contains("придумайте другой"));
        assert_eq!(field, Some(Field::Login));
        assert_eq!(auth_problem("code_expired", "").1, Some(Field::Code));
        assert_eq!(auth_problem("profile_not_found", "").1, Some(Field::Data));
        // Незнакомое — честно с текстом ядра, без поля.
        let (text, field) = auth_problem("auth_rejected", "код 99");
        assert!(text.contains("код 99"));
        assert_eq!(field, None);
    }
}
