//! Свой профиль и приватность в настройках (`docs/SOCIAL.md`, §4).
//!
//! Каждая правка — своим ответом: аватар, статус, ник, соцсети и пароль не
//! связаны, и общая «Сохранить» заставляла бы гадать, что из пяти не
//! записалось. Что легко вернуть — статус и соцсети, — сохраняется само,
//! по уходу фокуса и Enter, с тостом «Сохранено» и откатом поля при отказе;
//! ник и пароль — действия с последствиями, у них свои кнопки (DESIGN.md,
//! «Поле ввода и переключатель»). Приватность — выбором, который пишется
//! сразу.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

use crate::bridge::{self, LoginInfo, Preferences, Profile, SocialPages};
use crate::components::{Avatar, ErrorState, PasswordField, Toasts};
use crate::icon::{Icon, IconSize};
use crate::shell::{Account, Auth};

/// Что сказать о неудачной правке профиля.
pub fn preference_problem(kind: &str, message: &str) -> String {
    match kind {
        "login_invalid" => "Такой никнейм не подходит — попробуйте другой.".into(),
        "login_taken" => "Этот никнейм уже занят — придумайте другой.".into(),
        "login_too_soon" => "Никнейм пока нельзя сменить — попробуйте позже.".into(),
        "password_invalid" => "Новый пароль не подходит — сделайте его длиннее.".into(),
        "password_current_wrong" => "Текущий пароль неверен.".into(),
        "password_mismatch" => "Пароли не совпадают — введите тот же ещё раз.".into(),
        "empty" => "Поле пустое.".into(),
        "social_invalid" => {
            let which = message.rsplit(": ").next().unwrap_or("соцсеть");
            format!("Проверьте ссылку на {which}.")
        }
        "network" => "Сервер не ответил — проверьте интернет и попробуйте ещё раз.".into(),
        _ if message.is_empty() => "Не получилось — попробуйте ещё раз.".into(),
        _ => format!("Не получилось: {message}."),
    }
}

/// Подпись «кто видит».
pub const PRIVACY: [(i32, &str); 3] = [(0, "Все"), (1, "Только друзья"), (2, "Только я")];
pub const FRIEND_REQUESTS: [(i32, &str); 2] = [(0, "Все"), (1, "Никто")];

fn input_value(event: &web_sys::Event) -> String {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|input| input.value())
        .unwrap_or_default()
}

/// Поле с подписью; `id` — уникален: экран настроек один.
#[component]
fn Line(
    #[prop(into)] label: String,
    id: &'static str,
    value: RwSignal<String>,
    #[prop(default = "text")] kind: &'static str,
    #[prop(default = "off")] autocomplete: &'static str,
    #[prop(optional)] placeholder: &'static str,
    /// Неизменяемое начало значения — «vk.com/», «t.me/»: человек вводит
    /// только имя страницы, а что получится адресом, видит сразу.
    #[prop(optional)]
    prefix: &'static str,
    /// Поле с ошибкой: красная граница и `aria-invalid`.
    #[prop(default = Signal::derive(|| false))]
    invalid: Signal<bool>,
    /// Неактивно, пока данные не пришли.
    #[prop(default = Signal::derive(|| true))]
    enabled: Signal<bool>,
    /// Сохранение по уходу фокуса: поле пишется само, без своей кнопки.
    /// Enter уводит фокус — и сохраняет тем же путём.
    #[prop(optional)]
    on_commit: Option<Callback<()>>,
    /// Действие в конце строки — «Сменить» у никнейма.
    #[prop(optional, into)]
    trailing: Option<ViewFn>,
) -> impl IntoView {
    // Строка настроек: подпись слева, значение правится на месте. Рамки
    // у значения нет — подложка проявляется под мышью и в фокусе.
    view! {
        <div class="edit-row">
            <label class="edit-row-label" for=id>{label}</label>
            <div class="edit-row-value" class:edit-row-value--invalid=move || invalid.get()>
            {(!prefix.is_empty()).then(|| view! { <span class="edit-row-prefix" aria-hidden="true">{prefix}</span> })}
            <input
                class="edit-row-input"
                aria-invalid=move || if invalid.get() { "true" } else { "false" }
                disabled=move || !enabled.get()
                id=id
                type=kind
                autocomplete=autocomplete
                autocapitalize="off"
                spellcheck="false"
                placeholder=placeholder
                prop:value=move || value.get()
                on:input=move |event| value.set(input_value(&event))
                on:blur=move |_| {
                    if let Some(commit) = on_commit {
                        commit.run(());
                    }
                }
                on:keydown=move |event: web_sys::KeyboardEvent| {
                    if on_commit.is_some() && event.key() == "Enter" {
                        event.prevent_default();
                        if let Some(input) = event
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
                        {
                            let _ = input.blur();
                        }
                    }
                }
            />
            </div>
            {trailing.map(|trailing| trailing.run())}
        </div>
    }
}

/// Кнопка правки со своим состоянием «Сохраняем…».
fn save_button(
    label: &'static str,
    busy: RwSignal<bool>,
    enabled: Signal<bool>,
    action: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="btn btn--secondary settings-save"
            type="button"
            disabled=move || busy.get() || !enabled.get()
            on:click=move |_| action()
        >
            {move || if busy.get() { "Сохраняем…" } else { label }}
        </button>
    }
}

/// Какая часть правки профиля показана: сам профиль (раздел «Профиль»)
/// или смена пароля (раздел «Аккаунт») — разделы настроек второго прохода.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProfilePart {
    Profile,
    Password,
}

/// Правка своего профиля.
#[component]
pub fn ProfileEditor(#[prop(default = ProfilePart::Profile)] part: ProfilePart) -> impl IntoView {
    let profile_part = part == ProfilePart::Profile;
    // Свёрнутые формы (DESIGN.md, «Настройки»): три поля пароля и пять
    // соцсетей раскрыты не всегда, а по своей строке «… ›».
    let password_open = RwSignal::new(false);
    let toasts = expect_context::<Toasts>();
    let account = expect_context::<Account>().0;
    let auth = expect_context::<Auth>();
    let status = RwSignal::new(String::new());
    // Записанный статус: с ним сравнивается поле при уходе фокуса, к нему же
    // поле откатывается, если ядро отказало.
    let saved_status = RwSignal::new(String::new());
    let login = RwSignal::new(String::new());
    let pages = RwSignal::new(SocialPages::default());
    let vk = RwSignal::new(String::new());
    let tg = RwSignal::new(String::new());
    let inst = RwSignal::new(String::new());
    let tt = RwSignal::new(String::new());
    let discord = RwSignal::new(String::new());
    let info = RwSignal::new(None::<LoginInfo>);
    let avatar_banned = RwSignal::new(false);
    let current = RwSignal::new(String::new());
    let next = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let shown = (
        RwSignal::new(false),
        RwSignal::new(false),
        RwSignal::new(false),
    );
    let busy = [
        RwSignal::new(false),
        RwSignal::new(false),
        RwSignal::new(false),
        RwSignal::new(false),
        RwSignal::new(false),
    ];
    let problem = RwSignal::new(String::new());
    // Ошибка ника — строкой у своей группы, а не тостом (`error-clarity`):
    // у ника своя кнопка, и ответ стоит рядом с ней. Статус и соцсети
    // сохраняются сами и при отказе откатываются — им ответ тостом.
    let login_error = RwSignal::new(String::new());
    // Какое поле пароля виновато: 0 — текущий, 1 — новый, 2 — повтор.
    let bad_password = RwSignal::new(None::<u8>);
    // Загружено ли: `None` — идёт, `Some(false)` — не загрузилось. До ответа
    // поля пусты, и «Сохранить статус» затёр бы настоящий статус пустым.
    let loaded = RwSignal::new(None::<bool>);
    let ready = Signal::derive(move || loaded.get() == Some(true));
    let current_input = NodeRef::<leptos::html::Input>::new();
    let next_input = NodeRef::<leptos::html::Input>::new();
    let repeat_input = NodeRef::<leptos::html::Input>::new();
    // FileReader зовёт обработчик позже, чем живёт стек: замыкание держим.
    let reader_hook = StoredValue::new_local(None::<Closure<dyn FnMut()>>);

    let load = move || {
        let _ = loaded.try_set(None);
        leptos::task::spawn_local(async move {
            match bridge::profile(None).await {
                Ok(view) if view.profile.is_some() => {
                    let Some(Profile {
                        status: own,
                        login: name,
                        ..
                    }) = view.profile
                    else {
                        return;
                    };
                    let own = own.unwrap_or_default();
                    let _ = saved_status.try_set(own.clone());
                    let _ = status.try_set(own);
                    let _ = login.try_set(name);
                    let _ = loaded.try_set(Some(true));
                }
                _ => {
                    let _ = loaded.try_set(Some(false));
                    return;
                }
            }
            if let Ok(found) = bridge::social_pages().await {
                let _ = vk.try_set(found.vk_page.clone());
                let _ = tg.try_set(found.tg_page.clone());
                let _ = inst.try_set(found.inst_page.clone());
                let _ = tt.try_set(found.tt_page.clone());
                let _ = discord.try_set(found.discord_page.clone());
                let _ = pages.try_set(found);
            }
            if let Ok(found) = bridge::login_info().await {
                let _ = info.try_set(Some(found));
            }
            if let Ok(found) = bridge::preferences().await {
                let _ = avatar_banned.try_set(found.is_change_avatar_banned);
            }
        });
    };
    // Смене пароля данные профиля не нужны: она пишет сама по себе.
    if profile_part {
        load();
    }

    // Отказ правки: «нужен вход» — тостом с «Войти»; ошибка ника — строкой
    // у его группы; остальное — тостом.
    let report = move |error: bridge::Failure, inline: Option<RwSignal<String>>| {
        if error.kind == "not_signed_in" {
            toasts.need_sign_in("Профиль — после входа в аккаунт");
        } else if let Some(slot) = inline {
            let _ = slot.try_set(preference_problem(&error.kind, &error.message));
        } else {
            toasts.show(
                format!(
                    "Не сохранилось. {}",
                    preference_problem(&error.kind, &error.message)
                ),
                None,
            );
        }
    };

    // Статус пишется сам по уходу фокуса — только если изменился. Пока идёт
    // запрос, второй не шлём: по его окончании поле сверяется с записанным
    // ещё раз, и правка, сделанная во время запроса, не теряется.
    let save_status = move || {
        if busy[0].get_untracked()
            || !ready.get_untracked()
            || status.get_untracked() == saved_status.get_untracked()
        {
            return;
        }
        busy[0].set(true);
        leptos::task::spawn_local(async move {
            loop {
                let (Some(text), Some(before)) =
                    (status.try_get_untracked(), saved_status.try_get_untracked())
                else {
                    return;
                };
                if text == before {
                    toasts.show("Сохранено", None);
                    break;
                }
                match bridge::set_status(&text).await {
                    Ok(()) => {
                        let _ = saved_status.try_set(text);
                    }
                    Err(error) => {
                        // Откат: поле снова показывает то, что записано.
                        let _ = status.try_set(before);
                        report(error, None);
                        break;
                    }
                }
            }
            let _ = busy[0].try_set(false);
        });
    };

    let save_login = move || {
        let name = login.get_untracked().trim().to_owned();
        if name.is_empty() {
            login_error.set(preference_problem("empty", ""));
            return;
        }
        busy[1].set(true);
        login_error.set(String::new());
        leptos::task::spawn_local(async move {
            match bridge::change_login(&name).await {
                Ok(()) => {
                    toasts.show("Никнейм изменён", None);
                    auth.changed();
                }
                Err(error) => report(error, Some(login_error)),
            }
            let _ = busy[1].try_set(false);
        });
    };

    // Соцсети уходят в ядро одним набором — так их принимает API, — но
    // сохраняются по уходу фокуса с любого из пяти полей, как статус.
    let typed_pages = move || -> Option<SocialPages> {
        Some(SocialPages {
            vk_page: vk.try_get_untracked()?.trim().to_owned(),
            tg_page: tg.try_get_untracked()?.trim().to_owned(),
            inst_page: inst.try_get_untracked()?.trim().to_owned(),
            tt_page: tt.try_get_untracked()?.trim().to_owned(),
            discord_page: discord.try_get_untracked()?.trim().to_owned(),
        })
    };
    let show_pages = move |found: &SocialPages| {
        let _ = vk.try_set(found.vk_page.clone());
        let _ = tg.try_set(found.tg_page.clone());
        let _ = inst.try_set(found.inst_page.clone());
        let _ = tt.try_set(found.tt_page.clone());
        let _ = discord.try_set(found.discord_page.clone());
    };
    let save_social = move || {
        if busy[2].get_untracked()
            || !ready.get_untracked()
            || typed_pages() == Some(pages.get_untracked())
        {
            return;
        }
        busy[2].set(true);
        leptos::task::spawn_local(async move {
            loop {
                let (Some(next_pages), Some(before)) = (typed_pages(), pages.try_get_untracked())
                else {
                    return;
                };
                if next_pages == before {
                    toasts.show("Сохранено", None);
                    break;
                }
                match bridge::set_social_pages(&next_pages).await {
                    Ok(()) => {
                        let _ = pages.try_set(next_pages);
                    }
                    Err(error) => {
                        // Откат всех пяти: ядро принимает их только вместе.
                        show_pages(&before);
                        report(error, None);
                        break;
                    }
                }
            }
            let _ = busy[2].try_set(false);
        });
    };

    let save_password = move || {
        let (old, new, again) = (
            current.get_untracked(),
            next.get_untracked(),
            repeat.get_untracked(),
        );
        let flag = move |field: u8, kind: &str| {
            problem.set(preference_problem(kind, ""));
            bad_password.set(Some(field));
            let node = [current_input, next_input, repeat_input][field as usize];
            if let Some(input) = node.get_untracked() {
                let _ = input.focus();
            }
        };
        if old.is_empty() {
            return flag(0, "empty");
        }
        if new.is_empty() {
            return flag(1, "empty");
        }
        if new != again {
            return flag(2, "password_mismatch");
        }
        busy[3].set(true);
        problem.set(String::new());
        bad_password.set(None);
        leptos::task::spawn_local(async move {
            match bridge::change_password(&old, &new).await {
                Ok(()) => {
                    // Пароли во фронте не держим дольше запроса.
                    let _ = current.try_set(String::new());
                    let _ = next.try_set(String::new());
                    let _ = repeat.try_set(String::new());
                    // Показанный пароль не переживает отправку.
                    let _ = shown.0.try_set(false);
                    let _ = shown.1.try_set(false);
                    let _ = shown.2.try_set(false);
                    toasts.show("Пароль изменён — вход сохранён", None);
                    // После успеха форма сворачивается обратно в строку.
                    let _ = password_open.try_set(false);
                }
                Err(error) => {
                    let _ = problem.try_set(preference_problem(&error.kind, &error.message));
                    let field = match error.kind.as_str() {
                        "password_current_wrong" => Some(0),
                        "password_invalid" => Some(1),
                        _ => None,
                    };
                    let _ = bad_password.try_set(field);
                }
            }
            let _ = busy[3].try_set(false);
        });
    };

    // Картинка: FileReader → base64 → ядро шлёт её формой, как оригинал.
    let pick_avatar = move |event: web_sys::Event| {
        let Some(input) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        input.set_value("");
        let Ok(reader) = web_sys::FileReader::new() else {
            return;
        };
        let (name, mime) = (file.name(), file.type_());
        let source = reader.clone();
        let hook = Closure::<dyn FnMut()>::new(move || {
            let Some(url) = source.result().ok().and_then(|value| value.as_string()) else {
                return;
            };
            let data = url
                .split_once(',')
                .map(|(_, data)| data.to_owned())
                .unwrap_or_default();
            let (name, mime) = (name.clone(), mime.clone());
            busy[4].set(true);
            leptos::task::spawn_local(async move {
                match bridge::set_avatar(&name, &mime, &data).await {
                    Ok(()) => {
                        toasts.show("Аватар обновлён", None);
                        auth.changed();
                    }
                    Err(error) => report(error, None),
                }
                let _ = busy[4].try_set(false);
            });
        });
        reader.set_onload(Some(hook.as_ref().unchecked_ref()));
        reader_hook.set_value(Some(hook));
        let _ = reader.read_as_data_url(&file);
    };

    let drop_avatar = move || {
        busy[4].set(true);
        leptos::task::spawn_local(async move {
            match bridge::delete_avatar().await {
                Ok(()) => {
                    toasts.show("Аватар убран", None);
                    auth.changed();
                }
                Err(error) => report(error, None),
            }
            let _ = busy[4].try_set(false);
        });
    };

    let login_open = Signal::derive(move || {
        ready.get() && info.get().is_none_or(|info| info.is_change_available)
    });
    let commit_social = Callback::new(move |()| save_social());
    let login_changed = Signal::derive(move || {
        login_open.get()
            && account
                .get()
                .is_none_or(|found| found.login.trim() != login.get().trim())
    });
    let pw_bad = move |field: u8| Signal::derive(move || bad_password.get() == Some(field));
    view! {
        <div class="profile-editor">
            {profile_part.then(|| view! {
            // Данные профиля ещё едут или не доехали — сказать об этом, а
            // не показывать пустые поля, которые можно «сохранить».
            {move || match loaded.get() {
                None => view! { <p class="muted" role="status">"Загрузка…"</p> }.into_any(),
                Some(false) => view! {
                    <ErrorState
                        title="Профиль не загрузился"
                        message="Проверьте интернет и попробуйте ещё раз."
                        on_retry=Callback::new(move |()| load())
                    />
                }.into_any(),
                Some(true) => ().into_any(),
            }}
            // Разделы «Профиль» и «Приватность» — теми же группами на
            // карточках, что остальные настройки (2026-11-22).
            <section class="settings-section">
            <h3 class="settings-section-title">"Аватар"</h3>
            <div class="settings-card settings-card--form">
            <div class="avatar-edit">
                {move || {
                    let found = account.get();
                    view! {
                        <Avatar
                            name=found.as_ref().map(|found| found.login.clone()).unwrap_or_default()
                            src=found.and_then(|found| found.avatar)
                            width=192
                        />
                    }
                }}
                <div class="row">
                    <Show
                        when=move || !avatar_banned.get()
                        fallback=|| view! { <span class="muted">"Менять аватар временно нельзя."</span> }
                    >
                        // Кнопка — подпись к скрытому полю файла: так её
                        // нажимают клавиатурой и мышью, а выбор файла рисует
                        // система.
                        <label class="btn btn--secondary" class:btn--busy=move || busy[4].get()>
                            {move || if busy[4].get() { "Загружаем…" } else { "Выбрать картинку" }}
                            <input class="sr-only" type="file" accept="image/png,image/jpeg,image/gif,image/webp"
                                on:change=pick_avatar />
                        </label>
                        <button class="btn btn--ghost" type="button" disabled=move || busy[4].get()
                            on:click=move |_| drop_avatar()>
                            "Убрать"
                        </button>
                    </Show>
                </div>
            </div>
            </div>
            </section>

            <section class="settings-section">
            <h3 class="settings-section-title">"О себе"</h3>
            <div class="settings-card settings-card--rows">
                <Line label="Статус" id="settings-profile-status" value=status placeholder="Пара слов о себе…"
                    enabled=ready on_commit=Callback::new(move |()| save_status()) />
                // Никнейм меняют редко и не чаще, чем разрешает сервер:
                // сохраняет кнопка в строке, а не уход фокуса.
                <Line label="Никнейм" id="settings-profile-login" value=login autocomplete="username"
                    enabled=login_open invalid=Signal::derive(move || !login_error.with(|value| value.is_empty()))
                    trailing=move || save_button("Сменить", busy[1], login_changed, save_login) />
                {move || info.get().filter(|info| !info.is_change_available && info.next_change_available_at > 0).map(|info| {
                    view! {
                        <p class="edit-row-note muted">{format!("Сменить никнейм можно с {}", crate::profile_blocks::date_words(info.next_change_available_at))}</p>
                    }
                })}
                <p class="edit-row-note error comment-error" role="alert">{move || login_error.get()}</p>
            </div>
            </section>

            // Соцсети — своей карточкой, пять строк; сохраняются по уходу
            // фокуса.
            <section class="settings-section">
            <h3 class="settings-section-title">"Соцсети"</h3>
            <div class="settings-card settings-card--rows">
                <Line label="ВКонтакте" id="settings-social-vk" value=vk prefix="vk.com/" placeholder="имя" enabled=ready on_commit=commit_social />
                <Line label="Telegram" id="settings-social-tg" value=tg prefix="t.me/" placeholder="имя" enabled=ready on_commit=commit_social />
                <Line label="Instagram" id="settings-social-inst" value=inst prefix="instagram.com/" placeholder="имя" enabled=ready on_commit=commit_social />
                <Line label="TikTok" id="settings-social-tt" value=tt prefix="tiktok.com/@" placeholder="имя" enabled=ready on_commit=commit_social />
                <Line label="Discord" id="settings-social-discord" value=discord placeholder="имя в Discord" enabled=ready on_commit=commit_social />
            </div>
            </section>
            })}

            {(!profile_part).then(|| view! {
            // «Сменить пароль ›» раскрывает три поля и кнопку на месте; после
            // успеха форма сворачивается с тостом.
            <section class="settings-section">
            <h3 class="settings-section-title">"Пароль"</h3>
            <div class="settings-card">
            <div class="settings-group">
                <button
                    class="settings-disclose"
                    type="button"
                    data-disclose="password"
                    aria-expanded=move || if password_open.get() { "true" } else { "false" }
                    on:click=move |_| password_open.update(|open| *open = !*open)
                >
                    <span>"Сменить пароль"</span>
                    <Icon name="caret-right" size=IconSize::Sm />
                </button>
                <Show when=move || password_open.get()>
            <form class="settings-group" novalidate=true on:submit=move |event| {
                event.prevent_default();
                save_password();
            }>
                <div class="field">
                    <label class="field-label" for="settings-password-current">"Текущий пароль"</label>
                    <PasswordField id="settings-password-current" value=current node_ref=current_input
                        invalid=pw_bad(0) described_by=Signal::derive(|| None::<String>)
                        shown=shown.0 />
                </div>
                <div class="field">
                    <label class="field-label" for="settings-password-new">"Новый пароль"</label>
                    <PasswordField id="settings-password-new" value=next node_ref=next_input
                        invalid=pw_bad(1) described_by=Signal::derive(|| None::<String>)
                        shown=shown.1 autocomplete="new-password" />
                </div>
                <div class="field">
                    <label class="field-label" for="settings-password-repeat">"Новый пароль ещё раз"</label>
                    <PasswordField id="settings-password-repeat" value=repeat node_ref=repeat_input
                        invalid=pw_bad(2) described_by=Signal::derive(|| None::<String>)
                        shown=shown.2 autocomplete="new-password" />
                </div>
                <p class="error sign-in-error" role="alert">{move || problem.get()}</p>
                <button class="btn btn--secondary settings-save" type="submit" disabled=move || busy[3].get()>
                    {move || if busy[3].get() { "Меняем…" } else { "Сменить пароль" }}
                </button>
            </form>
                </Show>
            </div>
            </div>
            </section>
            })}
        </div>
    }
}

/// Приватность, инкогнито и чёрный список.
#[component]
pub fn PrivacySettings() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let prefs = RwSignal::new(None::<Preferences>);
    let prefs_failed = RwSignal::new(false);
    let blocked = RwSignal::new(Vec::<Profile>::new());
    // Чёрный список: `None` — грузится, `Some(false)` — не загрузился.
    // Пока не ответил, «Никого» было бы неправдой.
    let blocked_state = RwSignal::new(None::<bool>);
    let blocked_page = RwSignal::new(0_i64);
    let blocked_more = RwSignal::new(false);
    let load_prefs = move || {
        let _ = prefs_failed.try_set(false);
        leptos::task::spawn_local(async move {
            match bridge::preferences().await {
                Ok(found) => {
                    let _ = prefs.try_set(Some(found));
                }
                Err(_) => {
                    let _ = prefs_failed.try_set(true);
                }
            }
        });
    };
    let load_blocked = move |reset: bool| {
        if reset {
            let _ = blocked.try_set(Vec::new());
            let _ = blocked_page.try_set(0);
        }
        let _ = blocked_state.try_set(None);
        let next = blocked_page.get_untracked();
        leptos::task::spawn_local(async move {
            match bridge::blocklist(next).await {
                Ok(page) => {
                    let _ = blocked.try_update(|list| list.extend(page.content));
                    let _ = blocked_more.try_set(page.has_more);
                    let _ = blocked_page.try_set(next + 1);
                    let _ = blocked_state.try_set(Some(true));
                }
                Err(_) => {
                    let _ = blocked_state.try_set(Some(false));
                }
            }
        });
    };
    load_prefs();
    load_blocked(true);

    // Пишется сразу, оптимистично: выбор виден, по ошибке — назад.
    let set = move |field: &'static str, value: i32| {
        let Some(before) = prefs.get_untracked() else {
            return;
        };
        let mut after = before.clone();
        match field {
            "counts" => after.privacy_counts = value,
            "stats" => after.privacy_stats = value,
            "social" => after.privacy_social = value,
            _ => after.privacy_friend_requests = value,
        }
        prefs.set(Some(after));
        leptos::task::spawn_local(async move {
            if let Err(error) = bridge::set_privacy(field, value).await {
                let _ = prefs.try_set(Some(before));
                toasts.failure("Не сохранилось", &error);
            }
        });
    };

    let incognito = move || {
        let Some(mut now) = prefs.get_untracked() else {
            return;
        };
        now.is_incognito = !now.is_incognito;
        let on = now.is_incognito;
        prefs.set(Some(now));
        leptos::task::spawn_local(async move {
            match bridge::toggle_incognito().await {
                Ok(()) => toasts.show(
                    if on {
                        "Инкогнито включено"
                    } else {
                        "Инкогнито выключено"
                    },
                    None,
                ),
                Err(error) => {
                    let _ = prefs.try_update(|prefs| {
                        if let Some(prefs) = prefs {
                            prefs.is_incognito = !on;
                        }
                    });
                    toasts.failure("Не сохранилось", &error);
                }
            }
        });
    };

    let unblock = move |id: i64| {
        leptos::task::spawn_local(async move {
            match bridge::set_blocked(id, false).await {
                Ok(()) => {
                    let _ = blocked.try_update(|list| list.retain(|profile| profile.id != id));
                    toasts.show("Профиль разблокирован", None);
                }
                Err(error) => toasts.failure("Не получилось", &error),
            }
        });
    };

    let choice = move |field: &'static str,
                       label: &'static str,
                       id: &'static str,
                       options: &'static [(i32, &'static str)]| {
        let current = move || {
            prefs.get().map(|prefs| match field {
                "counts" => prefs.privacy_counts,
                "stats" => prefs.privacy_stats,
                "social" => prefs.privacy_social,
                _ => prefs.privacy_friend_requests,
            })
        };
        // Без `<select>` (DESIGN.md, «Поле ввода и переключатель»): строка
        // «название — значение ›», выбор — меню или список на телефоне.
        view! {
            <crate::settings::ChoiceRow
                id=id
                label=label
                options=Signal::derive(move || {
                    options.iter().map(|(value, name)| (value.to_string(), (*name).to_string())).collect()
                })
                value=Signal::derive(move || current().map(|value| value.to_string()).unwrap_or_default())
                disabled=Signal::derive(move || prefs.with(|value| value.is_none()))
                on_pick=Callback::new(move |picked: String| {
                    if let Ok(value) = picked.parse::<i32>() {
                        set(field, value);
                    }
                })
            />
        }
    };

    view! {
        <div class="profile-editor">
            <section class="settings-section">
            <h3 class="settings-section-title">"Кто что видит"</h3>
            <div class="settings-card">
            {choice("stats", "Кто видит статистику, оценки и историю", "settings-privacy-stats", &PRIVACY)}
            {choice("counts", "Кто видит комментарии, коллекции и друзей", "settings-privacy-counts", &PRIVACY)}
            {choice("social", "Кто видит соцсети", "settings-privacy-social", &PRIVACY)}
            {choice("friend_requests", "Кто может звать в друзья", "settings-privacy-friends", &FRIEND_REQUESTS)}
            </div>
            </section>
            <Show when=move || prefs_failed.get()>
                <ErrorState
                    title="Настройки приватности не загрузились"
                    message="Проверьте интернет и попробуйте ещё раз."
                    on_retry=Callback::new(move |()| load_prefs())
                />
            </Show>
            // Тот же переключатель, что у остальных настроек (`.switch`).
            <section class="settings-section">
            <h3 class="settings-section-title">"Присутствие"</h3>
            <div class="settings-card">
            <crate::settings::Toggle
                name="incognito"
                label="Режим инкогнито"
                hint="Скрывает онлайн и время последнего визита."
                checked=Signal::derive(move || prefs.get().is_some_and(|prefs| prefs.is_incognito))
                on_change=Callback::new(move |_| incognito())
            />
            </div>
            </section>

            <section class="settings-section">
            <h3 class="settings-section-title">"Чёрный список"</h3>
            <div class="settings-card settings-card--list">
                {move || match blocked_state.get() {
                    None => view! { <p class="muted" role="status">"Загрузка…"</p> }.into_any(),
                    Some(false) => view! {
                        <ErrorState
                            title="Чёрный список не загрузился"
                            message="Проверьте интернет и попробуйте ещё раз."
                            on_retry=Callback::new(move |()| load_blocked(false))
                        />
                    }.into_any(),
                    Some(true) if blocked.with(|value| value.is_empty()) => view! {
                        <p class="muted">"Никого. Заблокировать можно на странице профиля."</p>
                    }.into_any(),
                    Some(true) => ().into_any(),
                }}
                <ul class="friend-request-list">
                    <For each=move || blocked.get() key=|profile| profile.id children=move |profile| {
                        let id = profile.id;
                        view! {
                            <li class="friend-request">
                                <span class="friend-request-who">
                                    <Avatar name=profile.login.clone() src=profile.avatar.clone() width=72 />
                                    <span>{profile.login.clone()}</span>
                                </span>
                                <button class="btn btn--ghost" type="button" on:click=move |_| unblock(id)>"Разблокировать"</button>
                            </li>
                        }
                    } />
                </ul>
                <crate::components::LoadMore
                    more=Signal::derive(move || blocked_more.get() && blocked_state.get() == Some(true))
                    loading=Signal::derive(|| false)
                    on_more=Callback::new(move |()| load_blocked(false))
                />
            </div>
            </section>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_problems_name_the_fix() {
        assert!(preference_problem("login_taken", "").contains("другой"));
        assert_eq!(
            preference_problem("social_invalid", "неверная ссылка: Telegram"),
            "Проверьте ссылку на Telegram."
        );
        assert_eq!(
            preference_problem("password_current_wrong", ""),
            "Текущий пароль неверен."
        );
    }
}
