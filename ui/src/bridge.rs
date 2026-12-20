//! Единственное место во фронте, знающее про `invoke`.
//!
//! Это публичный контракт ядра, а не деталь Leptos (ADR-002): логики, которой
//! нет в ядре, здесь не появляется. Обращаемся через `window.__TAURI__`,
//! включённый `withGlobalTauri` — отдельного крейта для этого не нужно.

use leptos::prelude::{ArcRwSignal, GetUntracked, RwSignal, Set};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;
}

/// Подписка на событие ядра со строкой в `payload`. Отписка не нужна:
/// подписчики живут с окном.
pub fn on_event(name: &'static str, handler: impl Fn(String) + 'static) {
    on_event_value(name, move |payload| {
        handler(payload.as_string().unwrap_or_default());
    });
}

/// Подписка на событие ядра с любым значением в `payload` — для тех, что
/// несут не строку, а объект (например, ссылку `anixart://`).
pub fn on_event_value(name: &'static str, handler: impl Fn(JsValue) + 'static) {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload = js_sys::Reflect::get(&event, &JsValue::from_str("payload"))
            .unwrap_or(JsValue::UNDEFINED);
        handler(payload);
    });
    leptos::task::spawn_local(async move {
        let _ = listen(name, closure.as_ref().unchecked_ref()).await;
        // Замыкание живёт столько же, сколько окно: подписку не снимаем.
        closure.forget();
    });
}

/// Ошибка моста.
///
/// `kind` ядро отдаёт для ветвления (например, «нужен вход»); пока экраны
/// заготовки, читаем только `message`, но поле остаётся частью контракта.
#[derive(Debug, Clone, Deserialize)]
pub struct Failure {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub message: String,
}

impl Failure {
    /// Что сказать человеку. `message` — для лога: там пути API, текст
    /// reqwest по-английски и коды, которые читателю ничего не говорят
    /// («сетевая ошибка на /filter/0: error sending request…»). Свои
    /// фразы ядра (`bad_input`, вход) уже человеческие — их оставляем.
    pub fn human(&self) -> String {
        match self.kind.as_str() {
            "network" => "Нет связи с сервером — проверьте интернет и попробуйте ещё раз".into(),
            "not_signed_in" => "Нужен вход в аккаунт".into(),
            "api" => "Сервер Anixart ответил ошибкой — попробуйте чуть позже".into(),
            "resolve" => "Источник не отдал видео — попробуйте другую озвучку или источник".into(),
            "config" => "Не удалось записать на диск".into(),
            // Ответ ядра не лёг в модель фронта: имя поля и текст serde
            // («Downloads: Error: missing field `status`») человеку не
            // говорят ничего (DESIGN.md, «Тексты интерфейса»). Исходный
            // текст уходит в лог там, где сбой родился, — в `call`.
            "decode" => "Что-то пошло не так — попробуйте ещё раз".into(),
            _ if !self.message.is_empty() => {
                let mut chars = self.message.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            }
            _ => "Что-то пошло не так — попробуйте ещё раз".into(),
        }
    }

    fn from_js(error: JsValue) -> Self {
        serde_wasm_bindgen::from_value(error.clone()).unwrap_or_else(|_| Failure {
            kind: "unknown".into(),
            message: error
                .as_string()
                .unwrap_or_else(|| "неизвестная ошибка".into()),
        })
    }
}

async fn call<T: for<'de> Deserialize<'de>>(cmd: &str, args: JsValue) -> Result<T, Failure> {
    let value = invoke(cmd, args).await.map_err(Failure::from_js);
    // Сетевой сбой любой команды — признак, что связи нет. Обратно признак
    // снимает только проба (`probe`): успешный ответ локальной команды —
    // настроек, истории — о связи с API ничего не говорит.
    if let Err(failure) = &value
        && failure.kind == "network"
    {
        set_offline(true);
    }
    serde_wasm_bindgen::from_value(value?).map_err(|error| {
        let message = format!("{cmd}: {error}");
        log("error", &format!("ответ не разобран — {message}"));
        Failure {
            kind: "decode".into(),
            message,
        }
    })
}

// ── соединение ────────────────────────────────────────────────────────────

thread_local! {
    /// Нет связи с API. Один на приложение, а не по экрану: связь одна, и
    /// говорить о её потере каждый экран по-своему — значит говорить
    /// по-разному об одном. `ArcRwSignal` без владельца живёт всю сессию.
    static OFFLINE: ArcRwSignal<bool> = ArcRwSignal::new(false);
}

/// Признак «связи нет» — за ним следит плашка каркаса.
pub fn offline() -> ArcRwSignal<bool> {
    OFFLINE.with(Clone::clone)
}

/// Ставит признак, не будя подписчиков, если он не изменился.
pub fn set_offline(on: bool) {
    let signal = offline();
    if signal.get_untracked() != on {
        signal.set(on);
    }
}

/// Проба связи: самый дешёвый анонимный запрос к API — справочник озвучек.
/// Ответил — связь есть, и признак снимается.
pub async fn probe() -> bool {
    let alive = voiceover_types().await.is_ok();
    if alive {
        set_offline(false);
    }
    alive
}

fn args<T: Serialize>(value: &T) -> JsValue {
    serde_wasm_bindgen::to_value(value).unwrap_or(JsValue::NULL)
}

/// Пишет в лог процесса. Смотреть глазами на окно ненадёжно — см. CLAUDE.md.
pub fn log(level: &str, message: &str) {
    #[derive(Serialize)]
    struct Args<'a> {
        level: &'a str,
        message: &'a str,
    }
    let payload = args(&Args { level, message });
    leptos::task::spawn_local(async move {
        let _ = invoke("ui_log", payload).await;
    });
}

// ── модели ────────────────────────────────────────────────────────────────

/// Карточка релиза. Полей меньше, чем отдаёт ядро: берём то, что рисуем.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct Release {
    pub id: i64,
    #[serde(default)]
    pub title_ru: Option<String>,
    #[serde(default)]
    pub title_original: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub grade: f64,
    #[serde(default)]
    pub episodes_released: Option<i32>,
    #[serde(default)]
    pub episodes_total: Option<i32>,
    #[serde(default)]
    pub description: Option<String>,
    /// Жанры одной строкой через запятую — так их отдаёт API.
    #[serde(default)]
    pub genres: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub studio: Option<String>,
    #[serde(default)]
    pub category: Option<Named>,
    #[serde(default)]
    pub status: Option<Named>,
    #[serde(default)]
    pub vote_count: i64,
    /// Голоса по оценкам, от единицы к пятёрке: из них строится
    /// распределение под средней оценкой.
    #[serde(default)]
    pub vote_1_count: i64,
    #[serde(default)]
    pub vote_2_count: i64,
    #[serde(default)]
    pub vote_3_count: i64,
    #[serde(default)]
    pub vote_4_count: i64,
    #[serde(default)]
    pub vote_5_count: i64,
    /// Своя оценка, 1..5. `None` — не оценивал либо нет входа.
    #[serde(default)]
    pub your_vote: Option<u8>,
    /// У скольких людей релиз лежит в каждом из списков.
    #[serde(default)]
    pub watching_count: i64,
    #[serde(default)]
    pub plan_count: i64,
    #[serde(default)]
    pub completed_count: i64,
    #[serde(default)]
    pub hold_on_count: i64,
    #[serde(default)]
    pub dropped_count: i64,
    /// Длительность серии в минутах.
    #[serde(default)]
    pub duration: Option<i32>,
    /// Готовые ссылки на кадры — собирает их ядро.
    #[serde(default)]
    pub screenshots: Vec<String>,
    /// Возрастное ограничение подписью: `16+`. Код в подпись переводит ядро.
    #[serde(default)]
    pub age_rating: Option<String>,
    /// Сезон выхода: `Зима`, `Весна`, `Лето`, `Осень`.
    #[serde(default)]
    pub season: Option<String>,
    /// День недели выхода новых серий — ключ как у расписания (`monday`…).
    /// Заполнен только у выходящих.
    #[serde(default)]
    pub broadcast: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub director: Option<String>,
    /// Первоисточник: «манга», «ранобэ», «оригинал».
    #[serde(default)]
    pub source: Option<String>,
    /// Период показа строкой: «c 03.10.2002 по 08.02.2007».
    #[serde(default)]
    pub release_date: Option<String>,
    /// Дата первого эфира, секунды эпохи. Ноль — не заполнено.
    #[serde(default)]
    pub aired_on_date: i64,
    /// Плашка-заметка администрации над фактами.
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub favorites_count: i64,
    #[serde(default)]
    pub comment_count: i64,
    /// Комментариев за сутки — причина попадания в «Обсуждаемое сегодня».
    #[serde(default)]
    pub comment_per_day_count: Option<i64>,
    #[serde(default)]
    pub collection_count: i64,
    /// Когда и в какой озвучке вышла последняя серия.
    #[serde(default)]
    pub episode_last_update: Option<EpisodeUpdate>,
    /// Франшиза релиза. Её `id` — ключ к полному списку связанных,
    /// и он не равен идентификатору релиза.
    #[serde(default)]
    pub related: Option<Franchise>,
    /// Сколько всего релизов во франшизе.
    #[serde(default)]
    pub related_count: i64,
    /// Превью франшизы — три релиза. `None` в списке значит, что запись
    /// приехала обратной ссылкой Jackson и раскрыть её было нечем.
    #[serde(default)]
    pub related_releases: Vec<Option<Release>>,
    /// «Рекомендуем также» — до 25 похожих релизов. Приезжают вместе с
    /// релизом: отдельного запроса под них в API нет.
    #[serde(default)]
    pub recommended_releases: Vec<Option<Release>>,
    /// Своя оценка из выдачи «Оценки релизов» и её дата.
    #[serde(default)]
    pub my_vote: Option<u8>,
    #[serde(default)]
    pub voted_at: i64,
    /// В каком списке профиля лежит релиз. `None` — ни в одном либо нет входа.
    #[serde(default)]
    pub profile_list_status: Option<String>,
    /// Звезда «в избранном»: отдельная сущность, а не шестой список.
    #[serde(default)]
    pub is_favorite: bool,
}

/// Последняя вышедшая серия: когда, какая и в чьей озвучке.
///
/// Отдельного признака «новинка» у озвучки нет — оригинал подсвечивает ту,
/// чей идентификатор совпал с `last_episode_type_update_id`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
pub struct EpisodeUpdate {
    /// Секунды эпохи.
    #[serde(default)]
    pub last_episode_update_date: i64,
    /// «148 серия».
    #[serde(default)]
    pub last_episode_update_name: Option<String>,
    #[serde(default)]
    pub last_episode_source_update_id: i64,
    #[serde(default)]
    pub last_episode_source_update_name: Option<String>,
    #[serde(default)]
    pub last_episode_type_update_id: i64,
    #[serde(default)]
    pub last_episode_type_update_name: Option<String>,
}

/// Франшиза — то, что связывает релизы в одну историю.
///
/// Приезжает и у релизов без франшизы: тогда `name_ru` равно строке `"null"`,
/// а `id` — единице. Отличить помогает `is_real`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Franchise {
    pub id: i64,
    #[serde(default)]
    pub name_ru: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

impl Franchise {
    /// Настоящая ли франшиза, а не заглушка на её месте.
    pub fn is_real(&self) -> bool {
        self.id > 0 && self.name_ru.as_deref().is_some_and(|name| name != "null")
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Named {
    #[serde(default)]
    pub name: String,
}

impl Release {
    /// Своя оценка, откуда бы она ни приехала: экран релиза кладёт её
    /// в `your_vote`, выдача «Оценки релизов» — в `my_vote`.
    pub fn own_vote(&self) -> Option<u8> {
        self.your_vote.or(self.my_vote).filter(|vote| *vote > 0)
    }

    /// Название для показа: русское, иначе оригинальное, иначе номер.
    pub fn title(&self) -> String {
        self.title_ru
            .clone()
            .or_else(|| self.title_original.clone())
            .unwrap_or_else(|| format!("#{}", self.id))
    }

    /// Первая буква — заглушка на месте постера, пока картинки нет.
    pub fn letter(&self) -> String {
        self.title().chars().next().unwrap_or('?').to_string()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Page<T> {
    #[serde(default = "Vec::new")]
    pub content: Vec<T>,
    #[serde(default)]
    pub has_more: bool,
    /// Сколько всего записей. Врёт везде, кроме коллекций, — поэтому
    /// показывать это число можно только там (`docs/UX.md`).
    #[serde(default)]
    pub total_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Account {
    /// Номер профиля: по нему узнаётся «свой» комментарий и своя страница.
    /// Ноль — сервер не прислал профиль при входе.
    #[serde(default)]
    pub id: i64,
    pub login: String,
    /// Ссылка на аватар. Показывать её можно только через прокси
    /// (`image`): прямые ссылки на CDN наружу не отдаются (ADR-005).
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub preferred_quality: u32,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub downloads_dir: Option<String>,
    /// Ключи закрытых подсказок: прочитанное объяснение больше не нужно.
    #[serde(default)]
    pub dismissed_hints: Vec<String>,
}

/// Вход по логину и паролю. Токен наружу не отдаётся — он уходит
/// в системное хранилище на стороне ядра.
///
/// Ответ ядра (профиль) здесь не нужен: экраны спрашивают его сами, и
/// разбирать его дважды незачем.
pub async fn sign_in(login: &str, password: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        login: &'a str,
        password: &'a str,
    }
    invoke("sign_in", args(&Args { login, password }))
        .await
        .map(|_| ())
        .map_err(Failure::from_js)
}

/// Куда ушёл код и до какого времени он действует (мс эпохи, 0 — неизвестно).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CodeSent {
    pub to: String,
    pub expires_at: i64,
}

/// Вызов, который отвечает профилем при успехе, — профиль фронту не нужен,
/// он перечитает аккаунт сам.
async fn call_signed_in(cmd: &str, payload: JsValue) -> Result<(), Failure> {
    invoke(cmd, payload)
        .await
        .map(|_| ())
        .map_err(Failure::from_js)
}

/// Почему рядом с кодом входа по QR стоит пояснение.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QrNotice {
    /// Прошлый код отклонили на телефоне.
    Declined,
    /// К прошлому коду слишком много раз ввели не те цифры.
    TooManyAttempts,
}

/// Почему кода входа по QR нет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QrTrouble {
    Network,
    TooManyRequests,
    #[serde(other)]
    Other,
}

/// Состояние входа по QR. Ведёт его ядро (`src-tauri/src/qr_sign_in.rs`):
/// код, срок, опрос и замену кода; фронт только показывает.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QrState {
    /// Не начат.
    Idle,
    /// Ядро просит код.
    Loading {
        #[serde(default)]
        notice: Option<QrNotice>,
    },
    /// Код на экране.
    Code {
        /// Сторона кода в модулях.
        size: u32,
        /// Тёмные модули контуром SVG в координатах модулей.
        path: String,
        /// Цифры, которые вводят на телефоне.
        pin: String,
        /// Сколько секунд код ещё действует.
        remaining_s: u64,
        /// Ссылку уже открыли на телефоне.
        scanned: bool,
        #[serde(default)]
        notice: Option<QrNotice>,
    },
    /// Вошли: пора перечитать аккаунт.
    SignedIn,
    /// Код устарел, сам больше не меняется.
    Expired,
    /// Кода нет.
    Failed { reason: QrTrouble },
}

/// Ответ команд входа по QR и содержимое события `auth://qr`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct QrSnapshot {
    pub state: QrState,
}

/// Есть ли на этой платформе вход по QR (на мобильных нет) — решает ядро.
pub async fn qr_sign_in_available() -> Result<bool, Failure> {
    call("qr_sign_in_available", JsValue::UNDEFINED).await
}

/// Раздел входа открыт: показать код и ждать телефон.
pub async fn qr_sign_in_start() -> Result<QrSnapshot, Failure> {
    call("qr_sign_in_start", JsValue::UNDEFINED).await
}

/// Раздел входа закрыт: ядро прекращает опрос.
pub async fn qr_sign_in_stop() -> Result<QrSnapshot, Failure> {
    call("qr_sign_in_stop", JsValue::UNDEFINED).await
}

/// «Новый QR-код».
pub async fn qr_sign_in_refresh() -> Result<QrSnapshot, Failure> {
    call("qr_sign_in_refresh", JsValue::UNDEFINED).await
}

/// Подписка на состояния входа по QR.
pub fn on_qr_sign_in(handler: impl Fn(QrSnapshot) + 'static) {
    on_event_value("auth://qr", move |payload| {
        if let Ok(snapshot) = serde_wasm_bindgen::from_value::<QrSnapshot>(payload) {
            handler(snapshot);
        }
    });
}

/// Регистрация, шаг первый: код уходит на почту. Состояние до кода
/// держит ядро — дальше фронт присылает только код.
pub async fn sign_up(login: &str, email: &str, password: &str) -> Result<CodeSent, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        login: &'a str,
        email: &'a str,
        password: &'a str,
    }
    call(
        "sign_up",
        args(&Args {
            login,
            email,
            password,
        }),
    )
    .await
}

/// Регистрация, шаг второй: код из письма — и вход.
pub async fn sign_up_verify(code: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        code: &'a str,
    }
    call_signed_in("sign_up_verify", args(&Args { code })).await
}

pub async fn sign_up_resend() -> Result<CodeSent, Failure> {
    call("sign_up_resend", JsValue::NULL).await
}

/// Восстановление, шаг первый: никнейм или почта.
pub async fn restore_password(data: &str) -> Result<CodeSent, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        data: &'a str,
    }
    call("restore_password", args(&Args { data })).await
}

/// Восстановление, шаг второй: код и новый пароль — и вход.
pub async fn restore_verify(code: &str, password: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        code: &'a str,
        password: &'a str,
    }
    call_signed_in("restore_verify", args(&Args { code, password })).await
}

pub async fn restore_resend() -> Result<CodeSent, Failure> {
    call("restore_resend", JsValue::NULL).await
}

pub async fn sign_out() -> Result<(), Failure> {
    call("sign_out", JsValue::NULL).await
}

pub fn set_theme(theme: String) {
    #[derive(Serialize)]
    struct Args {
        theme: String,
    }
    let payload = args(&Args { theme });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_theme", payload).await;
    });
}

pub fn set_preferred_quality(quality: u32) {
    #[derive(Serialize)]
    struct Args {
        quality: u32,
    }
    let payload = args(&Args { quality });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_preferred_quality", payload).await;
    });
}

pub fn set_minimize_to_tray(enabled: bool) {
    #[derive(Serialize)]
    struct Args {
        enabled: bool,
    }
    let payload = args(&Args { enabled });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_minimize_to_tray", payload).await;
    });
}

/// Условия отбора каталога — зеркало `anix_api::ReleaseFilter`.
///
/// Зеркало, а не общий тип: тянуть в вебвью клиент API вместе с его HTTP
/// незачем. Поля обязаны совпадать по именам — это и есть контракт моста.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub ascending: bool,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub studio: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub season: Option<i32>,
    #[serde(default)]
    pub start_year: Option<i32>,
    #[serde(default)]
    pub end_year: Option<i32>,
    #[serde(default)]
    pub episodes: Range,
    #[serde(default)]
    pub duration: Range,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub genres_mode: String,
    #[serde(default)]
    pub age_ratings: Vec<i32>,
    #[serde(default)]
    pub types: Vec<i64>,
    #[serde(default)]
    pub profile_list_exclusions: Vec<i32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    #[serde(default)]
    pub from: Option<i32>,
    #[serde(default)]
    pub to: Option<i32>,
}

impl Range {
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }
}

/// Порядок выдачи: измерение и направление разложены, потому что в интерфейсе
/// это два разных элемента, а у API — одно число.
///
/// Разбор кода живёт здесь, а не в компоненте: восемь значений `sort`
/// придумало API, и знать про «плюс четыре» должен один файл.
pub fn sort_from_code(code: i32) -> (String, bool) {
    let dimension = match code % 4 {
        1 => "grade",
        2 => "year",
        3 => "popular",
        _ => "last_update",
    };
    (dimension.to_string(), code >= 4)
}

/// Вкладка каталога с условиями отбора — их назначает ядро.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CatalogTab {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub subtitle: String,
    pub filter: Filter,
    #[serde(default)]
    pub custom: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Choice {
    pub label: String,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Bucket {
    pub label: String,
    #[serde(default)]
    pub from: Option<i32>,
    #[serde(default)]
    pub to: Option<i32>,
}

/// Справочники панели фильтров. Эндпоинтов под них нет — это константы APK.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Dictionaries {
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub audiences: Vec<String>,
    #[serde(default)]
    pub themes: Vec<String>,
    #[serde(default)]
    pub studios: Vec<String>,
    #[serde(default)]
    pub countries: Vec<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub seasons: Vec<String>,
    #[serde(default)]
    pub age_ratings: Vec<String>,
    #[serde(default)]
    pub episodes: Vec<Bucket>,
    #[serde(default)]
    pub duration: Vec<Bucket>,
    #[serde(default)]
    pub sorts: Vec<Choice>,
    #[serde(default)]
    pub categories: Vec<Choice>,
    #[serde(default)]
    pub statuses: Vec<Choice>,
    #[serde(default)]
    pub years: (i32, i32),
}

/// Состояние каталога, пережившее перезапуск.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CatalogSettings {
    #[serde(default)]
    pub tab: String,
    #[serde(default)]
    pub sort: i32,
    #[serde(default)]
    pub filters_open: bool,
}

/// Озвучка: и справочник `GET /type/all` (392 записи), и список у релиза.
///
/// Полей больше, чем у справочника: у релиза приезжают счётчики и бейджи,
/// а у справочника они нулевые — это одна и та же сущность.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Voiceover {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// Ссылка на значок студии. Показывать только через прокси (ADR-005).
    #[serde(default)]
    pub icon: Option<String>,
    /// Субтитры, а не озвучка.
    #[serde(default)]
    pub is_sub: bool,
    /// Сколько серий в этой озвучке — единственное, что важно при выборе.
    #[serde(default)]
    pub episodes_count: i32,
    #[serde(default)]
    pub view_count: i64,
    /// Закреплена сверху.
    #[serde(default)]
    pub pinned: bool,
    /// Качество подписью: `1080p`, `1440p`, `2160p`. `None` — бейджа нет.
    #[serde(default)]
    pub quality: Option<String>,
    /// «Над релизом работали»: имена одной строкой.
    #[serde(default)]
    pub workers: Option<String>,
}

#[derive(Serialize)]
struct FilterArgs<'a> {
    filter: &'a Filter,
    page: i64,
}

/// Каталог по условиям отбора.
pub async fn filter_releases(filter: &Filter, page: i64) -> Result<Page<Release>, Failure> {
    call("filter_releases", args(&FilterArgs { filter, page })).await
}

/// Вкладки каталога вместе с условиями: список назначает ядро (ADR-002).
pub async fn catalog_tabs() -> Result<Vec<CatalogTab>, Failure> {
    call("catalog_tabs", JsValue::NULL).await
}

/// Вкладки экрана «Популярное» — тоже от ядра, и тоже с условиями.
///
/// Отдельный список, а не подмножество каталога: у оригинала «Популярное»
/// живёт своим экраном с четырьмя вкладками, и у онгоингов там ещё и
/// потолок по числу серий.
pub async fn popular_tabs() -> Result<Vec<CatalogTab>, Failure> {
    call("popular_tabs", JsValue::NULL).await
}

pub async fn catalog_settings() -> Result<CatalogSettings, Failure> {
    call("catalog_settings", JsValue::NULL).await
}

pub async fn dictionaries() -> Result<Dictionaries, Failure> {
    call("dictionaries", JsValue::NULL).await
}

/// Справочник озвучек. По сети и не быстрый — тянем при открытии панели.
pub async fn voiceover_types() -> Result<Vec<Voiceover>, Failure> {
    call("voiceover_types", JsValue::NULL).await
}

pub async fn random_release() -> Result<Option<Release>, Failure> {
    call("random_release", JsValue::NULL).await
}

// ── обзор и расписание ────────────────────────────────────────────────────

/// Баннер витрины. `release_id` считает ядро: вид перехода — знание про API.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Banner {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: i32,
    #[serde(default)]
    pub action: Option<String>,
}

impl Banner {
    /// Куда ведёт баннер. `None` — вид перехода нам неизвестен.
    pub fn release_id(&self) -> Option<i64> {
        if self.kind != 1 {
            return None;
        }
        self.action.as_deref()?.parse().ok()
    }
}

/// Расписание: семь списков по дням недели.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Schedule {
    #[serde(default)]
    pub monday: Vec<Release>,
    #[serde(default)]
    pub tuesday: Vec<Release>,
    #[serde(default)]
    pub wednesday: Vec<Release>,
    #[serde(default)]
    pub thursday: Vec<Release>,
    #[serde(default)]
    pub friday: Vec<Release>,
    #[serde(default)]
    pub saturday: Vec<Release>,
    #[serde(default)]
    pub sunday: Vec<Release>,
}

impl Schedule {
    pub fn day(&self, name: &str) -> Vec<Release> {
        match name {
            "tuesday" => self.tuesday.clone(),
            "wednesday" => self.wednesday.clone(),
            "thursday" => self.thursday.clone(),
            "friday" => self.friday.clone(),
            "saturday" => self.saturday.clone(),
            "sunday" => self.sunday.clone(),
            _ => self.monday.clone(),
        }
    }
}

/// Блоки «Обзора» одним ответом ядра (`discover/hub` оригинала 11; не
/// ответил — ядро само собирает их из прежних эндпоинтов). `None` — блок
/// не загрузился.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct OverviewHub {
    #[serde(default)]
    pub interesting: Option<Vec<Banner>>,
    #[serde(default)]
    pub discussing: Option<Vec<Release>>,
    #[serde(default)]
    pub watching: Option<Vec<Release>>,
    #[serde(default)]
    pub collections: Option<Vec<Collection>>,
    #[serde(default)]
    pub comments: Option<Vec<Comment>>,
    /// Личные рекомендации; `None` — входа нет.
    #[serde(default)]
    pub recommendations: Option<Vec<Release>>,
}

pub async fn overview_hub() -> Result<OverviewHub, Failure> {
    call("overview_hub", JsValue::NULL).await
}

pub async fn watching_now(page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        page: i64,
    }
    call("watching_now", args(&Args { page })).await
}

/// Личные рекомендации. Без входа отвечает «нужен вход».
///
/// `previous_page` — то, что уже показывали: сервер учитывает его, чтобы
/// не повторяться.
pub async fn recommendations(previous_page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "previousPage")]
        previous_page: i64,
    }
    call("recommendations", args(&Args { previous_page })).await
}

pub async fn schedule() -> Result<Schedule, Failure> {
    call("schedule", JsValue::NULL).await
}

/// Один релиз по идентификатору: баннеру витрины больше нечего показать.
pub async fn release(id: i64) -> Result<Option<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
    }
    call("release", args(&Args { id })).await
}

// ── загрузки ──────────────────────────────────────────────────────────────

/// Состояние загрузки. Ядро отдаёт его как `{state, detail}`: у отказа
/// внутри причина, у остальных — ничего.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct RawStatus {
    state: String,
    #[serde(default)]
    detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DownloadEntry {
    pub id: u64,
    /// Релиз серии: по нему строки группируются, а у группы есть постер.
    #[serde(default)]
    pub release_id: i64,
    /// Озвучка и источник серии: на странице релиза «скачана» — только
    /// серия той озвучки, что сейчас выбрана.
    #[serde(default)]
    pub voiceover_id: i64,
    #[serde(default)]
    pub source_id: i64,
    /// Куда сохранён или будет сохранён файл: по пути запись очереди
    /// находят, когда файл удаляют.
    #[serde(default)]
    pub path: String,
    /// Имя озвучки, если запись его знает.
    #[serde(default)]
    pub voiceover: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub segments_done: usize,
    #[serde(default)]
    pub segments_total: usize,
    #[serde(default)]
    pub bytes: u64,
    #[serde(rename = "status")]
    raw: RawStatus,
}

impl DownloadEntry {
    /// `queued`, `running`, `paused`, `done` или `failed`. `paused` — с V11:
    /// загрузка остановлена человеком и ждёт «Продолжить»; код, который
    /// его не знает, обязан иметь ветку `_`.
    pub fn status(&self) -> &str {
        &self.raw.state
    }

    /// Причина отказа, если он был.
    pub fn error(&self) -> Option<String> {
        self.raw.detail.clone()
    }

    /// Запись для тестов правил показа: состояние — как его отдаёт ядро.
    #[cfg(test)]
    pub fn sample(id: u64, state: &str, segments_done: usize, segments_total: usize) -> Self {
        Self {
            id,
            release_id: 7,
            voiceover_id: 1,
            source_id: 1,
            path: String::new(),
            voiceover: None,
            title: String::new(),
            position: 3,
            segments_done,
            segments_total,
            bytes: 0,
            raw: RawStatus {
                state: state.into(),
                detail: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Downloaded {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub bytes: u64,
    /// Когда файл записан, секунды Unix.
    #[serde(default)]
    pub modified: Option<i64>,
    pub path: String,
    /// Что это за серия, если её скачало приложение: такую можно включить
    /// в плеере без сети. `None` — файл подложен вручную.
    #[serde(default)]
    pub episode: Option<LocalEpisode>,
}

/// Серия из очереди загрузок.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LocalEpisode {
    pub release_id: i64,
    pub source_id: i64,
    pub voiceover_id: i64,
    pub position: i32,
    #[serde(default)]
    pub title: String,
    pub embed_url: String,
    /// Имя озвучки, если очередь его знает.
    #[serde(default)]
    pub voiceover: Option<String>,
}

pub async fn downloads() -> Result<Vec<DownloadEntry>, Failure> {
    call("downloads", JsValue::NULL).await
}

pub async fn library() -> Result<Vec<Downloaded>, Failure> {
    call("library", JsValue::NULL).await
}

pub async fn remove_download(id: u64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: u64,
    }
    call("remove_download", args(&Args { id })).await
}

pub async fn retry_download(id: u64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: u64,
    }
    call("retry_download", args(&Args { id })).await
}

/// Открывает каталог загрузок в файловом менеджере (только десктоп).
pub async fn reveal_downloads() -> Result<(), Failure> {
    call("reveal_downloads", JsValue::NULL).await
}

pub async fn delete_downloaded(path: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        path: &'a str,
    }
    call("delete_downloaded", args(&Args { path })).await
}

// ── загрузки: пауза, шапка, диалог «Скачать серии» (V11, № 6 и № 7) ──────

/// Пауза загрузки: идущая останавливается и оставляет недокачанное, ждущая
/// перестаёт ждать. Состояние записи становится `paused`.
pub async fn pause_download(id: u64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: u64,
    }
    call("pause_download", args(&Args { id })).await
}

/// Снимает паузу: запись возвращается в очередь и продолжит с места.
pub async fn resume_download(id: u64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: u64,
    }
    call("resume_download", args(&Args { id })).await
}

/// «Приостановить все».
pub async fn pause_downloads() -> Result<(), Failure> {
    call("pause_downloads", JsValue::NULL).await
}

/// «Продолжить все».
pub async fn resume_downloads() -> Result<(), Failure> {
    call("resume_downloads", JsValue::NULL).await
}

/// Место на диске и сколько ещё нужно очереди — для шапки «Загрузок».
/// «Мало места» решает ядро (`low_space`), фронт только показывает.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DownloadsSummary {
    #[serde(default)]
    pub free_bytes: Option<u64>,
    #[serde(default)]
    pub queue_bytes_left: u64,
    #[serde(default)]
    pub low_space: bool,
    #[serde(default)]
    pub missing_bytes: u64,
}

pub async fn downloads_summary() -> Result<DownloadsSummary, Failure> {
    call("downloads_summary", JsValue::NULL).await
}

/// Серия для диалога «Скачать серии»: номер и ссылка на плеер.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanEpisode {
    pub position: i32,
    pub embed_url: String,
}

/// Что скачает диалог при каждом выборе: номера серий считает ядро — оно
/// знает, что уже скачано или стоит в очереди.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DownloadPlan {
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub present: usize,
    #[serde(default)]
    pub all: Vec<i32>,
    #[serde(default)]
    pub unwatched: Vec<i32>,
    #[serde(default)]
    pub preferred_quality: u32,
    #[serde(default)]
    pub free_bytes: Option<u64>,
}

pub async fn download_plan(
    release_id: i64,
    source_id: i64,
    episodes: &[PlanEpisode],
    watched: &[i32],
) -> Result<DownloadPlan, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        episodes: &'a [PlanEpisode],
        watched: &'a [i32],
    }
    call(
        "download_plan",
        args(&Args {
            release_id,
            source_id,
            episodes,
            watched,
        }),
    )
    .await
}

/// Качество источника с оценкой размера для обоих выборов диалога.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct SizeOption {
    pub quality: u32,
    #[serde(default)]
    pub unwatched_bytes: u64,
    #[serde(default)]
    pub unwatched_fits: bool,
    #[serde(default)]
    pub all_bytes: u64,
    #[serde(default)]
    pub all_fits: bool,
}

/// Качества источника (от лучшего к худшему) и оценки размера.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct DownloadSizes {
    #[serde(default)]
    pub options: Vec<SizeOption>,
    #[serde(default)]
    pub default_quality: u32,
    #[serde(default)]
    pub preferred_quality: u32,
    #[serde(default)]
    pub free_bytes: Option<u64>,
}

/// Разматывает одну серию и оценивает размер в каждом качестве. Идёт в
/// сеть — диалог на это время показывает заготовки.
pub async fn download_sizes(
    release_id: i64,
    embed_url: &str,
    unwatched: usize,
    all: usize,
    minutes: Option<u32>,
) -> Result<DownloadSizes, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "embedUrl")]
        embed_url: &'a str,
        unwatched: usize,
        all: usize,
        minutes: Option<u32>,
    }
    call(
        "download_sizes",
        args(&Args {
            release_id,
            embed_url,
            unwatched,
            all,
            minutes,
        }),
    )
    .await
}

/// Ставит в очередь серии из диалога одним вызовом. `quality` — выбранное
/// качество; `None` — по настройке плеера. Возвращает, сколько добавилось.
#[allow(clippy::too_many_arguments)]
pub async fn enqueue_downloads(
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    title: String,
    voiceover: Option<String>,
    source: Option<String>,
    quality: Option<u32>,
    episodes: Vec<PlanEpisode>,
) -> Result<usize, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "voiceoverId")]
        voiceover_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        title: String,
        voiceover: Option<String>,
        source: Option<String>,
        quality: Option<u32>,
        episodes: Vec<PlanEpisode>,
    }
    call(
        "enqueue_downloads",
        args(&Args {
            release_id,
            voiceover_id,
            source_id,
            title,
            voiceover,
            source,
            quality,
            episodes,
        }),
    )
    .await
}

// ── коллекции ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Collection {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub creator: Option<Creator>,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub favorites_count: i64,
    /// Сколько у коллекции комментариев.
    #[serde(default)]
    pub comment_count: i64,
    /// Закрытая: видна только владельцу. Своя — значит с замком на карточке.
    #[serde(default)]
    pub is_private: bool,
    /// Сколько релизов в коллекции. В выдаче списка приходит пустым —
    /// сервер кладёт его только на странице самой коллекции.
    #[serde(default)]
    pub release_count: Option<i64>,
    /// Лежит ли в коллекции релиз, о котором спросили: заполнено только в
    /// ответе `own_collections_for_release` (шторка «В коллекцию»).
    #[serde(default)]
    pub has_release: Option<bool>,
    /// Секунды эпохи.
    #[serde(default)]
    pub creation_date: i64,
    #[serde(default)]
    pub last_update_date: i64,
    /// Релизы коллекции в списках вошедшего. Считает ядро; есть только в
    /// ответе страницы коллекции и только когда есть что сказать.
    #[serde(default)]
    pub mine: Option<CollectionMine>,
}

/// «Просмотрено N» и доли по спискам у страницы коллекции — готовое от ядра.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CollectionMine {
    #[serde(default)]
    pub watched: i64,
    #[serde(default)]
    pub in_lists: i64,
    #[serde(default)]
    pub lists: Vec<ListShare>,
}

/// Один список в сводке коллекции: имя как в `components::LISTS`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ListShare {
    pub list: String,
    #[serde(default)]
    pub count: i64,
    /// Доля в процентах от всего, что лежит в списках.
    #[serde(default)]
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Creator {
    /// Номер профиля автора — чтобы открыть его экран.
    #[serde(default)]
    pub id: i64,
    pub login: String,
    /// Ссылка на аватар: есть в ответе страницы коллекции, в поиске — нет.
    #[serde(default)]
    pub avatar: Option<String>,
}

/// Коллекция вместе с состоянием: `found`, `private`, `deleted`, `missing`.
///
/// Приватная и удалённая — не ошибки, а отдельные экраны: API отвечает на
/// них кодами 3 и 4.
#[derive(Debug, Clone, Deserialize)]
pub struct CollectionView {
    pub state: String,
    #[serde(default)]
    pub collection: Option<Collection>,
}

pub async fn collections(page: i64, sort: &str) -> Result<Page<Collection>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        page: i64,
        sort: &'a str,
    }
    call("collections", args(&Args { page, sort })).await
}

pub async fn favorite_collections(page: i64) -> Result<Page<Collection>, Failure> {
    #[derive(Serialize)]
    struct Args {
        page: i64,
    }
    call("favorite_collections", args(&Args { page })).await
}

/// Коллекции профиля; `None` — свои.
pub async fn profile_collections(
    profile_id: Option<i64>,
    page: i64,
) -> Result<Page<Collection>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "profileId")]
        profile_id: Option<i64>,
        page: i64,
    }
    call("profile_collections", args(&Args { profile_id, page })).await
}

/// Комментарии профиля: `target` — `release` или `collection`.
pub async fn profile_comments(
    profile_id: i64,
    target: &str,
    page: i64,
) -> Result<Page<Comment>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "profileId")]
        profile_id: i64,
        target: &'a str,
        page: i64,
    }
    call(
        "profile_comments",
        args(&Args {
            profile_id,
            target,
            page,
        }),
    )
    .await
}

pub async fn collection(id: i64) -> Result<CollectionView, Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
    }
    call("collection", args(&Args { id })).await
}

pub async fn collection_releases(id: i64, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
        page: i64,
    }
    call("collection_releases", args(&Args { id, page })).await
}

/// Коллекции, в которые входит релиз. `sort` — `popular` или `recent`.
pub async fn release_collections(
    release_id: i64,
    page: i64,
    sort: &str,
) -> Result<Page<Collection>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "releaseId")]
        release_id: i64,
        page: i64,
        sort: &'a str,
    }
    call(
        "release_collections",
        args(&Args {
            release_id,
            page,
            sort,
        }),
    )
    .await
}

/// Добавляет релиз в свою коллекцию. Обратной операции у API нет.
pub async fn add_release_to_collection(collection_id: i64, release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "collectionId")]
        collection_id: i64,
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call(
        "add_release_to_collection",
        args(&Args {
            collection_id,
            release_id,
        }),
    )
    .await
}

/// Свои коллекции для шторки «В коллекцию» на релизе.
#[derive(Debug, Clone, Deserialize)]
pub struct OwnCollections {
    pub page: Page<Collection>,
    /// Сколько релизов вмещает коллекция — порог «Заполнена» от ядра.
    #[serde(default)]
    pub capacity: i64,
}

/// Свои коллекции с отметкой `has_release`; с `query` — поиск среди своих.
/// Без входа — отказ «нужен вход».
pub async fn own_collections_for_release(
    release_id: i64,
    query: Option<String>,
    page: i64,
) -> Result<OwnCollections, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        query: Option<String>,
        page: i64,
    }
    call(
        "own_collections_for_release",
        args(&Args {
            release_id,
            query,
            page,
        }),
    )
    .await
}

/// Исход правки коллекции: `outcome` — `changed`, `unchanged`, `full`,
/// `last_release` или `gone`; коллекция после правки, если сервер её вернул.
#[derive(Debug, Clone, Deserialize)]
pub struct CollectionUpdate {
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub collection: Option<Collection>,
}

/// Кладёт релиз в свою коллекцию (`present`) или убирает из неё.
pub async fn set_release_in_collection(
    collection_id: i64,
    release_id: i64,
    present: bool,
) -> Result<CollectionUpdate, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "collectionId")]
        collection_id: i64,
        #[serde(rename = "releaseId")]
        release_id: i64,
        present: bool,
    }
    call(
        "set_release_in_collection",
        args(&Args {
            collection_id,
            release_id,
            present,
        }),
    )
    .await
}

/// Чем кончилось создание коллекции: `created` (с коллекцией),
/// `invalid_title`, `invalid_description`, `invalid_releases`,
/// `limit_reached`.
#[derive(Debug, Clone, Deserialize)]
pub struct CollectionCreated {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub collection: Option<Collection>,
}

/// Новая своя коллекция с этим релизом.
pub async fn create_collection_with_release(
    release_id: i64,
    title: &str,
    is_private: bool,
) -> Result<CollectionCreated, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "releaseId")]
        release_id: i64,
        title: &'a str,
        #[serde(rename = "isPrivate")]
        is_private: bool,
    }
    call(
        "create_collection_with_release",
        args(&Args {
            release_id,
            title,
            is_private,
        }),
    )
    .await
}

pub async fn add_favorite_collection(id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
    }
    call("add_favorite_collection", args(&Args { id })).await
}

pub async fn remove_favorite_collection(id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
    }
    call("remove_favorite_collection", args(&Args { id })).await
}

// ── поиск ─────────────────────────────────────────────────────────────────

/// Поиск релизов сразу по всем полям: название, студия, режиссёр, автор.
///
/// Склейка четырёх выдач живёт в ядре: у API «искать по всему» нет, а
/// логике во фронте не место (ADR-002).
pub async fn search_releases_any(query: &str, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        page: i64,
    }
    call("search_releases_any", args(&Args { query, page })).await
}

/// Поиск коллекций по названию.
pub async fn search_collections(query: &str, page: i64) -> Result<Page<Collection>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        page: i64,
    }
    call("search_collections", args(&Args { query, page })).await
}

/// Поиск профилей по логину.
///
/// Выдача беднее любой другой: десять полей, ровно на строку списка —
/// ни счётчиков, ни статуса, ни «был в сети» (`docs/API.md`). Поэтому
/// строка результата показывает аватар, логин и «в сети», и ничего больше.
pub async fn search_profiles(query: &str, page: i64) -> Result<Page<Profile>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        page: i64,
    }
    call("search_profiles", args(&Args { query, page })).await
}

/// Недавние запросы. Локальные: истории поиска в API нет.
pub async fn search_history_local() -> Result<Vec<String>, Failure> {
    call("search_history_local", JsValue::NULL).await
}

pub fn remember_search(query: String) {
    #[derive(Serialize)]
    struct Args {
        query: String,
    }
    let payload = args(&Args { query });
    leptos::task::spawn_local(async move {
        let _ = invoke("remember_search", payload).await;
    });
}

pub async fn clear_search_history() -> Result<(), Failure> {
    call("clear_search_history", JsValue::NULL).await
}

/// Отмена очистки: вернуть прежние запросы после новых.
pub async fn restore_search_history(queries: Vec<String>) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        queries: Vec<String>,
    }
    call("restore_search_history", args(&Args { queries })).await
}

// ── комментарии ───────────────────────────────────────────────────────────

/// Автор комментария. Это проекция профиля, а не профиль: в комментариях
/// приезжают тринадцать полей вместо девяноста одного.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CommentAuthor {
    pub id: i64,
    #[serde(default)]
    pub login: String,
    /// Показывать только через прокси (`image`): прямые ссылки на CDN
    /// наружу не отдаются (ADR-005).
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub badge_name: Option<String>,
    #[serde(default)]
    pub badge_url: Option<String>,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,
    #[serde(default)]
    pub is_banned: bool,
}

/// Комментарий к релизу или коллекции. Только чтение.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Comment {
    pub id: i64,
    #[serde(default)]
    pub profile: Option<CommentAuthor>,
    #[serde(default)]
    pub message: String,
    /// Секунды эпохи.
    #[serde(default)]
    pub timestamp: i64,
    /// Сумма голосов: бывает отрицательной.
    #[serde(default)]
    pub vote_count: i64,
    /// Свой голос: −1, 0 или +1. Без входа всегда ноль.
    #[serde(default)]
    pub vote: i32,
    /// Текст под плашкой «Нажмите, чтобы прочитать».
    #[serde(default)]
    pub is_spoiler: bool,
    #[serde(default)]
    pub is_edited: bool,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub is_reply: bool,
    /// Сколько ответов — из этого строится «Показать N ответов».
    #[serde(default)]
    pub reply_count: i64,
    /// На какой серии оставлен. Только у комментариев к релизу.
    #[serde(default)]
    pub posted_at_episode: Option<i32>,
    /// Релиз комментария. Нужен «комментариям недели»; в выдаче одного
    /// релиза бывает `null` — там он и так известен.
    #[serde(default)]
    pub release: Option<Release>,
}

/// Порядок комментариев: `newest`, `oldest`, `popular`.
pub async fn release_comments(
    release_id: i64,
    page: i64,
    sort: &str,
) -> Result<Page<Comment>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "releaseId")]
        release_id: i64,
        page: i64,
        sort: &'a str,
    }
    call(
        "release_comments",
        args(&Args {
            release_id,
            page,
            sort,
        }),
    )
    .await
}

/// К чему комментарий — зеркало `anix_api::CommentTarget`.
pub fn comment_target(of: crate::nav::Discussion) -> (&'static str, i64) {
    match of {
        crate::nav::Discussion::Release(id) => ("release", id),
        crate::nav::Discussion::Collection(id) => ("collection", id),
    }
}

/// Ответы на комментарий релиза или коллекции — у каждого свой путь.
pub async fn discussion_replies(
    of: crate::nav::Discussion,
    comment_id: i64,
    page: i64,
    sort: &str,
) -> Result<Page<Comment>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "commentId")]
        comment_id: i64,
        page: i64,
        sort: &'a str,
    }
    let command = match of {
        crate::nav::Discussion::Release(_) => "comment_replies",
        crate::nav::Discussion::Collection(_) => "collection_comment_replies",
    };
    call(
        command,
        args(&Args {
            comment_id,
            page,
            sort,
        }),
    )
    .await
}

/// Пишет комментарий или ответ; возвращает записанный сервером.
pub async fn add_comment(
    of: crate::nav::Discussion,
    message: &str,
    spoiler: bool,
    parent_id: Option<i64>,
    reply_to_profile: Option<i64>,
) -> Result<Option<Comment>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        target: &'a str,
        #[serde(rename = "targetId")]
        target_id: i64,
        message: &'a str,
        spoiler: bool,
        #[serde(rename = "parentId")]
        parent_id: Option<i64>,
        #[serde(rename = "replyToProfile")]
        reply_to_profile: Option<i64>,
    }
    let (target, target_id) = comment_target(of);
    call(
        "add_comment",
        args(&Args {
            target,
            target_id,
            message,
            spoiler,
            parent_id,
            reply_to_profile,
        }),
    )
    .await
}

pub async fn edit_comment(
    of: crate::nav::Discussion,
    comment_id: i64,
    message: &str,
    spoiler: bool,
) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        target: &'a str,
        #[serde(rename = "commentId")]
        comment_id: i64,
        message: &'a str,
        spoiler: bool,
    }
    let (target, _) = comment_target(of);
    call(
        "edit_comment",
        args(&Args {
            target,
            comment_id,
            message,
            spoiler,
        }),
    )
    .await
}

pub async fn delete_comment(of: crate::nav::Discussion, comment_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        target: &'a str,
        #[serde(rename = "commentId")]
        comment_id: i64,
    }
    let (target, _) = comment_target(of);
    call("delete_comment", args(&Args { target, comment_id })).await
}

/// Голос: `up`, `down` или `none`.
pub async fn vote_comment(
    of: crate::nav::Discussion,
    comment_id: i64,
    vote: &str,
) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        target: &'a str,
        #[serde(rename = "commentId")]
        comment_id: i64,
        vote: &'a str,
    }
    let (target, _) = comment_target(of);
    call(
        "vote_comment",
        args(&Args {
            target,
            comment_id,
            vote,
        }),
    )
    .await
}

/// Комментарии коллекции. Порядок — тот же, что у релиза.
pub async fn collection_comments(
    collection_id: i64,
    page: i64,
    sort: &str,
) -> Result<Page<Comment>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "collectionId")]
        collection_id: i64,
        page: i64,
        sort: &'a str,
    }
    call(
        "collection_comments",
        args(&Args {
            collection_id,
            page,
            sort,
        }),
    )
    .await
}

// ── профиль ───────────────────────────────────────────────────────────────

/// Профиль. Полей меньше, чем в ответе (там 91): берём то, что рисуем.
#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    /// Номер профиля: нужен своему профилю, чтобы спросить друзей и оценки —
    /// без токена сервер про «свой» не знает.
    #[serde(default)]
    pub id: i64,
    pub login: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default)]
    pub watching_count: i64,
    #[serde(default)]
    pub plan_count: i64,
    #[serde(default)]
    pub completed_count: i64,
    #[serde(default)]
    pub hold_on_count: i64,
    #[serde(default)]
    pub dropped_count: i64,
    #[serde(default)]
    pub favorite_count: i64,
    #[serde(default)]
    pub collection_count: i64,
    #[serde(default)]
    pub comment_count: i64,
    #[serde(default)]
    pub watched_episode_count: i64,
    /// Минуты. Наружу показываем часами.
    #[serde(default)]
    pub watched_time: i64,
    #[serde(default)]
    pub rating_score: i64,
    /// Что владелец скрыл сам. Уважаем: пустых блоков вместо цифр не рисуем.
    #[serde(default)]
    pub is_stats_hidden: bool,
    #[serde(default)]
    pub is_counts_hidden: bool,
    #[serde(default)]
    pub is_social_hidden: bool,
    #[serde(default)]
    pub vk_page: Option<String>,
    #[serde(default)]
    pub tg_page: Option<String>,
    #[serde(default)]
    pub inst_page: Option<String>,
    #[serde(default)]
    pub tt_page: Option<String>,
    #[serde(default)]
    pub discord_page: Option<String>,
    /// Витрина «смотрел последним». Нераскрытая ссылка приезжает как `null`.
    #[serde(default)]
    pub history: Vec<Option<Release>>,

    // Дальше — то, что появилось вместе с чужими профилями.
    /// Секунды эпохи. Ноль означает «не заполнено», а не 1970 год.
    #[serde(default)]
    pub register_date: i64,
    #[serde(default)]
    pub last_activity_time: i64,
    #[serde(default)]
    pub friend_count: i64,
    /// Владелец закрыл профиль от посторонних.
    #[serde(default)]
    pub is_private: bool,
    /// Значок над именем.
    #[serde(default)]
    pub badge: Option<Badge>,
    /// Роли — чипы под именем, у каждой свой цвет.
    #[serde(default)]
    pub roles: Vec<Role>,
    /// Вкусы: любимые жанры, аудитории и тематики с долями в процентах.
    #[serde(default)]
    pub preferred_genres: Vec<Taste>,
    #[serde(default)]
    pub preferred_audiences: Vec<Taste>,
    #[serde(default)]
    pub preferred_themes: Vec<Taste>,
    /// Динамика просмотра серий по дням.
    #[serde(default)]
    pub watch_dynamics: Vec<WatchDay>,
    /// Друзья превью — три аватара веером. Полный список — `profile_friends`.
    #[serde(default)]
    pub friends_preview: Vec<Friend>,
    /// Оценки превью. Полный список — `profile_release_votes`.
    #[serde(default)]
    pub votes: Vec<Release>,
    /// Мы добавили его в чёрный список.
    #[serde(default)]
    pub is_blocked: bool,
    /// Он добавил нас в чёрный список.
    #[serde(default)]
    pub is_me_blocked: bool,
    /// Не принимает заявки в друзья.
    #[serde(default)]
    pub is_friend_requests_disallowed: bool,
    /// Фон профиля — то, что в оригинале выглядит обложкой. Отдельного
    /// `cover` в ответе нет.
    #[serde(default)]
    pub theme_background_url: Option<String>,
    #[serde(default)]
    pub theme_enabled: bool,
}

/// Значок профиля.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Badge {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    /// Готовая ссылка на картинку значка. Только через прокси (ADR-005).
    #[serde(default)]
    pub image_url: Option<String>,
    /// 0 — картинка, 1 — анимация.
    #[serde(default, rename = "type")]
    pub kind: i32,
}

/// Роль профиля — чип со своим цветом.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Role {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// Цвет шестнадцатеричной строкой, как его задал сервер.
    #[serde(default)]
    pub color: Option<String>,
}

/// Вкус: жанр, аудитория или тематика с долей в процентах.
///
/// Доли до ста не складываются: это доли от всех просмотров, а жанров
/// у релиза несколько.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Taste {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub percentage: i32,
}

/// День динамики просмотра.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WatchDay {
    /// Число месяца. Полную дату даёт `timestamp`.
    #[serde(default)]
    pub day: i32,
    #[serde(default)]
    pub count: i32,
    /// Секунды эпохи.
    #[serde(default)]
    pub timestamp: i64,
}

/// Друг — проекция профиля, как и автор комментария.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Friend {
    pub id: i64,
    #[serde(default)]
    pub login: String,
    /// Только через прокси (`image`): прямые ссылки на CDN не отдаются.
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub badge_url: Option<String>,
    #[serde(default)]
    pub friend_count: i64,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileView {
    #[serde(default)]
    pub profile: Option<Profile>,
    #[serde(default)]
    pub is_mine: bool,
    /// Кто мы друг другу — считает ядро: `me`, `none`, `friend`,
    /// `outgoing` (мы позвали), `incoming` (позвали нас).
    #[serde(default)]
    pub relation: String,
}

#[derive(Serialize)]
struct ProfileArg {
    #[serde(rename = "profileId")]
    profile_id: i64,
}

/// Заявка в друзья или принятие встречной. Ответ — `confirmed`, `sent`
/// или `done`.
pub async fn friend_request_send(profile_id: i64) -> Result<String, Failure> {
    call("friend_request_send", args(&ProfileArg { profile_id })).await
}

/// Отозвать свою заявку или удалить из друзей.
pub async fn friend_request_remove(profile_id: i64) -> Result<String, Failure> {
    call("friend_request_remove", args(&ProfileArg { profile_id })).await
}

/// Отклонить входящую заявку.
pub async fn friend_request_hide(profile_id: i64) -> Result<(), Failure> {
    call("friend_request_hide", args(&ProfileArg { profile_id })).await
}

/// Заявки: `incoming` или `outgoing`.
pub async fn friend_requests(which: &str, page: i64) -> Result<Page<Profile>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        which: &'a str,
        page: i64,
    }
    call("friend_requests", args(&Args { which, page })).await
}

/// Свои настройки и приватность (`profile/preference/my`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Preferences {
    #[serde(default)]
    pub privacy_counts: i32,
    #[serde(default)]
    pub privacy_stats: i32,
    #[serde(default)]
    pub privacy_social: i32,
    #[serde(default)]
    pub privacy_friend_requests: i32,
    #[serde(default)]
    pub is_incognito: bool,
    #[serde(default)]
    pub is_change_avatar_banned: bool,
    #[serde(default)]
    pub ban_change_avatar_expires: i64,
    #[serde(default)]
    pub email_hint: Option<String>,
}

pub async fn preferences() -> Result<Preferences, Failure> {
    call("preferences", JsValue::NULL).await
}

/// `field`: `counts`, `stats`, `social`, `friend_requests`.
pub async fn set_privacy(field: &str, permission: i32) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        field: &'a str,
        permission: i32,
    }
    call("set_privacy", args(&Args { field, permission })).await
}

pub async fn toggle_incognito() -> Result<(), Failure> {
    call("toggle_incognito", JsValue::NULL).await
}

pub async fn set_status(status: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        status: &'a str,
    }
    call("set_status", args(&Args { status })).await
}

/// Ссылки на соцсети.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SocialPages {
    #[serde(default)]
    pub vk_page: String,
    #[serde(default)]
    pub tg_page: String,
    #[serde(default)]
    pub inst_page: String,
    #[serde(default)]
    pub tt_page: String,
    #[serde(default)]
    pub discord_page: String,
}

pub async fn social_pages() -> Result<SocialPages, Failure> {
    call("social_pages", JsValue::NULL).await
}

pub async fn set_social_pages(pages: &SocialPages) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        pages: &'a SocialPages,
    }
    call("set_social_pages", args(&Args { pages })).await
}

/// Можно ли сменить ник: и с какого времени (секунды эпохи).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct LoginInfo {
    #[serde(default)]
    pub is_change_available: bool,
    #[serde(default)]
    pub next_change_available_at: i64,
}

pub async fn login_info() -> Result<LoginInfo, Failure> {
    call("login_info", JsValue::NULL).await
}

pub async fn change_login(login: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        login: &'a str,
    }
    call("change_login", args(&Args { login })).await
}

pub async fn change_password(current: &str, new: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        current: &'a str,
        new: &'a str,
    }
    call("change_password", args(&Args { current, new })).await
}

/// Новый аватар: `data` — base64 без префикса `data:…;base64,`.
pub async fn set_avatar(file_name: &str, mime: &str, data: &str) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "fileName")]
        file_name: &'a str,
        mime: &'a str,
        data: &'a str,
    }
    call(
        "set_avatar",
        args(&Args {
            file_name,
            mime,
            data,
        }),
    )
    .await
}

pub async fn delete_avatar() -> Result<(), Failure> {
    call("delete_avatar", JsValue::NULL).await
}

/// Чёрный список.
pub async fn blocklist(page: i64) -> Result<Page<Profile>, Failure> {
    #[derive(Serialize)]
    struct Args {
        page: i64,
    }
    call("blocklist", args(&Args { page })).await
}

/// Заблокировать или разблокировать.
pub async fn set_blocked(profile_id: i64, blocked: bool) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "profileId")]
        profile_id: i64,
        blocked: bool,
    }
    call(
        "set_blocked",
        args(&Args {
            profile_id,
            blocked,
        }),
    )
    .await
}

/// Профиль. `None` — свой, если есть вход.
pub async fn profile(id: Option<i64>) -> Result<ProfileView, Failure> {
    #[derive(Serialize)]
    struct Args {
        id: Option<i64>,
    }
    call("profile", args(&Args { id })).await
}

/// Друзья профиля. Работает и без входа, если профиль открыт.
pub async fn profile_friends(profile_id: i64, page: i64) -> Result<Page<Friend>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "profileId")]
        profile_id: i64,
        page: i64,
    }
    call("profile_friends", args(&Args { profile_id, page })).await
}

/// Оценённые релизы профиля. Оценка — в `my_vote`, дата — в `voted_at`.
///
/// `sort`: `newest`, `oldest`, `five_stars`, `four_stars`, `three_stars`,
/// `two_stars`, `one_star`. Отбор по звёздам живёт здесь же: у API это не
/// фильтр, а сортировка.
pub async fn profile_release_votes(
    profile_id: i64,
    page: i64,
    sort: &str,
) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "profileId")]
        profile_id: i64,
        page: i64,
        sort: &'a str,
    }
    call(
        "profile_release_votes",
        args(&Args {
            profile_id,
            page,
            sort,
        }),
    )
    .await
}

// ── списки профиля ────────────────────────────────────────────────────────

/// Состояние раздела «Списки», пережившее перезапуск.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListsSettings {
    #[serde(default)]
    pub tab: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub announce: String,
    /// Вид выдачи: `grid` — сетка постеров, `list` — строки с описанием.
    /// Пустая строка — вид по умолчанию.
    #[serde(default)]
    pub view: String,
}

pub async fn lists_settings() -> Result<ListsSettings, Failure> {
    call("lists_settings", JsValue::NULL).await
}

/// Запоминает вкладку, порядок, фильтр анонсов и вид выдачи.
pub fn remember_lists(tab: String, sort: String, announce: String, view: String) {
    #[derive(Serialize)]
    struct Args {
        tab: String,
        sort: String,
        announce: String,
        view: String,
    }
    let payload = args(&Args {
        tab,
        sort,
        announce,
        view,
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_lists_state", payload).await;
    });
}

/// Свой список профиля.
pub async fn bookmarks(
    list: &str,
    page: i64,
    sort: &str,
    announce: &str,
) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        list: &'a str,
        page: i64,
        sort: &'a str,
        announce: &'a str,
    }
    call(
        "bookmarks",
        args(&Args {
            list,
            page,
            sort,
            announce,
        }),
    )
    .await
}

pub async fn favorites(page: i64, sort: &str) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        page: i64,
        sort: &'a str,
    }
    call("favorites", args(&Args { page, sort })).await
}

pub async fn history(page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        page: i64,
    }
    call("history", args(&Args { page })).await
}

/// Поиск внутри списка — серверный: страницы у списка свои.
pub async fn search_in_list(list: &str, query: &str, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        list: &'a str,
        query: &'a str,
        page: i64,
    }
    call("search_in_list", args(&Args { list, query, page })).await
}

pub async fn search_favorites(query: &str, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        page: i64,
    }
    call("search_favorites", args(&Args { query, page })).await
}

pub async fn search_history(query: &str, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
        page: i64,
    }
    call("search_history", args(&Args { query, page })).await
}

/// Случайный релиз из списка. `profile_id` = `None` — свой список.
///
/// `list` — тот же, что у `bookmarks`. Без входа вернёт `None`: спрашивать
/// нечего, это состояние экрана.
pub async fn random_from_list(
    list: &str,
    profile_id: Option<i64>,
) -> Result<Option<Release>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        list: &'a str,
        #[serde(rename = "profileId")]
        profile_id: Option<i64>,
    }
    call("random_from_list", args(&Args { list, profile_id })).await
}

/// Случайный релиз из своего избранного. Требует входа.
pub async fn random_favorite() -> Result<Option<Release>, Failure> {
    call("random_favorite", JsValue::NULL).await
}

/// Случайный релиз из коллекции.
pub async fn random_from_collection(collection_id: i64) -> Result<Option<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "collectionId")]
        collection_id: i64,
    }
    call("random_from_collection", args(&Args { collection_id })).await
}

pub async fn add_to_list(list: &str, release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        list: &'a str,
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call("add_to_list", args(&Args { list, release_id })).await
}

pub async fn remove_from_list(list: &str, release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        list: &'a str,
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call("remove_from_list", args(&Args { list, release_id })).await
}

/// Своя оценка релизу, 1..5. Повторный вызов заменяет прежнюю.
pub async fn vote_release(release_id: i64, vote: u8) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        vote: u8,
    }
    call("vote_release", args(&Args { release_id, vote })).await
}

/// Снимает свою оценку.
pub async fn delete_release_vote(release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call("delete_release_vote", args(&Args { release_id })).await
}

pub async fn add_favorite(release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call("add_favorite", args(&Args { release_id })).await
}

pub async fn remove_favorite(release_id: i64) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call("remove_favorite", args(&Args { release_id })).await
}

/// Релизы одной франшизы. `franchise_id` берётся из `release.related.id`.
pub async fn related(franchise_id: i64, page: i64) -> Result<Page<Release>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "franchiseId")]
        franchise_id: i64,
        page: i64,
    }
    call("related", args(&Args { franchise_id, page })).await
}

/// Франшиза над выдачей поиска (`docs/ux/V11.md`, № 14): сервер сам относит
/// её к запросу.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FranchiseHit {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub count: i64,
    /// До трёх постеров первых частей — прямые ссылки, как `Release.image`.
    #[serde(default)]
    pub images: Vec<String>,
}

/// Годы первой и последней части франшизы.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct FranchiseYears {
    #[serde(default)]
    pub first: Option<i32>,
    #[serde(default)]
    pub last: Option<i32>,
}

/// Годы франшизы из `count` релизов; считает ядро по её списку.
pub async fn franchise_years(franchise_id: i64, count: i64) -> Result<FranchiseYears, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "franchiseId")]
        franchise_id: i64,
        count: i64,
    }
    call(
        "franchise_years",
        args(&Args {
            franchise_id,
            count,
        }),
    )
    .await
}

/// Франшиза запроса или `None`, если сервер её к запросу не относит.
pub async fn search_franchise(query: &str) -> Result<Option<FranchiseHit>, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        query: &'a str,
    }
    call("search_franchise", args(&Args { query })).await
}

/// Окно франшизы вокруг открытого релиза: до трёх частей по порядку выхода.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FranchiseWindow {
    #[serde(default)]
    pub releases: Vec<Release>,
    /// Место первой из показанных частей во франшизе, с нуля.
    #[serde(default)]
    pub start: usize,
    #[serde(default)]
    pub total: i64,
    /// Нашёлся ли открытый релиз в списке франшизы.
    #[serde(default)]
    pub found: bool,
}

/// Текущая часть и её соседи. Какие строки показать, решает ядро: превью
/// из ответа релиза — всегда первые три части франшизы.
pub async fn franchise_window(
    franchise_id: i64,
    release_id: i64,
) -> Result<FranchiseWindow, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "franchiseId")]
        franchise_id: i64,
        #[serde(rename = "releaseId")]
        release_id: i64,
    }
    call(
        "franchise_window",
        args(&Args {
            franchise_id,
            release_id,
        }),
    )
    .await
}

// ── экран релиза ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Source {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub episodes_count: i32,
    /// Качество подписью: `1080p`, `1440p`, `2160p`. `None` — бейджа нет.
    #[serde(default)]
    pub quality: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Episode {
    pub position: i32,
    #[serde(default)]
    pub name: Option<String>,
    /// Ссылка на страницу плеера видеохоста. Размотку делает ядро.
    #[serde(default)]
    pub url: Option<String>,
    /// Серия-филлер: в первоисточнике её нет.
    #[serde(default)]
    pub is_filler: bool,
    /// Качество подписью. `None` — бейджа нет.
    #[serde(default)]
    pub quality: Option<String>,
}

/// Отметка просмотра серии: доля и признак «досмотрено».
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct EpisodeMark {
    pub position: i32,
    #[serde(default)]
    pub percent: u8,
    #[serde(default)]
    pub finished: bool,
    /// Сколько минут осталось, вверх; ноль — неизвестно или досмотрено.
    #[serde(default)]
    pub minutes_left: u32,
}

/// Всё, что нужно экрану релиза, одним ответом.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ReleaseScreenData {
    #[serde(default)]
    pub release: Option<Release>,
    #[serde(default)]
    pub voiceovers: Vec<Voiceover>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub episodes: Vec<Episode>,
    #[serde(default)]
    pub voiceover_id: Option<i64>,
    #[serde(default)]
    pub source_id: Option<i64>,
    #[serde(default)]
    pub marks: Vec<EpisodeMark>,
}

/// Страница релиза одной командой: релиз, озвучки, источники, серии, отметки.
///
/// Одна команда вместо трёх последовательных — открытие стоило 3.1 с.
pub async fn release_screen(
    id: i64,
    voiceover_id: Option<i64>,
    source_id: Option<i64>,
) -> Result<ReleaseScreenData, Failure> {
    #[derive(Serialize)]
    struct Args {
        id: i64,
        #[serde(rename = "voiceoverId")]
        voiceover_id: Option<i64>,
        #[serde(rename = "sourceId")]
        source_id: Option<i64>,
    }
    call(
        "release_screen",
        args(&Args {
            id,
            voiceover_id,
            source_id,
        }),
    )
    .await
}

/// Один из вариантов качества.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlaybackVariant {
    pub quality: u32,
    pub url: String,
}

/// Интервал меток пропуска, в секундах.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SkipRange {
    pub start: f64,
    pub end: f64,
}

/// Метки пропуска, как их разметил резолвер.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SkipMarks {
    #[serde(default)]
    pub opening: Option<SkipRange>,
    #[serde(default)]
    pub ending: Option<SkipRange>,
}

/// Готовая к воспроизведению серия (ADR-017).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Playback {
    /// Ссылка на локальный прокси, а не на CDN (ADR-005).
    pub url: String,
    pub quality: u32,
    #[serde(default)]
    pub variants: Vec<PlaybackVariant>,
    #[serde(default)]
    pub skip: Option<SkipMarks>,
    /// Мс эпохи, после которых ссылку разматывают заново.
    #[serde(default)]
    pub stale_after: f64,
    /// Движки в порядке попыток: `hls`, `native`.
    #[serde(default)]
    pub engines: Vec<String>,
    #[serde(default)]
    pub fixture: bool,
    /// Скачанный файл с диска, а не сеть (этап 4a).
    #[serde(default)]
    pub local: bool,
    /// Мастер-плейлист из всех качеств (этап 4c): смена качества без
    /// перезагрузки и «Авто». `None` — смена качества новой загрузкой.
    #[serde(default)]
    pub master: Option<Master>,
}

/// Мастер-плейлист серии, составленный ядром.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Master {
    pub url: String,
    /// Качества в нём — высота кадра.
    #[serde(default)]
    pub qualities: Vec<u32>,
}

/// Разматывает эмбед и отдаёт проксированные ссылки.
///
/// `max_quality` — потолок качества (понижение при сбое), `fresh` — в
/// обход кэша размоток (сетевая ошибка, устаревшая ссылка).
pub async fn prepare_playback(
    embed_url: &str,
    max_quality: Option<u32>,
    fresh: bool,
) -> Result<Playback, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "embedUrl")]
        embed_url: &'a str,
        #[serde(rename = "maxQuality")]
        max_quality: Option<u32>,
        fresh: bool,
    }
    call(
        "prepare_playback",
        args(&Args {
            embed_url,
            max_quality,
            fresh,
        }),
    )
    .await
}

/// Метки, разложенные по длительности.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SkipLayout {
    #[serde(default)]
    pub opening: Option<SkipRange>,
    #[serde(default)]
    pub ending: Option<SkipRange>,
    #[serde(default)]
    pub ending_at_end: bool,
}

/// Пороги конца серии от ядра — плеер только сравнивает с ними секунду.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EndPolicy {
    #[serde(default)]
    pub ending_start: Option<f64>,
    pub finished_at: f64,
    pub resumable_from: f64,
    pub next_card_at: f64,
    #[serde(default)]
    pub autonext_at: Option<f64>,
    pub autonext_reset_before_end: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlaybackLayout {
    pub skip: SkipLayout,
    pub end: EndPolicy,
}

/// Раскладывает метки серии по длительности; ядро заодно запоминает
/// начало эндинга для «досмотрено».
pub async fn playback_layout(
    release_id: i64,
    source_id: i64,
    position: i32,
    skip: Option<SkipMarks>,
    duration: f64,
) -> Result<PlaybackLayout, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
        skip: Option<SkipMarks>,
        duration: f64,
    }
    call(
        "playback_layout",
        args(&Args {
            release_id,
            source_id,
            position,
            skip,
            duration,
        }),
    )
    .await
}

/// Настройки плеера, общие на всё приложение.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSettings {
    pub rate: f64,
    pub autoplay_next: bool,
    pub auto_skip: bool,
    pub engine: String,
    /// «Авто» в меню качества (этап 4c).
    #[serde(default)]
    pub auto_quality: bool,
    /// Шаг «+N с» у серий без меток (фаза G).
    #[serde(default = "default_skip_forward")]
    pub skip_forward_seconds: u32,
}

fn default_skip_forward() -> u32 {
    85
}

/// Вкладки при запуске; `None` — последняя открытая (фаза G).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StartTabs {
    #[serde(default)]
    pub catalog: Option<String>,
    #[serde(default)]
    pub lists: Option<String>,
}

/// Поведение: вкладки при запуске и память озвучки (фаза G).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Behaviour {
    #[serde(default)]
    pub start_tabs: StartTabs,
    #[serde(default)]
    pub remember_selection: bool,
}

pub async fn behaviour() -> Result<Behaviour, Failure> {
    call("behaviour", JsValue::NULL).await
}

pub async fn set_behaviour(behaviour: &Behaviour) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        behaviour: &'a Behaviour,
    }
    call("set_behaviour", args(&Args { behaviour })).await
}

/// Размер кэша картинок.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct CacheUsage {
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub files: u64,
}

pub async fn image_cache_usage() -> Result<CacheUsage, Failure> {
    call("image_cache_usage", JsValue::NULL).await
}

pub async fn clear_image_cache() -> Result<CacheUsage, Failure> {
    call("clear_image_cache", JsValue::NULL).await
}

pub async fn app_version() -> Result<String, Failure> {
    call("app_version", JsValue::NULL).await
}

/// Пределы восстановления и задержки интерфейса от ядра.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlayerPolicy {
    pub media_recover_interval_ms: u32,
    pub media_recover_max: u32,
    pub quality_steps_max: u32,
    pub fresh_reload_max: u32,
    pub start_watchdog_ms: u32,
    pub stall_check_ms: u32,
    pub autohide_ms: u32,
    /// Автоскрытие после касания (правка 2026-11-12).
    pub autohide_touch_ms: u32,
    #[allow(dead_code, reason = "крутилка буферизации, этап 2c")]
    pub buffering_delay_ms: u32,
    pub progress_every_s: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PlayerSetup {
    pub settings: PlayerSettings,
    pub policy: PlayerPolicy,
    /// Родные контролы вместо своей панели: решает ядро по платформе.
    #[serde(default)]
    pub native_controls: bool,
    /// PiP силами хозяина вебвью (Android): своя кнопка зовёт его.
    #[serde(default)]
    pub host_pip: bool,
    /// Media Session держит хозяин (Android), а не вебвью.
    #[serde(default)]
    pub host_session: bool,
    /// Плеера внутри страницы нет — только полный экран и PiP (Android).
    #[serde(default)]
    pub fullscreen_only: bool,
}

/// Сохраняет настройки плеера; ядро возвращает то, что записало.
pub async fn set_player_settings(settings: &PlayerSettings) -> Result<PlayerSettings, Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        settings: &'a PlayerSettings,
    }
    call("set_player_settings", args(&Args { settings })).await
}

/// Следующая серия — своя или в другой озвучке.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NextEpisode {
    pub position: i32,
    pub voiceover_id: i64,
    pub source_id: i64,
    #[serde(default)]
    pub voiceover_name: String,
    pub same_voiceover: bool,
    pub autoplay: bool,
    pub ask_still_watching: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EpisodeNeighbours {
    #[serde(default)]
    pub previous: Option<i32>,
    #[serde(default)]
    pub next: Option<NextEpisode>,
}

/// Соседи серии: решает ядро, с учётом других озвучек и счётчика
/// автопереходов.
pub async fn episode_neighbours(
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    position: i32,
) -> Result<EpisodeNeighbours, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "voiceoverId")]
        voiceover_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
    }
    call(
        "episode_neighbours",
        args(&Args {
            release_id,
            voiceover_id,
            source_id,
            position,
        }),
    )
    .await
}

/// Серию включил автопереход. Ошибку глотаем.
pub fn player_autoplayed() {
    leptos::task::spawn_local(async move {
        let _ = invoke("player_autoplayed", JsValue::UNDEFINED).await;
    });
}

/// Заранее размотать следующую серию (№38): ядро положит ссылку в кэш,
/// и старт следующей не будет ждать видеохост. Ответа не ждём.
pub fn prefetch_playback(embed_url: &str) {
    #[derive(Serialize)]
    struct Args<'a> {
        #[serde(rename = "embedUrl")]
        embed_url: &'a str,
    }
    let value = args(&Args { embed_url });
    leptos::task::spawn_local(async move {
        let _ = invoke("prefetch_playback", value).await;
    });
}

/// Человек что-то сделал с плеером. Ошибку глотаем.
pub fn player_interaction() {
    leptos::task::spawn_local(async move {
        let _ = invoke("player_interaction", JsValue::UNDEFINED).await;
    });
}

#[wasm_bindgen]
unsafe extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "window"], js_name = getCurrentWindow)]
    fn current_window() -> JsValue;
}

/// Полный экран **окна** — для «театра» плеера (`docs/PLAYER.md` §4.9).
/// Ошибку глотаем: театр перекрывает окно и без этого.
pub fn set_window_fullscreen(on: bool) {
    let window = current_window();
    let Ok(method) = js_sys::Reflect::get(&window, &JsValue::from_str("setFullscreen")) else {
        return;
    };
    if let Ok(method) = method.dyn_into::<js_sys::Function>()
        && let Ok(promise) = method.call1(&window, &JsValue::from_bool(on))
        && let Ok(promise) = promise.dyn_into::<js_sys::Promise>()
    {
        // Дожидаемся, иначе отказ всплыл бы необработанным.
        leptos::task::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        });
    }
}

pub async fn player_setup() -> Result<PlayerSetup, Failure> {
    call("player_setup", JsValue::UNDEFINED).await
}

/// Серия начата: история и отметка на сервере. Зовётся всегда — гостя
/// решает ядро. Ошибку глотаем: смотреть она не мешает.
pub fn record_watch_start(release_id: i64, source_id: i64, position: i32) {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
    }
    let payload = args(&Args {
        release_id,
        source_id,
        position,
    });
    leptos::task::spawn_local(async move {
        if let Err(error) = invoke("record_watch_start", payload).await {
            log(
                "warn",
                &format!(
                    "плеер: отметка серии не ушла: {}",
                    Failure::from_js(error).message
                ),
            );
        }
    });
}

/// Иммерсивный режим театра на Android: полосы спрятаны, ориентация
/// альбомная. На десктопе ядро это поле не исполняет. Ошибку глотаем.
pub fn immersive(on: bool) {
    #[derive(Serialize)]
    struct Order {
        immersive: bool,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    let payload = args(&Args {
        order: Order { immersive: on },
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("player_presentation", payload).await;
    });
}

/// Картинка в картинке силами хозяина (Android, этап 4b): вебвью сам её
/// не умеет. Отвечает, вошли ли.
pub async fn host_pip(width: u32, height: u32) -> bool {
    #[derive(Serialize)]
    struct Order {
        pip: bool,
        #[serde(rename = "pipWidth")]
        pip_width: u32,
        #[serde(rename = "pipHeight")]
        pip_height: u32,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        pip: bool,
    }
    let payload = args(&Args {
        order: Order {
            pip: true,
            pip_width: width,
            pip_height: height,
        },
    });
    call::<Answer>("player_presentation", payload)
        .await
        .is_ok_and(|answer| answer.pip)
}

/// Что играет — для сессии хозяина (Android, №35).
#[derive(Debug, Clone, Serialize)]
pub struct HostMedia {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub rate: f64,
}

/// Состояние для сессии хозяина; `None` — отпустить сессию. Ошибку глотаем.
pub fn host_media(media: Option<HostMedia>) {
    #[derive(Serialize)]
    struct Order {
        #[serde(skip_serializing_if = "Option::is_none")]
        media: Option<HostMedia>,
        #[serde(rename = "mediaRelease", skip_serializing_if = "std::ops::Not::not")]
        media_release: bool,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    let release = media.is_none();
    let payload = args(&Args {
        order: Order {
            media,
            media_release: release,
        },
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("player_presentation", payload).await;
    });
}

/// Закрепить ориентацию экрана (блокировка 🔒, Android). Ошибку глотаем.
pub fn orientation_lock(on: bool) {
    #[derive(Serialize)]
    struct Order {
        #[serde(rename = "orientationLock")]
        orientation_lock: bool,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    let payload = args(&Args {
        order: Order {
            orientation_lock: on,
        },
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("player_presentation", payload).await;
    });
}

/// Видео в PiP вебвью (macOS): скрытое окно не тормозить, пока так —
/// иначе пуск из окна PiP стоит до фокуса на приложение. Ошибку глотаем.
pub fn background_playback(on: bool) {
    #[derive(Serialize)]
    struct Order {
        #[serde(rename = "backgroundPlayback")]
        background_playback: bool,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    let payload = args(&Args {
        order: Order {
            background_playback: on,
        },
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("player_presentation", payload).await;
    });
}

/// Не гасить экран, пока идёт воспроизведение. Ошибку глотаем.
pub fn keep_awake(on: bool) {
    #[derive(Serialize)]
    struct Order {
        #[serde(rename = "keepAwake")]
        keep_awake: bool,
    }
    #[derive(Serialize)]
    struct Args {
        order: Order,
    }
    let payload = args(&Args {
        order: Order { keep_awake: on },
    });
    leptos::task::spawn_local(async move {
        let _ = invoke("player_presentation", payload).await;
    });
}

/// Все серии источника просмотрены или нет — на сервере. Без входа ядро
/// молча ничего не делает: отметки тогда только свои.
pub async fn sync_episodes_watched(
    release_id: i64,
    source_id: i64,
    watched: bool,
) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        watched: bool,
    }
    call(
        "sync_episodes_watched",
        args(&Args {
            release_id,
            source_id,
            watched,
        }),
    )
    .await
}

/// Недосмотренная серия — для полки «Продолжить просмотр». Название и
/// постер ядро хранит рядом с прогрессом: полка открывается и без сети.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Unfinished {
    pub release_id: i64,
    pub voiceover_id: i64,
    pub source_id: i64,
    pub position: i32,
    pub seconds: f64,
    pub duration: Option<f64>,
    pub title: String,
    pub image: Option<String>,
}

/// Недосмотренное, свежее сначала, по одной серии на релиз.
pub async fn continue_watching(limit: usize) -> Result<Vec<Unfinished>, Failure> {
    #[derive(Serialize)]
    struct Args {
        limit: usize,
    }
    call("continue_watching", args(&Args { limit })).await
}

/// С какой секунды продолжать. `None` — сначала; решает ядро, не фронт.
pub async fn resume_position(
    release_id: i64,
    source_id: i64,
    position: i32,
) -> Result<Option<f64>, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
    }
    call(
        "resume_position",
        args(&Args {
            release_id,
            source_id,
            position,
        }),
    )
    .await
}

/// Запоминает просмотренное. Ошибку глотаем: это фоновая запись.
///
/// Отметку для списка серий считает ядро; она уходит в `done`.
#[allow(clippy::too_many_arguments, reason = "контракт команды ядра")]
pub fn remember_progress(
    release_id: i64,
    source_id: i64,
    position: i32,
    voiceover_id: i64,
    seconds: f64,
    duration: Option<f64>,
    title: String,
    image: Option<String>,
    done: impl FnOnce(EpisodeMark) + 'static,
) {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
        #[serde(rename = "voiceoverId")]
        voiceover_id: i64,
        seconds: f64,
        duration: Option<f64>,
        title: String,
        image: Option<String>,
    }
    let payload = args(&Args {
        release_id,
        source_id,
        position,
        voiceover_id,
        seconds,
        duration,
        title,
        image,
    });
    leptos::task::spawn_local(async move {
        if let Ok(value) = invoke("set_watch_progress", payload).await
            && let Ok(mark) = serde_wasm_bindgen::from_value::<EpisodeMark>(value)
        {
            done(mark);
        }
    });
}

/// Ставит серию в очередь загрузки. Возвращает её номер в очереди.
#[allow(clippy::too_many_arguments)]
pub async fn enqueue_download(
    release_id: i64,
    voiceover_id: i64,
    source_id: i64,
    position: i32,
    title: String,
    embed_url: String,
    voiceover: Option<String>,
    source: Option<String>,
) -> Result<u64, Failure> {
    #[derive(Serialize)]
    struct Args {
        #[serde(rename = "releaseId")]
        release_id: i64,
        #[serde(rename = "voiceoverId")]
        voiceover_id: i64,
        #[serde(rename = "sourceId")]
        source_id: i64,
        position: i32,
        title: String,
        #[serde(rename = "embedUrl")]
        embed_url: String,
        voiceover: Option<String>,
        source: Option<String>,
    }
    call(
        "enqueue_download",
        args(&Args {
            release_id,
            voiceover_id,
            source_id,
            position,
            title,
            embed_url,
            voiceover,
            source,
        }),
    )
    .await
}

/// Запоминает выбранную вкладку каталога.
pub fn remember_tab(tab: String) {
    #[derive(Serialize)]
    struct Args {
        tab: String,
    }
    let payload = args(&Args { tab });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_catalog_tab", payload).await;
    });
}

/// Запоминает порядок выдачи.
pub fn remember_sort(sort: i32) {
    #[derive(Serialize)]
    struct Args {
        sort: i32,
    }
    let payload = args(&Args { sort });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_catalog_sort", payload).await;
    });
}

/// Запоминает, открыта ли панель фильтров.
pub fn remember_filters_open(open: bool) {
    #[derive(Serialize)]
    struct Args {
        open: bool,
    }
    let payload = args(&Args { open });
    leptos::task::spawn_local(async move {
        let _ = invoke("set_filters_open", payload).await;
    });
}

/// Сохраняет или убирает «Мою вкладку».
pub async fn set_my_tab(name: Option<String>, filter: Option<Filter>) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args {
        name: Option<String>,
        filter: Option<Filter>,
    }
    call("set_my_tab", args(&Args { name, filter })).await
}

pub async fn current_account() -> Result<Option<Account>, Failure> {
    call("current_account", JsValue::NULL).await
}

pub async fn settings() -> Result<Settings, Failure> {
    call("settings", JsValue::NULL).await
}

/// Закрывает подсказку или возвращает её обратно.
pub async fn set_hint_dismissed(key: &str, dismissed: bool) -> Result<(), Failure> {
    #[derive(Serialize)]
    struct Args<'a> {
        key: &'a str,
        dismissed: bool,
    }
    call("set_hint_dismissed", args(&Args { key, dismissed })).await
}

pub async fn proxy_base() -> Result<String, Failure> {
    call("proxy_base", JsValue::NULL).await
}

/// Платформа от ядра: `android`, `macos`, `windows`, `linux`.
///
/// Фронт не угадывает её сам по `navigator` (ADR-002): что показывать на
/// какой платформе, решает ядро своим признаком.
pub async fn platform() -> Result<String, Failure> {
    call("platform", JsValue::NULL).await
}

/// Адрес прокси.
///
/// Сигналом, а не разовым значением: он приезжает командой моста уже после
/// первой отрисовки, и без реактивности карточки навсегда остались бы со
/// ссылками на CDN напрямую — мимо ресайза и перебора зеркал.
#[derive(Clone, Copy)]
pub struct ProxyBase(pub RwSignal<Option<String>>);

/// Адрес картинки через прокси, уменьшенной под ширину показа.
///
/// Постеры приезжают 600×850, а показываются втрое меньше; плюс основной
/// хост CDN отвечает через раз, и перебором зеркал занимается прокси.
/// Путь зеркалит структуру источника: `/<токен>/img/<ширина>/<схема>/<хост>/<путь>`.
pub fn image(base: &Option<String>, url: &str, width: u32) -> String {
    let Some(base) = base else {
        return url.to_string();
    };
    match url.split_once("://") {
        Some((scheme, rest)) => format!("{base}/img/{width}/{scheme}/{rest}"),
        None => url.to_string(),
    }
}

/// `srcset` из нескольких ширин прокси: браузер берёт ту, что нужна экрану
/// с его плотностью (`sizes` — у картинки). Карточка в 240 на ретине
/// растягивалась в полтора раза, постер героя на телефоне — в два с лишним
/// (`docs/ux/`, фаза 8). Трафика с CDN это не добавляет: прокси и так
/// скачивает исходник 600×850 и уменьшает его у себя.
pub fn image_set(base: &Option<String>, url: &str, widths: &[u32]) -> String {
    widths
        .iter()
        .map(|width| format!("{} {width}w", image(base, url, *width)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Тема, которую хозяин окна прочитал из настроек до загрузки страницы
/// (`src-tauri/src/boot_theme.rs`): скрипт инициализации кладёт её в
/// `window.__ANIX_BOOT_THEME__`. Нет её — «как в системе». Значение не
/// разрешается здесь: `auto` по-прежнему решает фронт по системе.
pub fn boot_theme() -> String {
    web_sys::window()
        .and_then(|window| {
            js_sys::Reflect::get(&window, &JsValue::from_str("__ANIX_BOOT_THEME__")).ok()
        })
        .and_then(|value| value.as_string())
        .filter(|theme| matches!(theme.as_str(), "auto" | "dark" | "light" | "amoled"))
        .unwrap_or_else(|| "auto".to_string())
}

/// Куда ведёт ссылка `anixart://` — зеркало `anix_api::DeepLink`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum DeepLink {
    Release(i64),
    Profile(i64),
    Collection(i64),
    Channel(i64),
    Article(i64),
}

/// Ссылка, с которой запустили приложение, если фронт её ещё не забирал.
pub async fn take_deep_link() -> Result<Option<DeepLink>, Failure> {
    call("take_deep_link", JsValue::NULL).await
}

#[cfg(test)]
mod tests {
    use super::Failure;

    /// Сбой разбора ответа не показывает человеку текст serde.
    #[test]
    fn decode_failure_is_human() {
        let failure = Failure {
            kind: "decode".into(),
            message: "Downloads: Error: missing field `status`".into(),
        };
        let text = failure.human();
        assert_eq!(text, "Что-то пошло не так — попробуйте ещё раз");
        assert!(!text.contains("Error:") && !text.contains('`'));
    }
}
