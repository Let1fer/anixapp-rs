//! Настройки: аккаунт, воспроизведение, оформление, загрузки.
//!
//! Секциями и в читаемой ширине: настройки читают, а не сканируют.
//! Каждая правка уходит в ядро сразу — «Сохранить» тут не нужно, отменять
//! нечего, а забытая кнопка теряет изменения.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::bridge::{self, Settings as CoreSettings};
use crate::components::{ButtonKind, MenuButton, MenuItem, PasswordField, Segmented, Toasts};
use crate::icon::{Icon, IconSize};
use crate::nav::{Nav, Tab};
use crate::shell::{Auth, Theme};

// ── «открыть вход» ────────────────────────────────────────────────────────

thread_local! {
    /// Счётчик просьб «открыть вход». Сигнал без владельца (`Arc`): его
    /// трогают до того, как экран настроек впервые смонтирован, а экран
    /// живёт до конца сессии (ADR-011) — ни контекст, ни владелец тут не
    /// нужны. Счётчик, а не флаг: вторая просьба подряд обязана сработать,
    /// а флаг, оставшийся `true`, её бы не заметил.
    static SIGN_IN_REQUEST: ArcRwSignal<u32> = ArcRwSignal::new(0);
    /// Просьба открыть не вход, а регистрацию («Создать аккаунт» в
    /// приглашении). Флаг читается вместе со счётчиком входа.
    static SIGN_UP_WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Как `open_sign_in`, только сразу на форме регистрации.
pub fn open_sign_up(nav: Nav) {
    SIGN_UP_WANTED.with(|wanted| wanted.set(true));
    open_sign_in(nav);
}

/// Открывает настройки с фокусом в поле логина.
///
/// Одна дорога ко входу для всех: «Войти» в пустом состоянии списков,
/// коллекций и профиля, кнопка в шапке десктопа. Человек нажал «Войти» —
/// значит, следующее, что он сделает, это напечатает логин, и курсор
/// обязан уже стоять там (`focus-management`).
///
/// Стек настроек сначала возвращается к корню: на нём мог остаться
/// релиз, открытый из настроек, и тогда формы входа не видно вовсе.
/// Если вход уже выполнен, поля нет, и просто открываются настройки.
pub fn open_sign_in(nav: Nav) {
    SIGN_IN_REQUEST.with(|request| request.update(|count| *count += 1));
    nav.select(Tab::Settings);
    if nav.nested() {
        nav.select(Tab::Settings);
    }
}

/// Что сказать после неудачного входа: причина и как исправить
/// (`error-clarity`), и в какое поле вернуть курсор (`focus-management`:
/// без сводки ошибок — в первое неверное поле).
///
/// Сервер различает неверный логин и неверный пароль (коды 2 и 3,
/// `anix_api::SignInError`), и ядро отдаёт их разными `kind` — поэтому
/// ответ бывает точным, а не «логин или пароль неверны».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInField {
    Login,
    Password,
}

pub fn sign_in_problem(kind: &str, message: &str) -> (String, SignInField) {
    match kind {
        "empty_login" => ("Введите логин или почту.".into(), SignInField::Login),
        "empty_password" => ("Введите пароль.".into(), SignInField::Password),
        "invalid_login" => (
            "Такого логина или почты нет. Проверьте написание — или войдите по почте, \
             если регистрировались с ней."
                .into(),
            SignInField::Login,
        ),
        "invalid_password" => (
            "Пароль не подходит к этому аккаунту. Проверьте раскладку и Caps Lock — \
             или нажмите на глаз, чтобы увидеть, что напечатано."
                .into(),
            SignInField::Password,
        ),
        "network" => (
            "Сервер не ответил. Проверьте подключение к интернету и нажмите «Войти» ещё раз."
                .into(),
            SignInField::Login,
        ),
        _ => {
            let reason = message.trim();
            let text = if reason.is_empty() {
                "Вход не удался. Нажмите «Войти» ещё раз через минуту.".to_string()
            } else {
                format!("Вход не удался: {reason}. Нажмите «Войти» ещё раз через минуту.")
            };
            (text, SignInField::Login)
        }
    }
}

/// `id` текста ошибки входа: на него ссылаются оба поля.
const SIGN_IN_ERROR: &str = "settings-sign-in-error";

/// Переводит фокус в поле, когда оно уже показано.
///
/// Микрозадачей, а не сразу: экран настроек в этот момент мог ещё не
/// получить `display` (эффект переключения стека отрабатывает в том же
/// обновлении), а фокус на невидимом поле молча теряется. Не rAF: у
/// перекрытого окна кадры не идут (CLAUDE.md).
///
/// Микрозадача **вложенная**: показ экрана сам ставит микрозадачу
/// `nav::restore`, и она возвращает фокус туда, где он был при уходе, —
/// а без сохранённого места кладёт его на сам экран. Замер самопроверки:
/// одиночная микрозадача ставила фокус в логин, а следом `restore`
/// переносил его на `section.screen`. Вложенная выполняется после
/// всех микрозадач, поставленных в том же обновлении.
fn focus_input(node: NodeRef<leptos::html::Input>, select: bool) {
    queue_microtask(move || {
        queue_microtask(move || {
            if let Some(input) = node.get_untracked() {
                let _ = input.focus();
                if select {
                    input.select();
                }
            }
        });
    });
}

/// Каретка — туда, с чего начинается вход: в поле логина, а где на месте
/// формы стоит вход по QR — на кнопку «Войти по паролю», которая её
/// показывает. Поле логина при этом в разметке (форма лежит под кодом,
/// `inert`), поэтому решает сигнал, а не наличие узла.
fn focus_sign_in(
    login: NodeRef<leptos::html::Input>,
    reveal: NodeRef<leptos::html::Button>,
    qr_first: Signal<bool>,
) {
    queue_microtask(move || {
        queue_microtask(move || {
            if qr_first.try_get_untracked().unwrap_or(false)
                && let Some(button) = reveal.get_untracked()
            {
                let _ = button.focus();
                return;
            }
            if let Some(input) = login.get_untracked() {
                let _ = input.focus();
            }
        });
    });
}

/// Возврат к коду: фокус — на первую кнопку блока QR, чтобы он не остался
/// на спрятанной форме (`inert` его не отдаёт, и он упал бы на `body`).
fn focus_first_button(pane: NodeRef<leptos::html::Div>) {
    queue_microtask(move || {
        queue_microtask(move || {
            let Some(pane) = pane.get_untracked() else {
                return;
            };
            if let Ok(Some(found)) = pane.query_selector("button")
                && let Ok(button) = found.dyn_into::<web_sys::HtmlElement>()
            {
                let _ = button.focus();
            }
        });
    });
}

/// Какая форма раздела «Аккаунт» открыта.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthMode {
    SignIn,
    SignUp,
    Restore,
}

/// Темы. Значения совпадают с теми, что понимает ядро.
const THEMES: [(&str, &str); 4] = [
    ("auto", "Как в системе"),
    ("dark", "Тёмная"),
    ("light", "Светлая"),
    ("amoled", "Чёрная"),
];

/// Клавиши для раздела «Клавиши»: группа → (что делает, клавиши).
/// Сверено с `player::rules::key_action` и `shell` (обработчик окна):
/// правишь там — правь и здесь. «⌘» на Windows — Ctrl.
type KeyRow = (&'static str, &'static [&'static str]);
const KEY_GROUPS: [(&str, &[KeyRow]); 2] = [
    (
        "Плеер",
        &[
            ("Пауза и пуск", &["Пробел", "или", "K"]),
            ("На 5 секунд назад и вперёд", &["←", "→"]),
            ("На 10 секунд назад и вперёд", &["J", "L"]),
            ("Громкость", &["↑", "↓"]),
            ("Без звука", &["M"]),
            ("Полный экран", &["F"]),
            ("Пропустить заставку", &["S"]),
            (
                "Следующая и предыдущая серия",
                &["Shift", "N", "или", "Shift", "P"],
            ),
            (
                "Скорость медленнее и быстрее",
                &["Shift", ",", "или", "Shift", "."],
            ),
            ("Кадр назад и вперёд", &[",", "."]),
            ("К десятой доле серии", &["0", "…", "9"]),
            ("В начало и в конец", &["Home", "End"]),
        ],
    ),
    (
        "Приложение",
        &[
            ("Поиск", &["⌘", "K"]),
            ("Назад", &["⌘", "[", "или", "Alt", "←"]),
            ("Раздел по номеру", &["⌘", "1", "…", "9"]),
            ("Настройки", &["⌘", ","]),
        ],
    ),
];

/// Качество по умолчанию. Резолвер выберет ближайшее доступное.
const QUALITIES: [(u32, &str); 4] = [
    (2160, "2160p"),
    (1080, "1080p"),
    (720, "720p"),
    (480, "480p"),
];

/// Название открытого раздела настроек для строки шапки на телефоне
/// (`shell::Header`); `None` — список разделов или окно шире телефона.
#[derive(Clone, Copy)]
pub struct PartTitle(pub RwSignal<Option<&'static str>>);

#[component]
pub fn SettingsScreen() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let nav = expect_context::<Nav>();
    let auth = expect_context::<Auth>();
    // Тема живёт в оболочке: её сигнал и красит окно (`shell.rs`).
    let theme = expect_context::<Theme>().0;

    let settings = RwSignal::new(CoreSettings::default());
    // Поведение (фаза G): плеер, вкладки при запуске, память озвучки,
    // кэш картинок, версия. Пока ответа нет, раздел не рисуем — иначе
    // мелькнули бы значения по умолчанию.
    let player = RwSignal::new(None::<bridge::PlayerSettings>);
    let behaviour = RwSignal::new(None::<bridge::Behaviour>);
    let cache = RwSignal::new(None::<bridge::CacheUsage>);
    let version = RwSignal::new(String::new());
    let catalog_tabs = RwSignal::new(Vec::<(String, String)>::new());
    let clearing = RwSignal::new(false);
    // Платформа от ядра (ADR-002). Пока ответа нет, настольный раздел не
    // рисуем: на телефоне он мелькнул бы и пропал.
    let platform = RwSignal::new(None::<String>);
    leptos::task::spawn_local(async move {
        if let Ok(name) = bridge::platform().await {
            let _ = platform.try_set(Some(name));
        }
    });
    let desktop = move || platform.get().is_some_and(|name| desktop_platform(&name));
    // Вход по QR с телефона (строка 16 макета v11): есть ли он на этой
    // платформе, решает ядро — на мобильных нет. Пока ответа нет, способов
    // входа не рисуем: форма мелькнула бы на месте кода.
    let qr_available = RwSignal::new(None::<bool>);
    leptos::task::spawn_local(async move {
        let found = bridge::qr_sign_in_available().await.unwrap_or(false);
        let _ = qr_available.try_set(Some(found));
    });
    // Где первым способом стоит QR, форма пароля встаёт на его место по
    // кнопке «Войти по паролю», а «Войти по QR-коду» возвращает код.
    let password_open = RwSignal::new(false);
    let reveal_button = NodeRef::<leptos::html::Button>::new();
    let qr_pane = NodeRef::<leptos::html::Div>::new();
    let qr_first = Signal::derive(move || qr_available.get() == Some(true) && !password_open.get());
    let account = RwSignal::new(None::<String>);
    let account_avatar = RwSignal::new(None::<String>);
    let login = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let signing = RwSignal::new(false);
    let failure = RwSignal::new(String::new());
    // Какое поле виновато в ошибке: ему `aria-invalid` и фокус.
    let culprit = RwSignal::new(None::<SignInField>);
    let shown = RwSignal::new(false);
    let login_input = NodeRef::<leptos::html::Input>::new();
    let password_input = NodeRef::<leptos::html::Input>::new();
    // Вход, регистрация или восстановление пароля — одна форма за раз.
    let mode = RwSignal::new(AuthMode::SignIn);

    // Поправил поле — ошибка про него ушла: висящее «введите пароль» над
    // уже введённым паролем врёт (`inline-validation`). Сравниваем с тем,
    // что было в полях при ошибке, а не «поле менялось»: эффект
    // отрабатывает позже клика, и правка, сделанная в том же такте до
    // «Войти», стёрла бы только что показанную ошибку.
    let failed_with = StoredValue::new((String::new(), String::new()));
    Effect::new(move |_| {
        let now = (login.get(), password.get());
        if culprit.with_untracked(|value| value.is_some())
            && failed_with.with_value(|was| *was != now)
        {
            failure.set(String::new());
            culprit.set(None);
        }
    });

    // Просьба «открыть вход» (`open_sign_in`). Экран может быть скрыт в
    // момент просьбы, поэтому ждём, пока он станет показанным: фокус на
    // поле в `display: none` теряется молча. Обработанную просьбу
    // запоминаем, иначе каждый возврат в настройки снова хватал бы фокус.
    let active = crate::screen::is_active();
    let request = SIGN_IN_REQUEST.with(Clone::clone);
    let handled = StoredValue::new(0_u32);
    Effect::new(move |_| {
        let wanted = request.get();
        if wanted == handled.get_value() || !active.get() {
            return;
        }
        handled.set_value(wanted);
        if SIGN_UP_WANTED.with(|wanted| wanted.replace(false)) {
            mode.set(AuthMode::SignUp);
            return;
        }
        mode.set(AuthMode::SignIn);
        focus_sign_in(login_input, reveal_button, qr_first);
    });

    // Скачанное на диске — серий и байт: строка «Загрузки» в «Данных».
    let downloaded = RwSignal::new(None::<(usize, u64)>);
    let read_cache = move || {
        leptos::task::spawn_local(async move {
            if let Ok(usage) = bridge::image_cache_usage().await {
                let _ = cache.try_set(Some(usage));
            }
            if let Ok(found) = bridge::library().await {
                let bytes = found.iter().map(|item| item.bytes).sum();
                let _ = downloaded.try_set(Some((found.len(), bytes)));
            }
        });
    };
    // Кэш растёт, пока человек листает каталог: размер перечитываем при
    // каждом возврате на экран, а не один раз (экраны не размонтируются).
    Effect::new(move |_| {
        if active.get() {
            read_cache();
        }
    });

    let read = move || {
        leptos::task::spawn_local(async move {
            if let Ok(loaded) = bridge::settings().await {
                let _ = settings.try_set(loaded);
            }
            if let Ok(setup) = bridge::player_setup().await {
                let _ = player.try_set(Some(setup.settings));
            }
            if let Ok(loaded) = bridge::behaviour().await {
                let _ = behaviour.try_set(Some(loaded));
            }
            if let Ok(tabs) = bridge::catalog_tabs().await {
                let _ =
                    catalog_tabs.try_set(tabs.into_iter().map(|tab| (tab.id, tab.label)).collect());
            }
            if let Ok(found) = bridge::app_version().await {
                let _ = version.try_set(found);
            }
            let found = bridge::current_account().await.ok().flatten();
            let _ = account_avatar.try_set(found.as_ref().and_then(|found| found.avatar.clone()));
            let _ = account.try_set(found.map(|found| found.login));
        });
    };
    Effect::new(move |previous: Option<()>| {
        if previous.is_none() {
            read();
        }
    });
    bridge::on_event("auth://ready", move |_| read());
    // Регистрация или смена пароля прошла. Колбэк создан здесь, а не под
    // `<Show>` формы: форму могут снять («Назад ко входу») раньше, чем
    // придёт ответ, и колбэк, живущий у неё, ушёл бы вместе с ней — аккаунт
    // создан, а интерфейс об этом не узнал.
    let on_auth_done = Callback::new(move |()| {
        mode.set(AuthMode::SignIn);
        read();
        auth.changed();
    });
    // Вход по QR подтверждён на телефоне: ядро токен уже запомнило —
    // дальше то же, что после входа по паролю.
    let qr_state = crate::qr_sign_in::watch(move || {
        toasts.show("Вы вошли", None);
        read();
        auth.changed();
    });

    let sign_in = move || {
        if signing.get_untracked() {
            return;
        }
        let name = login.get_untracked().trim().to_string();
        let secret = password.get_untracked();
        // Пустое поле ловим до запроса: сервер ответил бы «неверный
        // логин», и это было бы неправдой.
        let empty = if name.is_empty() {
            Some("empty_login")
        } else if secret.is_empty() {
            Some("empty_password")
        } else {
            None
        };
        let fail = move |kind: &str, message: &str| {
            let (text, field) = sign_in_problem(kind, message);
            let _ = failed_with.try_set_value((login.get_untracked(), password.get_untracked()));
            let _ = failure.try_set(text);
            let _ = culprit.try_set(Some(field));
            match field {
                SignInField::Login => focus_input(login_input, false),
                // Неверный пароль выделяем целиком: его перепечатывают, а не
                // правят по букве.
                SignInField::Password => focus_input(password_input, true),
            }
        };
        if let Some(kind) = empty {
            fail(kind, "");
            return;
        }
        signing.set(true);
        failure.set(String::new());
        culprit.set(None);
        leptos::task::spawn_local(async move {
            match bridge::sign_in(&name, &secret).await {
                Ok(_) => {
                    // Пароль в памяти фронта не держим ни секунды дольше,
                    // чем нужно на запрос; показанный — прячем обратно.
                    let _ = password.try_set(String::new());
                    let _ = shown.try_set(false);
                    toasts.show("Вы вошли", None);
                    read();
                    // Личные экраны открыты и не размонтируются (ADR-011):
                    // без шины профиль так и остался бы с «Нужен вход».
                    auth.changed();
                }
                Err(error) => fail(&error.kind, &error.message),
            }
            let _ = signing.try_set(false);
        });
    };

    // Настройки плеера пишутся целиком: ядро возвращает то, что записало
    // (скорость и шаг «+N с» оно приводит к допустимым).
    let save_player = move |edit: Box<dyn FnOnce(&mut bridge::PlayerSettings)>| {
        let Some(mut next) = player.get_untracked() else {
            return;
        };
        edit(&mut next);
        player.set(Some(next.clone()));
        leptos::task::spawn_local(async move {
            if let Ok(saved) = bridge::set_player_settings(&next).await {
                let _ = player.try_set(Some(saved));
            }
        });
    };
    let save_behaviour = move |edit: Box<dyn FnOnce(&mut bridge::Behaviour)>| {
        let Some(mut next) = behaviour.get_untracked() else {
            return;
        };
        edit(&mut next);
        behaviour.set(Some(next.clone()));
        leptos::task::spawn_local(async move {
            if bridge::set_behaviour(&next).await.is_err() {
                toasts.show("Не сохранилось — попробуйте ещё раз", None);
            }
        });
    };
    let clear_cache = move || {
        if clearing.get_untracked() {
            return;
        }
        clearing.set(true);
        leptos::task::spawn_local(async move {
            match bridge::clear_image_cache().await {
                Ok(usage) => {
                    let _ = cache.try_set(Some(usage));
                    toasts.show("Кэш картинок очищен", None);
                }
                Err(error) => toasts.failure("Не очистился", &error),
            }
            let _ = clearing.try_set(false);
        });
    };

    let sign_out = move || {
        leptos::task::spawn_local(async move {
            let _ = bridge::sign_out().await;
            toasts.show("Вышли из аккаунта", None);
            read();
            // Выход — та же смена входа: чужие списки и оценки с экранов
            // обязаны уйти сразу, а не к следующему запуску.
            auth.changed();
        });
    };

    // Разделы (DESIGN.md, «Настройки»; решение 2026-11-10): на телефоне —
    // список разделов, раздел открывается страницей; от 720 px — две
    // колонки: навигация слева, один раздел справа. Открытый раздел
    // помнится до перезапуска: экран не размонтируется (ADR-011).
    let narrow = crate::catalog::media_signal(crate::catalog::PHONE_QUERY);
    let open_part = RwSignal::new(None::<Part>);
    let signed_in = Signal::derive(move || account.with(|value| value.is_some()));
    let shown_part = Signal::derive(move || {
        open_part
            .get()
            .filter(|part| parts(signed_in.get(), desktop()).contains(part))
            .unwrap_or(Part::Account)
    });
    let showing = move |part: Part| {
        shown_part.get() == part && (!narrow.get() || open_part.with(|value| value.is_some()))
    };
    // «Войти» откуда угодно открывает «Аккаунт» (`open_sign_in`).
    // Раздел, выбранный на десктопе, не становится открытой страницей при
    // сужении окна: на телефон приходим к списку разделов.
    Effect::new(move |previous: Option<bool>| {
        let now = narrow.get();
        if previous == Some(false) && now {
            open_part.set(None);
        }
        now
    });
    let asked = SIGN_IN_REQUEST.with(Clone::clone);
    Effect::new(move |_| {
        if asked.get() > 0 {
            open_part.set(Some(Part::Account));
        }
    });
    // На телефоне открытый раздел называет строка шапки — «← Воспроизведение»
    // на месте «← Настройки», а своей стрелки у страницы не видно: её
    // кнопка `data-back-step` остаётся в разметке, и стрелка шапки
    // нажимает её (`nav::press_back_step`). Две стрелки подряд вели в одно
    // и то же место.
    if let Some(PartTitle(title)) = use_context::<PartTitle>() {
        Effect::new(move |_| {
            let now = open_part
                .get()
                .filter(|_| narrow.get())
                .map(|_| shown_part.get().title());
            title.set(now);
        });
    }
    let choose = move |part: Part| {
        open_part.set(Some(part));
        if narrow.get_untracked() {
            queue_microtask(|| {
                if let Some(screen) = crate::nav::active_screen() {
                    screen.set_scroll_top(0);
                }
            });
        }
    };

    view! {
        // Строки «Загрузки» здесь больше нет: раздел живёт значком в шапке
        // телефона рядом с шестернёй (`shell::Header`) и пунктом бокового
        // меню под мышью.
        <div class="settings" class:settings--page=move || narrow.get() && open_part.with(|value| value.is_some())>
            <Show when=move || !narrow.get()>
                <nav class="settings-nav" aria-label="Разделы настроек">
                    <h2 class="settings-nav-title">"Настройки"</h2>
                    {move || {
                        parts(signed_in.get(), desktop())
                            .into_iter()
                            .map(|part| {
                                view! {
                                    <button
                                        class="settings-nav-item"
                                        type="button"
                                        data-part=part.id()
                                        aria-current=move || (shown_part.get() == part).then_some("page")
                                        on:click=move |_| choose(part)
                                    >
                                        <Icon name=part.icon() size=IconSize::Lg />
                                        <span class="settings-row-text">
                                            <span class="settings-row-title">{part.title()}</span>
                                            <span class="settings-row-lead">{part.lead()}</span>
                                        </span>
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </nav>
            </Show>

            // Телефон: корень — список разделов, полей на нём нет.
            <Show when=move || narrow.get() && open_part.with(|value| value.is_none())>
                <div class="settings-rows">
                    {move || {
                        parts(signed_in.get(), desktop())
                            .into_iter()
                            .map(|part| {
                                view! {
                                    <button
                                        class="settings-row"
                                        type="button"
                                        data-part=part.id()
                                        on:click=move |_| choose(part)
                                    >
                                        <span class="settings-row-icon" aria-hidden="true">
                                            <Icon name=part.icon() size=IconSize::Lg />
                                        </span>
                                        // Подпись под именем раздела говорит, что
                                        // внутри: строка списка, а не карточка с
                                        // кареткой (сравнение с оригиналом, 6).
                                        <span class="settings-row-text">
                                            <span class="settings-row-title">{part.title()}</span>
                                            <span class="settings-row-lead">{part.lead()}</span>
                                        </span>
                                        <span class="settings-row-go" aria-hidden="true">
                                            <Icon name="caret-right" size=IconSize::Lg />
                                        </span>
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </Show>

            <Show when=move || !narrow.get() || open_part.with(|value| value.is_some())>
                <div class="settings-body">
                    // На телефоне — шаг «назад» к списку разделов: системная
                    // «назад», жест и стрелка шапки сперва закрывают раздел
                    // (`data-back-step`, как страница серий).
                    <Show
                        when=move || narrow.get()
                        // Имя раздела и одна фраза о нём: по строке под
                        // заголовком видно, туда ли попал, не читая
                        // группы.
                        fallback=move || view! {
                            <div class="settings-part-head">
                                <h2 class="settings-part-title">{move || shown_part.get().title()}</h2>
                                <p class="settings-part-lead">
                                    {move || {
                                        // Без входа и с кодом на экране подпись говорит,
                                        // зачем входить (макет v11, строка 16).
                                        if shown_part.get() == Part::Account
                                            && !signed_in.get()
                                            && qr_available.get() == Some(true)
                                        {
                                            "Списки, избранное и профиль — после входа."
                                        } else {
                                            shown_part.get().lead()
                                        }
                                    }}
                                </p>
                            </div>
                        }
                    >
                        // Стрелки не видно: раздел и «назад» — в строке
                        // шапки (`PartTitle`), а она нажимает эту кнопку.
                        <button
                            class="settings-back"
                            type="button"
                            data-back-step=""
                            aria-label="Назад к разделам"
                            on:click=move |_| open_part.set(None)
                        ></button>
                    </Show>

                    <Show when=move || showing(Part::Account)>
                        <Show when=move || account.with(|value| value.is_some())>
                            // Кто вошёл и «Выйти» — одной строкой группы:
                            // действие рядом с тем, к чему оно относится.
                            // Аватар, логин и действия: «Профиль» ведёт на
                            // свою страницу, «Выйти» — рядом с тем, из чего
                            // выходят.
                            <div class="settings-account" data-setting="account">
                                {move || view! {
                                    <crate::components::Avatar
                                        name=account.get().unwrap_or_default()
                                        src=account_avatar.get()
                                        width=128
                                    />
                                }}
                                <div class="settings-account-text">
                                    <span class="settings-account-login">{move || account.get().unwrap_or_default()}</span>
                                    <span class="settings-account-hint">"Вы вошли в аккаунт Anixart"</span>
                                </div>
                                <div class="settings-account-actions">
                                    <button class="btn btn--secondary" type="button" on:click=move |_| nav.select(Tab::Profile)>
                                        "Профиль"
                                    </button>
                                    <button
                                        class="btn btn--ghost settings-sign-out"
                                        type="button"
                                        on:click=move |_| sign_out()
                                    >
                                        "Выйти"
                                    </button>
                                </div>
                            </div>
                            <crate::account::ProfileEditor part=crate::account::ProfilePart::Password />
                        </Show>
                <Show when=move || account.with(|value| value.is_none()) && mode.get() == AuthMode::SignUp>
                    <crate::register::SignUpForm
                        on_done=on_auth_done
                        on_back=Callback::new(move |()| {
                            mode.set(AuthMode::SignIn);
                            // Шли паролем — к форме пароля и возвращаемся.
                            password_open.set(true);
                            focus_input(login_input, false);
                        })
                    />
                </Show>
                <Show when=move || account.with(|value| value.is_none()) && mode.get() == AuthMode::Restore>
                    <crate::register::RestoreForm
                        on_done=on_auth_done
                        on_back=Callback::new(move |()| {
                            mode.set(AuthMode::SignIn);
                            // Шли паролем — к форме пароля и возвращаемся.
                            password_open.set(true);
                            focus_input(login_input, false);
                        })
                    />
                </Show>

                <Show when=move || account.with(|value| value.is_none()) && mode.get() == AuthMode::SignIn>
                    // Способов входа два, а место одно (строка 16 макета v11):
                    // на немобильных платформах первым стоит вход по QR с
                    // телефона, и форма пароля встаёт на его место, а не под
                    // ним. Обе створки лежат в одной ячейке сетки: высота —
                    // по большей, смена не двигает раздел, а спрятанная
                    // створка `inert` и опрос QR при ней стоит. На мобильных
                    // QR нет — только форма. Пока ядро не ответило, способов
                    // не рисуем: форма мелькнула бы на месте кода.
                    <Show when=move || qr_available.get().is_some()>
                    <div class="sign-in-ways">
                    <Show when=move || qr_available.get() == Some(true)>
                        <div
                            class="sign-in-way"
                            class:sign-in-way--off=move || password_open.get()
                            data-sign-in-way="qr"
                            inert=move || password_open.get()
                            node_ref=qr_pane
                        >
                            <crate::qr_sign_in::QrSignIn
                                state=qr_state
                                shown=Signal::derive(move || !password_open.get())
                            />
                            <div class="sign-in-reveal">
                                <div class="sign-in-reveal-text">
                                    <span class="sign-in-reveal-title">"Войти по паролю"</span>
                                    <span class="sign-in-reveal-lead">"Логин или почта и пароль от Anixart"</span>
                                </div>
                                <button
                                    class="btn btn--secondary sign-in-reveal-open"
                                    type="button"
                                    data-sign-in-reveal=""
                                    node_ref=reveal_button
                                    on:click=move |_| {
                                        password_open.set(true);
                                        focus_input(login_input, false);
                                    }
                                >
                                    "Открыть форму"
                                </button>
                            </div>
                        </div>
                    </Show>
                    <div
                        class="sign-in-way"
                        class:sign-in-way--off=move || qr_first.get()
                        data-sign-in-way="password"
                        inert=move || qr_first.get()
                    >
                    // Обратная дорога к коду — тихой строкой над формой: та
                    // же створка, тот же код, если он ещё не истёк.
                    <Show when=move || qr_available.get() == Some(true)>
                        <button
                            class="btn btn--text sign-in-to-qr"
                            type="button"
                            data-sign-in-qr=""
                            on:click=move |_| {
                                password_open.set(false);
                                focus_first_button(qr_pane);
                            }
                        >
                            <Icon name="arrow-left" size=IconSize::Md />
                            "Войти по QR-коду"
                        </button>
                    </Show>
                    <div class="settings-card settings-card--form">
                    <div class="sign-in-head">
                        <span class="state-badge sign-in-badge" aria-hidden="true">
                            <Icon name="user" size=IconSize::Lg />
                        </span>
                        <div class="sign-in-intro">
                            <h3 class="sign-in-title">"Вход в аккаунт Anixart"</h3>
                            <p class="muted">
                                "Списки, избранное и профиль — после входа. Каталог, поиск \
                                 и страницы релизов работают и без него."
                            </p>
                        </div>
                    </div>
                    // Настоящая форма, а не поля с кнопкой рядом: Enter
                    // отправляет её из любого поля, а менеджер паролей
                    // узнаёт пару «логин — пароль» по `<form>`
                    // (`accessible-authentication`, `autofill-support`).
                    <form
                        class="sign-in"
                        novalidate=true
                        on:submit=move |event| {
                            event.prevent_default();
                            sign_in();
                        }
                    >
                        <div class="field">
                            <label class="field-label" for="settings-login">
                                "Логин или почта"
                            </label>
                            <input
                                class="input"
                                class:input--invalid=move || {
                                    culprit.get() == Some(SignInField::Login)
                                }
                                id="settings-login"
                                node_ref=login_input
                                type="text"
                                autocomplete="username"
                                autocapitalize="off"
                                spellcheck="false"
                                placeholder=" "
                                aria-invalid=move || {
                                    if culprit.get() == Some(SignInField::Login) {
                                        "true"
                                    } else {
                                        "false"
                                    }
                                }
                                aria-describedby=move || {
                                    (!failure.with(|value| value.is_empty())).then_some(SIGN_IN_ERROR)
                                }
                                prop:value=move || login.get()
                                on:input=move |event| login.set(value_of(&event))
                            />
                        </div>
                        <div class="field">
                            <label class="field-label" for="settings-password">"Пароль"</label>
                            <PasswordField
                                id="settings-password"
                                value=password
                                node_ref=password_input
                                invalid=Signal::derive(move || {
                                    culprit.get() == Some(SignInField::Password)
                                })
                                described_by=Signal::derive(move || {
                                    (!failure.with(|value| value.is_empty())).then(|| SIGN_IN_ERROR.to_string())
                                })
                                shown=shown
                            />
                        </div>
                        // Ошибка под полями и над кнопкой: там, куда человек
                        // смотрит, нажимая «Войти» (`error-placement`). Блок
                        // стоит всегда, меняется только текст: живая область,
                        // вставленная вместе с текстом, объявляется не везде.
                        <p class="error sign-in-error" id=SIGN_IN_ERROR role="alert">
                            {move || failure.get()}
                        </p>
                        <button
                            class="btn btn--primary sign-in-submit"
                            type="submit"
                            disabled=move || signing.get()
                        >
                            {move || if signing.get() { "Входим…" } else { "Войти" }}
                        </button>
                    </form>
                    // Как у оригинала под формой входа: «Забыли пароль?» и
                    // регистрация — без них аккаунт можно было завести и
                    // вернуть только в официальном приложении.
                    <div class="row sign-in-links">
                        <button class="btn btn--ghost" type="button" on:click=move |_| mode.set(AuthMode::SignUp)>
                            "Создать аккаунт"
                        </button>
                        <button class="btn btn--ghost" type="button" on:click=move |_| mode.set(AuthMode::Restore)>
                            "Забыли пароль?"
                        </button>
                    </div>
                    </div>
                    <p class="settings-group-note">
                        "Вход по логину и паролю. Вход через соцсети пока не поддерживается."
                    </p>
                    </div>
                    </div>
                    </Show>
                </Show>
                    </Show>

                    // Профиль и приватность — только у вошедшего
                    // (`docs/SOCIAL.md`, §4): загрузки идут с токеном.
                    <Show when=move || showing(Part::Privacy) && account.with(|value| value.is_some())>
                        <crate::account::PrivacySettings />
                    </Show>

                    // Разделы — группами строк на карточке (переделка
                    // 2026-11-22): подпись и пояснение слева, управление
                    // справа, над группой — её имя. Раньше подписи стояли
                    // над полями, переключатели — справа, а сегменты
                    // тянулись на всю колонку: три вида строки подряд.
                    <Show when=move || showing(Part::Playback)>
                        <Group
                            title="Качество по умолчанию"
                            note="Если у серии нет такого качества, включится ближайшее."
                            plain=true
                        >
                                <Segmented
                                    items=Signal::derive(|| {
                                        QUALITIES
                                            .iter()
                                            .map(|(value, label)| (value.to_string(), (*label).to_string()))
                                            .collect()
                                    })
                                    active=Signal::derive(move || settings.get().preferred_quality.to_string())
                                    on_select=Callback::new(move |id: String| {
                                        if let Ok(quality) = id.parse::<u32>() {
                                            settings.update(|settings| settings.preferred_quality = quality);
                                            bridge::set_preferred_quality(quality);
                                        }
                                    })
                                    label="Качество по умолчанию"
                                />
                        </Group>
                        <Group title="Серии">
                            <Show when=move || player.with(|value| value.is_some())>
                                <Toggle
                                    name="autoplay-next"
                                    label="Включать следующую серию сама"
                                    hint="Через 10 секунд после конца серии; после трёх подряд плеер спросит, смотрите ли вы ещё."
                                    checked=Signal::derive(move || player.get().is_some_and(|p| p.autoplay_next))
                                    on_change=Callback::new(move |on: bool| save_player(Box::new(move |p| p.autoplay_next = on)))
                                />
                                <Toggle
                                    name="auto-skip"
                                    label="Пропускать опенинг и эндинг"
                                    hint="Плашка на 2 секунды с кнопкой «Отмена»; работает, где у серии есть метки."
                                    checked=Signal::derive(move || player.get().is_some_and(|p| p.auto_skip))
                                    on_change=Callback::new(move |on: bool| save_player(Box::new(move |p| p.auto_skip = on)))
                                />
                            </Show>
                            <Show when=move || behaviour.with(|value| value.is_some())>
                                <Toggle
                                    name="remember-selection"
                                    label="Запоминать озвучку и источник"
                                    hint="Релиз откроется в той озвучке, что вы выбрали или смотрели в прошлый раз. Выключите — и запомненное забудется."
                                    checked=Signal::derive(move || behaviour.get().is_some_and(|b| b.remember_selection))
                                    on_change=Callback::new(move |on: bool| save_behaviour(Box::new(move |b| b.remember_selection = on)))
                                />
                            </Show>
                        </Group>
                        // Своя группа (макет `all.html`, ряд 7): подпись,
                        // поле с единицей внутри, пояснение под ним.
                        <Show when=move || player.with(|value| value.is_some())>
                            <Group
                                title="Перемотка заставки без меток"
                                note="Секунд на кнопке перемотки у серий, где опенинг не размечен. От 5 до 239, обычно 85."
                                plain=true
                            >
                                <label class="unit-field" for="settings-skip-step">
                                    <input
                                        class="unit-field-input"
                                        id="settings-skip-step"
                                        data-setting="skip-step"
                                        aria-label="Перемотка заставки без меток, секунд"
                                        type="number"
                                        inputmode="numeric"
                                        min="5"
                                        max="239"
                                        prop:value=move || player.get().map(|p| p.skip_forward_seconds.to_string()).unwrap_or_default()
                                        on:change=move |event| {
                                            if let Ok(seconds) = value_of(&event).trim().parse::<u32>() {
                                                save_player(Box::new(move |p| p.skip_forward_seconds = seconds));
                                            }
                                        }
                                    />
                                    <span class="unit-field-unit" aria-hidden="true">"сек"</span>
                                </label>
                            </Group>
                        </Show>
                    </Show>

                    <Show when=move || showing(Part::Interface)>
                        <Group title="Тема" plain=true>
                            // Тема — карточками с уменьшенным окном в её
                            // цветах, а не четырьмя словами: тему выбирают
                            // глазами.
                                <ThemePicker
                                    active=Signal::derive(move || theme.get())
                                    on_select=Callback::new(move |id: String| {
                                        // Сначала сигнал оболочки — он и перекрашивает
                                        // окно; ядру тема уходит следом, чтобы пережить
                                        // перезапуск. Наоборот было бы «нажал и ждёшь».
                                        theme.set(id.clone());
                                        settings.update(|settings| settings.theme = id.clone());
                                        bridge::set_theme(id);
                                    })
                                />
                        </Group>
                        <Show when=move || behaviour.with(|value| value.is_some())>
                            <Group title="При запуске" note="Действует со следующего запуска.">
                                <ChoiceRow
                                    id="settings-start-catalog"
                                    label="Каталог открывается на вкладке"
                                    options=Signal::derive(move || start_options(catalog_tabs.get()))
                                    value=Signal::derive(move || {
                                        behaviour.get().and_then(|b| b.start_tabs.catalog).unwrap_or_default()
                                    })
                                    on_pick=Callback::new(move |tab: String| {
                                        save_behaviour(Box::new(move |b| b.start_tabs.catalog = (!tab.is_empty()).then_some(tab)))
                                    })
                                />
                                <ChoiceRow
                                    id="settings-start-lists"
                                    label="Списки открываются на вкладке"
                                    options=Signal::derive(|| {
                                        start_options(
                                            crate::lists::TABS
                                                .iter()
                                                .map(|tab| (tab.id.to_string(), tab.label.to_string()))
                                                .collect(),
                                        )
                                    })
                                    value=Signal::derive(move || {
                                        behaviour.get().and_then(|b| b.start_tabs.lists).unwrap_or_default()
                                    })
                                    on_pick=Callback::new(move |tab: String| {
                                        save_behaviour(Box::new(move |b| b.start_tabs.lists = (!tab.is_empty()).then_some(tab)))
                                    })
                                />
                            </Group>
                        </Show>
                        // Трей — понятие настольной системы: на телефоне
                        // окна не сворачивают (ревью Н9, `platform-adaptive`).
                        <Show when=desktop>
                            <Group title="Окно">
                                <Toggle
                                    name="minimize-to-tray"
                                    label="Сворачивать в трей вместо закрытия"
                                    checked=Signal::derive(move || settings.get().minimize_to_tray)
                                    on_change=Callback::new(move |on: bool| {
                                        settings.update(|settings| settings.minimize_to_tray = on);
                                        bridge::set_minimize_to_tray(on);
                                    })
                                />
                            </Group>
                        </Show>
                    </Show>

                    <Show when=move || showing(Part::Keys)>
                        {KEY_GROUPS
                            .iter()
                            .map(|(title, rows)| {
                                view! {
                                    <Group title=*title>
                                        {rows
                                            .iter()
                                            .map(|(label, keys)| {
                                                view! {
                                                    <div class="settings-item settings-keys-row">
                                                        <span class="settings-item-label">{*label}</span>
                                                        <span class="settings-keys">
                                                            {keys
                                                                .iter()
                                                                .map(|key| {
                                                                    // «или» между вариантами — словом,
                                                                    // клавиши — `<kbd>`.
                                                                    if *key == "или" {
                                                                        view! { <span class="settings-keys-or">"или"</span> }.into_any()
                                                                    } else {
                                                                        view! { <kbd class="kbd">{*key}</kbd> }.into_any()
                                                                    }
                                                                })
                                                                .collect_view()}
                                                        </span>
                                                    </div>
                                                }
                                            })
                                            .collect_view()}
                                    </Group>
                                }
                            })
                            .collect_view()}
                    </Show>

                    <Show when=move || showing(Part::Data)>
                        <Group title="Загрузки">
                            <Item
                                label="Скачанные серии"
                                setting="downloaded"
                                hint=Signal::derive(move || match downloaded.get() {
                                    Some((0, _)) => "Пока ничего не скачано".to_string(),
                                    Some((count, bytes)) => format!(
                                        "{count} {}, {}",
                                        crate::components::plural(count as i64, "серия", "серии", "серий"),
                                        crate::downloads::format_bytes(bytes as f64),
                                    ),
                                    None => "Считаем…".to_string(),
                                })
                            >
                                <button
                                    class="btn btn--secondary"
                                    type="button"
                                    on:click=move |_| nav.select(Tab::Downloads)
                                >
                                    "Открыть"
                                </button>
                            </Item>
                            // Каталог загрузок — только на десктопе: на
                            // телефоне каталог приложения приватный.
                            <Show when=desktop>
                                <Item
                                    label="Каталог загрузок"
                                    setting="downloads-dir"
                                    hint=Signal::derive(move || {
                                        settings
                                            .get()
                                            .downloads_dir
                                            .unwrap_or_else(|| "По умолчанию для этой системы".into())
                                    })
                                >
                                    <button
                                        class="btn btn--ghost btn--text"
                                        type="button"
                                        on:click=move |_| {
                                            leptos::task::spawn_local(async move {
                                                if let Err(error) = bridge::reveal_downloads().await {
                                                    toasts.failure("Папка не открылась", &error);
                                                }
                                            });
                                        }
                                    >
                                        "Показать"
                                    </button>
                                </Item>
                            </Show>
                        </Group>
                        <Group title="Кэш">
                            <Item
                                label="Кэш картинок"
                                setting="image-cache"
                                hint=Signal::derive(move || {
                                    let size = match cache.get() {
                                        Some(usage) if usage.files > 0 => format!(
                                            "{}, {} {}",
                                            crate::downloads::format_bytes(usage.bytes as f64),
                                            crate::components::grouped(usage.files as i64),
                                            crate::components::plural(usage.files as i64, "файл", "файла", "файлов"),
                                        ),
                                        Some(_) => "Пуст".to_string(),
                                        None => "Размер считаем…".to_string(),
                                    };
                                    format!("{size}. Уменьшенные постеры: с ними каталог открывается быстрее, после очистки скачаются заново.")
                                })
                            >
                                <button
                                    class="btn btn--ghost btn--text"
                                    type="button"
                                    data-setting="clear-cache"
                                    disabled=move || clearing.get() || cache.get().is_none_or(|usage| usage.files == 0)
                                    on:click=move |_| clear_cache()
                                >
                                    {move || if clearing.get() { "Очищаем…" } else { "Очистить" }}
                                </button>
                            </Item>
                        </Group>
                    </Show>

                    <Show when=move || showing(Part::About)>
                        <div class="settings-about">
                            <span class="settings-about-mark" aria-hidden="true"></span>
                            <div class="settings-about-text">
                                <span class="settings-about-name" data-setting="version">
                                    {move || {
                                        let found = version.get();
                                        if found.is_empty() { "AnixApp".to_string() } else { format!("AnixApp {found}") }
                                    }}
                                </span>
                                <span class="settings-about-hint">
                                    "Неофициальный клиент Anixart для macOS, Windows и Android"
                                </span>
                            </div>
                        </div>
                        <Group title="Сервер" note="Зеркала API переключаются сами, когда основное не отвечает.">
                            <Item
                                label="Адрес API"
                                hint=Signal::derive(move || settings.get().base_url)
                            />
                        </Group>
                    </Show>
                </div>
            </Show>
        </div>
    }
}

/// Раздел настроек.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    Account,
    Privacy,
    Playback,
    Interface,
    Keys,
    Data,
    About,
}

impl Part {
    fn title(self) -> &'static str {
        match self {
            Self::Account => "Аккаунт",
            Self::Privacy => "Приватность",
            Self::Playback => "Воспроизведение",
            Self::Interface => "Интерфейс",
            Self::Keys => "Клавиши",
            Self::Data => "Данные",
            Self::About => "О приложении",
        }
    }

    /// Значок раздела в навигации и в списке разделов телефона.
    fn icon(self) -> &'static str {
        match self {
            Self::Account => "user",
            Self::Privacy => "lock-simple",
            Self::Playback => "play",
            Self::Interface => "app-window",
            Self::Keys => "lightning",
            Self::Data => "download-simple",
            Self::About => "info",
        }
    }

    /// Одна фраза под именем раздела: что в нём.
    fn lead(self) -> &'static str {
        match self {
            Self::Account => "Вход в Anixart и пароль.",
            Self::Privacy => "Кто видит ваши списки, статистику и друзей.",
            Self::Playback => "Качество, следующая серия и заставки.",
            Self::Interface => "Тема и то, с чего начинаются разделы.",
            Self::Keys => "Что делает клавиатура в плеере и в приложении.",
            Self::Data => "Скачанное и кэш на этом устройстве.",
            Self::About => "Версия и сервер.",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Privacy => "privacy",
            Self::Playback => "playback",
            Self::Interface => "interface",
            Self::Keys => "keys",
            Self::Data => "data",
            Self::About => "about",
        }
    }
}

/// Выбор темы карточками: уменьшенное окно в цветах темы и подпись.
///
/// Разметка — та же группа радиокнопок, что у `Segmented`
/// (`role="radiogroup"`, подпись «Тема оформления»): клавиатура, читалка и
/// самопроверка видят переключатель, а не картинки. Цвета превью — свои
/// у каждой карточки (`data-preview`): токены темы живут на `:root`, и
/// карточка «Светлая» в тёмной теме иначе была бы тёмной.
#[component]
fn ThemePicker(#[prop(into)] active: Signal<String>, on_select: Callback<String>) -> impl IntoView {
    view! {
        <div class="theme-picker" role="radiogroup" aria-label="Тема оформления">
            {THEMES
                .iter()
                .map(|(id, label)| {
                    let id = (*id).to_string();
                    let selected = {
                        let id = id.clone();
                        Signal::derive(move || active.get() == id)
                    };
                    let choose = id.clone();
                    view! {
                        <button
                            class="theme-option"
                            role="radio"
                            type="button"
                            aria-checked=move || selected.get().to_string()
                            on:click=move |_| on_select.run(choose.clone())
                        >
                            <span class="theme-preview" data-preview=id aria-hidden="true">
                                <span class="theme-preview-side"></span>
                                <span class="theme-preview-body">
                                    <span class="theme-preview-bar"></span>
                                    <span class="theme-preview-card"></span>
                                    <span class="theme-preview-card"></span>
                                </span>
                            </span>
                            <span class="theme-option-label">{*label}</span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

/// Разделы по порядку: «Приватность» — только у вошедшего. Правка профиля
/// живёт в самом профиле («Редактировать»), а не здесь.
fn parts(signed_in: bool, desktop: bool) -> Vec<Part> {
    [
        Part::Account,
        Part::Privacy,
        Part::Playback,
        Part::Interface,
        Part::Keys,
        Part::Data,
        Part::About,
    ]
    .into_iter()
    .filter(|part| signed_in || *part != Part::Privacy)
    // Клавиши — только там, где есть клавиатура.
    .filter(|part| desktop || *part != Part::Keys)
    .collect()
}

/// Варианты вкладки при запуске: «Последняя открытая» и вкладки раздела.
fn start_options(tabs: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), "Последняя открытая".to_string())];
    options.extend(tabs);
    options
}

/// Переключатель с подписью и пояснением.
///
/// DESIGN.md, «Поле ввода и переключатель»: `<input type="checkbox"
/// role="switch">` внутри `<label>` строки группы — щелчок по подписи тоже
/// переключает, а читалка говорит «выключатель, вкл.», а не «флажок».
/// Пояснение — второй строкой под названием внутри той же `<label>`
/// (второй проход): отдельным абзацем под строкой оно стояло далеко от
/// своего переключателя. Связано с полем через `aria-describedby`.
#[component]
pub(crate) fn Toggle(
    #[prop(into)] name: String,
    #[prop(into)] label: String,
    #[prop(optional, into)] hint: Option<String>,
    checked: Signal<bool>,
    on_change: Callback<bool>,
) -> impl IntoView {
    let hint_id = hint.as_ref().map(|_| format!("setting-hint-{name}"));
    view! {
        <div class="field">
            <label class="switch">
                <span class="switch-text">
                    <span class="switch-label">{label}</span>
                    {hint.map(|hint| view! { <span class="switch-hint" id=hint_id.clone()>{hint}</span> })}
                </span>
                <input
                    class="switch-input"
                    type="checkbox"
                    role="switch"
                    data-setting=name
                    aria-describedby=hint_id.clone()
                    prop:checked=move || checked.get()
                    on:change=move |event| {
                        let on = event
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                            .is_some_and(|input| input.checked());
                        on_change.run(on);
                    }
                />
            </label>
        </div>
    }
}

/// Строка «название — значение ›» вместо `<select>` (DESIGN.md, «Поле
/// ввода и переключатель»): на десктопе значение — меню (`MenuButton`
/// ghost с выбором), на телефоне строка раскрывает список выбора на месте —
/// те же строки с галочкой, что у длинных полей фильтра (`OptionRow`).
#[component]
pub(crate) fn ChoiceRow(
    #[prop(into)] id: String,
    #[prop(into)] label: String,
    options: Signal<Vec<(String, String)>>,
    value: Signal<String>,
    on_pick: Callback<String>,
    #[prop(optional, into)] disabled: Option<Signal<bool>>,
) -> impl IntoView {
    let narrow = crate::catalog::media_signal(crate::catalog::PHONE_QUERY);
    let open = RwSignal::new(false);
    let off = move || disabled.is_some_and(|disabled| disabled.get());
    let current = Signal::derive(move || {
        options
            .get()
            .into_iter()
            .find(|(option, _)| *option == value.get())
            .map(|(_, name)| name)
            .unwrap_or_default()
    });
    let anchor = id.clone();
    let label_text = label.clone();
    view! {
        <div class="settings-choice" data-setting=id.clone()>
            <Show
                when=move || !narrow.get()
                fallback=move || {
                    let label_text = label_text.clone();
                    view! {
                        <button
                            class="settings-choice-row"
                            type="button"
                            disabled=off
                            aria-expanded=move || if open.get() { "true" } else { "false" }
                            on:click=move |_| open.update(|open| *open = !*open)
                        >
                            <span class="settings-choice-label">{label_text.clone()}</span>
                            <span class="settings-choice-value">{move || current.get()}</span>
                            <Icon name="caret-right" size=IconSize::Lg />
                        </button>
                        <Show when=move || open.get()>
                            <div class="filter-options" role="group" aria-label=label_text.clone()>
                                {move || {
                                    options
                                        .get()
                                        .into_iter()
                                        .map(|(option, name)| {
                                            let on = {
                                                let option = option.clone();
                                                Signal::derive(move || value.get() == option)
                                            };
                                            view! {
                                                <crate::filters::OptionRow
                                                    label=name
                                                    on=on
                                                    on_click=Callback::new(move |()| {
                                                        open.set(false);
                                                        on_pick.run(option.clone());
                                                    })
                                                />
                                            }
                                        })
                                        .collect_view()
                                }}
                            </div>
                        </Show>
                    }
                }
            >
                <span class="settings-choice-label">{label.clone()}</span>
                <MenuButton
                    label=current
                    kind=ButtonKind::Ghost
                    items=Signal::derive(move || {
                        options.get().iter().map(|(option, name)| MenuItem::new(option, name)).collect()
                    })
                    on_pick=on_pick
                    selected=Signal::derive(move || Some(value.get()))
                    anchor=anchor.clone()
                />
            </Show>
        </div>
    }
}

/// Группа строк настроек: имя над карточкой, строки на ней, сноска под ней.
#[component]
fn Group(
    #[prop(optional, into)] title: Option<String>,
    #[prop(optional, into)] note: Option<String>,
    /// Без плашек: под подписью — сам элемент выбора (дорожка, поле,
    /// превью тем), а не строки.
    #[prop(optional)]
    plain: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <section class="settings-section">
            {title.map(|title| view! { <h3 class="settings-section-title">{title}</h3> })}
            <div class=if plain { "settings-plain" } else { "settings-card" }>{children()}</div>
            {note.map(|note| view! { <p class="settings-group-note">{note}</p> })}
        </section>
    }
}

/// Строка группы: подпись и пояснение слева, управление справа. На узком
/// управление уходит под текст, если рядом не помещается.
#[component]
fn Item(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] hint: Option<Signal<String>>,
    /// Поле, которое подписывает строка: тогда подпись — `<label>`.
    #[prop(optional, into)]
    label_for: Option<String>,
    /// Примета для самопроверки (`data-setting`).
    #[prop(optional, into)]
    setting: Option<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let hint_id = label_for.as_ref().map(|id| format!("{id}-hint"));
    view! {
        <div class="settings-item" data-setting=setting>
            <div class="settings-item-text">
                {match label_for {
                    Some(target) => view! {
                        <label class="settings-item-label" for=target>{move || label.get()}</label>
                    }
                        .into_any(),
                    None => view! { <span class="settings-item-label">{move || label.get()}</span> }.into_any(),
                }}
                {hint.map(|hint| view! { <span class="settings-item-hint" id=hint_id.clone()>{move || hint.get()}</span> })}
            </div>
            {children.map(|children| view! { <div class="settings-item-control">{children()}</div> })}
        </div>
    }
}

/// Есть ли у платформы окно, трей и выбор каталога: всё, кроме телефонов.
fn desktop_platform(name: &str) -> bool {
    !matches!(name, "android" | "ios")
}

fn value_of(event: &web_sys::Event) -> String {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|input| input.value())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{Part, SignInField, desktop_platform, parts, sign_in_problem, start_options};

    #[test]
    fn profile_and_privacy_only_when_signed_in() {
        assert_eq!(
            parts(false, false),
            vec![
                Part::Account,
                Part::Playback,
                Part::Interface,
                Part::Data,
                Part::About
            ]
        );
        assert_eq!(parts(true, false).len(), 6);
        assert_eq!(parts(true, false)[1], Part::Privacy);
        assert!(parts(false, true).contains(&Part::Keys));
        assert!(!parts(false, false).contains(&Part::Keys));
    }

    #[test]
    fn start_options_begin_with_last_opened() {
        let options = start_options(vec![("ongoing".into(), "Онгоинги".into())]);
        assert_eq!(
            options[0],
            (String::new(), "Последняя открытая".to_string())
        );
        assert_eq!(options.len(), 2);
    }

    #[test]
    fn desktop_sections_only_on_desktop() {
        assert!(desktop_platform("macos"));
        assert!(desktop_platform("windows"));
        assert!(desktop_platform("linux"));
        assert!(!desktop_platform("android"));
        assert!(!desktop_platform("ios"));
    }

    #[test]
    fn sign_in_problem_names_cause_and_field() {
        // Неверный пароль — курсор в пароль, а не в логин.
        let (text, field) = sign_in_problem("invalid_password", "неверный пароль");
        assert_eq!(field, SignInField::Password);
        assert!(text.starts_with("Пароль не подходит"));
        let (text, field) = sign_in_problem("invalid_login", "неверный логин");
        assert_eq!(field, SignInField::Login);
        assert!(text.contains("Проверьте"));
        // Пустые поля ловятся до запроса — и тоже с указанием поля.
        assert_eq!(
            sign_in_problem("empty_password", "").1,
            SignInField::Password
        );
        assert_eq!(sign_in_problem("empty_login", "").1, SignInField::Login);
        // Сеть: причина и что делать, а не «ошибка».
        assert!(sign_in_problem("network", "timeout").0.contains("ещё раз"));
        // Незнакомый ответ сервера: причину показываем как есть.
        let (text, _) = sign_in_problem("sign_in", "вход отклонён с кодом 7");
        assert!(text.contains("код"));
        assert!(text.ends_with("через минуту."));
    }
}
