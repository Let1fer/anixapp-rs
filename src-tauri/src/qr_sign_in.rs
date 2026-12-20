//! Вход по QR с телефона: устройство показывает код, телефон подтверждает.
//!
//! Протокол — `anix_api::qr` и `docs/API.md` («Вход по QR»). Здесь всё, что
//! вокруг него: когда просить код, как часто спрашивать состояние, когда
//! код менять и когда сдаться. Фронт ничего из этого не решает (ADR-002):
//! он говорит «раздел открыт» (`qr_sign_in_start`) и «раздел закрыт»
//! (`qr_sign_in_stop`), а дальше рисует состояния из события [`EVENT`].
//!
//! Правила сняты с `QrSignInPresenter` оригинала 11:
//! - состояние спрашиваем раз в `poll_interval` секунд, первый раз — через
//!   тот же интервал после выдачи кода;
//! - код живёт `expires_in` и ещё два интервала опроса сверху;
//! - устаревший код меняем сами, но не больше [`MAX_RENEWALS`] раз подряд:
//!   дальше — «код устарел» и кнопка, иначе забытое окно просило бы коды
//!   сутками;
//! - отказ на телефоне и перебор попыток дают новый код сразу и в счёт
//!   замен не идут;
//! - уход из раздела останавливает опрос, но код не выбрасывает: вернулись
//!   раньше срока — тот же код на экране и опрос продолжается.
//!
//! Токен из подтверждённого входа уходит тем же путём, что при входе по
//! паролю (`bridge::remember_session` → `secrets.json`, ADR-014). В события
//! и в лог не попадают ни он, ни секрет кода, ни сама ссылка.
//!
//! Картинку кода считает ядро (`qrcodegen`, без сети): наружу, сторонним
//! сервисам, содержимое кода не уходит.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anix_api::{QrCode, QrError, QrStatus};
use serde::Serialize;
use tauri::{Emitter, State};
use tokio::time::Instant;

use crate::state::App;

/// Событие с состоянием входа: [`QrSnapshot`].
pub const EVENT: &str = "auth://qr";

/// Сколько раз подряд меняем устаревший код сами (как оригинал).
const MAX_RENEWALS: u32 = 3;
/// Шаг часов: раз в секунду фронту уходит остаток срока.
const TICK: Duration = Duration::from_secs(1);
/// Дольше ответа на опрос не ждём: следующий вопрос важнее зависшего.
const STATUS_TIMEOUT: Duration = Duration::from_secs(15);

/// Есть ли вход по QR на этой платформе.
///
/// Только не на мобильных (решение по строке 16, `docs/ux/V11.md`):
/// телефон в этой схеме — то, чем вход подтверждают, а не то, куда входят.
pub fn available() -> bool {
    available_on(std::env::consts::OS)
}

fn available_on(os: &str) -> bool {
    !matches!(os, "android" | "ios")
}

/// Как устройство назовётся в вопросе телефона «Войти на другом
/// устройстве?». Имя компьютера не шлём: оно чужому серверу ни к чему.
fn device_name(os: &str) -> String {
    let system = match os {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("AnixApp ({system})")
}

/// Почему рядом с кодом стоит пояснение.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    /// Прошлый код отклонили на телефоне.
    Declined,
    /// К прошлому коду слишком много раз ввели не те цифры.
    TooManyAttempts,
}

/// Почему кода нет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    /// Нет связи с сервером.
    Network,
    /// Сервер просит подождать.
    TooManyRequests,
    /// Сервер ответил непонятным, или вход не удалось запомнить.
    Other,
}

/// Что показать человеку.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QrState {
    /// Вход по QR не начат (или уже вошли).
    Idle,
    /// Просим код.
    Loading { notice: Option<Notice> },
    /// Код на экране.
    Code {
        /// Сторона кода в модулях.
        size: u32,
        /// Тёмные модули одним контуром SVG в координатах модулей.
        path: String,
        /// Цифры, которые вводят на телефоне.
        pin: String,
        /// Сколько секунд код ещё действует.
        remaining_s: u64,
        /// Ссылку уже открыли на телефоне.
        scanned: bool,
        notice: Option<Notice>,
    },
    /// Вошли: токен сохранён, фронту пора перечитать аккаунт.
    SignedIn,
    /// Код устарел, и сами мы его больше не меняем.
    Expired,
    /// Кода нет.
    Failed { reason: Trouble },
}

/// В отладочный вывод код не попадает: контур — это та же ссылка с ключом.
impl std::fmt::Debug for QrState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Idle => f.write_str("Idle"),
            Self::Loading { notice } => write!(f, "Loading({notice:?})"),
            Self::Code {
                remaining_s,
                scanned,
                notice,
                ..
            } => write!(f, "Code({remaining_s} с, открыт: {scanned}, {notice:?})"),
            Self::SignedIn => f.write_str("SignedIn"),
            Self::Expired => f.write_str("Expired"),
            Self::Failed { reason } => write!(f, "Failed({reason:?})"),
        }
    }
}

/// Состояние и признак «опрос идёт» — одним ответом.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QrSnapshot {
    pub state: QrState,
    /// Идёт ли работа в фоне: просим код или спрашиваем состояние. По нему
    /// самопроверка видит, что уход из раздела опрос остановил.
    pub polling: bool,
}

/// Контур тёмных модулей: по прямоугольнику на каждый ряд подряд идущих.
fn modules_path(text: &str) -> Option<(u32, String)> {
    use qrcodegen::{QrCode as Matrix, QrCodeEcc};

    let matrix = Matrix::encode_text(text, QrCodeEcc::Medium).ok()?;
    let size = matrix.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            if !matrix.get_module(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < size && matrix.get_module(x, y) {
                x += 1;
            }
            let run = x - start;
            path.push_str(&format!("M{start} {y}h{run}v1h-{run}z"));
        }
    }
    Some((u32::try_from(size).ok()?, path))
}

/// Код на экране и всё, что про него известно.
#[derive(Clone)]
struct Live {
    code: QrCode,
    size: u32,
    path: String,
    /// До этого момента код действует — его и показываем отсчётом.
    expires: Instant,
    /// До этого момента ещё спрашиваем: срок и два интервала сверху.
    deadline: Instant,
    scanned: bool,
    notice: Option<Notice>,
}

impl Live {
    fn new(code: QrCode, notice: Option<Notice>, now: Instant) -> Option<Self> {
        let (size, path) = modules_path(&code.link(anix_api::QR_SITE_URL))?;
        let expires = now + Duration::from_secs(code.expires_in);
        let deadline = expires + Duration::from_secs(2 * code.poll_interval);
        Some(Self {
            code,
            size,
            path,
            expires,
            deadline,
            scanned: false,
            notice,
        })
    }

    fn state(&self, now: Instant) -> QrState {
        QrState::Code {
            size: self.size,
            path: self.path.clone(),
            pin: self.code.pin.clone(),
            remaining_s: self.expires.saturating_duration_since(now).as_secs(),
            scanned: self.scanned,
            notice: self.notice,
        }
    }
}

struct Slot {
    state: QrState,
    live: Option<Live>,
    /// Номер запуска: фоновая задача пишет в состояние, только пока её
    /// номер текущий. Остановка и новый запуск его меняют.
    generation: u64,
    polling: bool,
}

/// Состояние входа по QR. Одно на приложение.
#[derive(Clone)]
pub struct QrSignIn {
    slot: Arc<Mutex<Slot>>,
}

impl Default for QrSignIn {
    fn default() -> Self {
        Self {
            slot: Arc::new(Mutex::new(Slot {
                state: QrState::Idle,
                live: None,
                generation: 0,
                polling: false,
            })),
        }
    }
}

type Emit = Arc<dyn Fn(&QrSnapshot) + Send + Sync>;

/// Чем кончилось наблюдение за кодом.
enum Watched {
    /// Опрос остановили.
    Stopped,
    Confirmed(Box<anix_api::Session>),
    /// Код устарел.
    Lapsed,
    /// Код больше не годится, нужен новый — в счёт замен не идёт.
    Replaced(Option<Notice>),
}

impl QrSignIn {
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        // Отравленный замок — паника в чужом потоке посреди записи пары
        // полей; сами данные от этого не портятся.
        self.slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn snapshot(&self) -> QrSnapshot {
        let slot = self.lock();
        QrSnapshot {
            state: slot.state.clone(),
            polling: slot.polling,
        }
    }

    fn is_current(&self, generation: u64) -> bool {
        self.lock().generation == generation
    }

    /// Пишет состояние, если запуск ещё текущий.
    fn show(&self, generation: u64, state: QrState) -> Option<QrSnapshot> {
        let mut slot = self.lock();
        if slot.generation != generation {
            return None;
        }
        slot.state = state;
        Some(QrSnapshot {
            state: slot.state.clone(),
            polling: slot.polling,
        })
    }

    /// Обновляет код на экране (отсчёт, «ссылка открыта»).
    fn show_live(&self, generation: u64, live: &Live, now: Instant) -> Option<QrSnapshot> {
        let mut slot = self.lock();
        if slot.generation != generation {
            return None;
        }
        slot.live = Some(live.clone());
        slot.state = live.state(now);
        Some(QrSnapshot {
            state: slot.state.clone(),
            polling: slot.polling,
        })
    }

    /// Конец работы этого запуска: состояние и «опрос не идёт».
    fn finish(&self, generation: u64, state: QrState) -> Option<QrSnapshot> {
        let mut slot = self.lock();
        if slot.generation != generation {
            return None;
        }
        slot.live = None;
        slot.polling = false;
        slot.state = state;
        Some(QrSnapshot {
            state: slot.state.clone(),
            polling: false,
        })
    }

    /// Итог, который важнее остановки: вход подтверждён. Пишется при любом
    /// номере запуска и гасит запуск, начатый следом.
    fn conclude(&self, state: QrState) -> QrSnapshot {
        let mut slot = self.lock();
        slot.generation += 1;
        slot.live = None;
        slot.polling = false;
        slot.state = state;
        QrSnapshot {
            state: slot.state.clone(),
            polling: false,
        }
    }

    /// Подтверждение опоздало: вход уже выполнен иначе. Код отработан и
    /// больше не нужен — ни на экране, ни в памяти вместе с секретом, —
    /// даже если раздел закрыли и запуск уже не текущий. Запуск, начатый
    /// следом, не трогаем: он сам решит, что ему показывать.
    fn discard(&self, generation: u64) -> Option<QrSnapshot> {
        let mut slot = self.lock();
        if slot.generation != generation && slot.polling {
            return None;
        }
        slot.generation += 1;
        slot.live = None;
        slot.polling = false;
        slot.state = QrState::Idle;
        Some(QrSnapshot {
            state: QrState::Idle,
            polling: false,
        })
    }

    /// Код, который ещё годится.
    fn valid_live(&self, now: Instant) -> Option<Live> {
        self.lock().live.clone().filter(|live| now < live.deadline)
    }

    /// Начинает или продолжает вход. Уже идёт — ничего не меняет.
    fn start(&self, backend: Backend, emit: Emit) -> QrSnapshot {
        let generation = {
            let mut slot = self.lock();
            if slot.polling {
                return QrSnapshot {
                    state: slot.state.clone(),
                    polling: true,
                };
            }
            slot.generation += 1;
            slot.polling = true;
            let now = Instant::now();
            slot.state = match slot.live.as_ref().filter(|live| now < live.deadline) {
                Some(live) => live.state(now),
                None => {
                    slot.live = None;
                    QrState::Loading { notice: None }
                }
            };
            slot.generation
        };
        let this = self.clone();
        // Зовётся из асинхронной команды, то есть внутри среды tokio.
        tokio::spawn(async move { this.run(generation, backend, emit).await });
        self.snapshot()
    }

    /// Останавливает опрос. Код, если он есть, остаётся до своего срока.
    pub fn stop(&self) -> QrSnapshot {
        let mut slot = self.lock();
        slot.generation += 1;
        slot.polling = false;
        match slot.state {
            // Код остаётся на случай возврата; итоги остаются как есть.
            QrState::Code { .. } | QrState::Expired | QrState::Failed { .. } | QrState::Idle => {}
            QrState::Loading { .. } | QrState::SignedIn => slot.state = QrState::Idle,
        }
        QrSnapshot {
            state: slot.state.clone(),
            polling: false,
        }
    }

    /// Выбрасывает код и всё, что о нём показано.
    pub fn reset(&self) -> QrSnapshot {
        let mut slot = self.lock();
        slot.generation += 1;
        slot.polling = false;
        slot.live = None;
        slot.state = QrState::Idle;
        QrSnapshot {
            state: QrState::Idle,
            polling: false,
        }
    }

    async fn run(&self, generation: u64, backend: Backend, emit: Emit) {
        let tell = |snapshot: Option<QrSnapshot>| {
            if let Some(snapshot) = snapshot {
                emit(&snapshot);
            }
        };
        let mut renewals = 0_u32;
        let mut notice = None;
        loop {
            if !self.is_current(generation) {
                return;
            }
            let live = match self.valid_live(Instant::now()) {
                Some(live) => live,
                None => {
                    tell(self.show(generation, QrState::Loading { notice }));
                    let code = match backend.create().await {
                        Ok(code) => code,
                        Err(error) => {
                            log::warn!("вход по QR: код не получен: {}", log_text(&error));
                            let reason = match error {
                                QrError::TooManyRequests => Trouble::TooManyRequests,
                                QrError::Api(anix_api::ApiError::Network { .. }) => {
                                    Trouble::Network
                                }
                                _ => Trouble::Other,
                            };
                            tell(self.finish(generation, QrState::Failed { reason }));
                            return;
                        }
                    };
                    log::info!(
                        "вход по QR: код выдан на {} с, опрос раз в {} с",
                        code.expires_in,
                        code.poll_interval
                    );
                    let Some(live) = Live::new(code, notice.take(), Instant::now()) else {
                        log::error!("вход по QR: ссылка не уложилась в код");
                        tell(self.finish(
                            generation,
                            QrState::Failed {
                                reason: Trouble::Other,
                            },
                        ));
                        return;
                    };
                    live
                }
            };
            match self.watch(generation, &backend, &emit, live).await {
                Watched::Stopped => return,
                Watched::Confirmed(session) => {
                    // Пока вопрос был в пути, человек мог войти иначе — по
                    // паролю, под другим аккаунтом. Тогда подтверждение
                    // выбрасываем: оно подменило бы аккаунт, в который
                    // только что вошли.
                    if backend.signed_in().await {
                        log::info!("вход по QR: подтверждение опоздало, вход уже выполнен");
                        tell(self.discard(generation));
                        return;
                    }
                    // Иначе подтверждение не теряем, даже если раздел уже
                    // закрыли: человек на телефоне своё дело сделал.
                    let state = match backend.remember(*session).await {
                        Ok(()) => {
                            log::info!("вход по QR: подтверждён на телефоне");
                            QrState::SignedIn
                        }
                        Err(error) => {
                            log::error!("вход по QR: вход не запомнился: {error}");
                            QrState::Failed {
                                reason: Trouble::Other,
                            }
                        }
                    };
                    emit(&self.conclude(state));
                    return;
                }
                Watched::Lapsed => {
                    if renewals >= MAX_RENEWALS {
                        log::info!("вход по QR: код устарел, сами больше не меняем");
                        tell(self.finish(generation, QrState::Expired));
                        return;
                    }
                    renewals += 1;
                    notice = None;
                }
                Watched::Replaced(why) => notice = why,
            }
            // Прежний код больше не показываем и не продолжаем.
            {
                let mut slot = self.lock();
                if slot.generation != generation {
                    return;
                }
                slot.live = None;
            }
        }
    }

    /// Держит код на экране: отсчёт раз в секунду, вопрос о состоянии раз
    /// в интервал.
    async fn watch(
        &self,
        generation: u64,
        backend: &Backend,
        emit: &Emit,
        mut live: Live,
    ) -> Watched {
        let interval = Duration::from_secs(live.code.poll_interval);
        let mut next_poll = Instant::now() + interval;
        loop {
            match self.show_live(generation, &live, Instant::now()) {
                Some(snapshot) => emit(&snapshot),
                None => return Watched::Stopped,
            }
            tokio::time::sleep(TICK).await;
            if !self.is_current(generation) {
                return Watched::Stopped;
            }
            let now = Instant::now();
            if now >= live.deadline {
                return Watched::Lapsed;
            }
            if now < next_poll {
                continue;
            }
            // Вопрос не обрываем остановкой: ответ «подтверждён» сервер
            // может не повторить.
            let answer = tokio::time::timeout(STATUS_TIMEOUT, backend.status(&live.code)).await;
            next_poll = Instant::now() + interval;
            match answer {
                Ok(Ok(QrStatus::Confirmed(session))) => return Watched::Confirmed(session),
                Ok(Ok(QrStatus::Scanned)) => live.scanned = true,
                Ok(Ok(QrStatus::Waiting)) => {}
                Ok(Ok(QrStatus::Expired)) => return Watched::Lapsed,
                Ok(Ok(QrStatus::Declined)) => return Watched::Replaced(Some(Notice::Declined)),
                Ok(Ok(QrStatus::TooManyAttempts)) => {
                    return Watched::Replaced(Some(Notice::TooManyAttempts));
                }
                // Подтверждение без токена: оригинал в этом случае просит
                // новый код.
                Ok(Err(QrError::Malformed)) => return Watched::Replaced(None),
                // Обрыв связи, «подождите» и незнакомый код опрос не
                // прекращают: спросим ещё раз, пока код жив.
                Ok(Err(error)) => {
                    log::debug!("вход по QR: опрос не ответил: {}", log_text(&error));
                }
                Err(_) => log::debug!("вход по QR: опрос не ответил за отведённое время"),
            }
        }
    }
}

/// Откуда берётся код и куда уходит вход.
#[derive(Clone)]
enum Backend {
    /// Настоящий сервер.
    Live(Arc<App>),
    /// Подставной код самопроверки: прогон на кассете не ходит в сеть за
    /// личным и не должен зависеть от живого сервера.
    Staged,
    #[cfg(test)]
    Script(Arc<tests::Script>),
}

impl Backend {
    /// Кассета включена только в прогоне самопроверки без `--live`.
    fn pick(app: &Arc<App>) -> Self {
        let smoke = std::env::var("ANIX_SMOKE").is_ok_and(|value| value == "1");
        if smoke && std::env::var_os("ANIX_CASSETTE").is_some() {
            Self::Staged
        } else {
            Self::Live(Arc::clone(app))
        }
    }

    async fn create(&self) -> Result<QrCode, QrError> {
        match self {
            Self::Live(app) => {
                let device = device_name(std::env::consts::OS);
                app.api().await.qr_create(&device).await
            }
            Self::Staged => Ok(QrCode::new(
                "samoproverka0samoproverka0samopr",
                "-",
                "4807",
                600,
                3,
            )),
            #[cfg(test)]
            Self::Script(script) => script.create(),
        }
    }

    async fn status(&self, code: &QrCode) -> Result<QrStatus, QrError> {
        match self {
            Self::Live(app) => app.api().await.qr_status(code).await,
            Self::Staged => Ok(QrStatus::Waiting),
            #[cfg(test)]
            Self::Script(script) => {
                tokio::time::sleep(script.answer_after()).await;
                script.status()
            }
        }
    }

    /// Выполнен ли вход — каким угодно способом.
    async fn signed_in(&self) -> bool {
        match self {
            Self::Live(app) => app.api().await.signed_in(),
            Self::Staged => false,
            #[cfg(test)]
            Self::Script(script) => script.signed_in(),
        }
    }

    /// Запоминает вход тем же путём, что вход по паролю.
    async fn remember(&self, session: anix_api::Session) -> Result<(), String> {
        match self {
            Self::Live(app) => crate::bridge::remember_session(app, session, "")
                .await
                .map(|_| ())
                .map_err(|error| error.to_string()),
            Self::Staged => Ok(()),
            #[cfg(test)]
            Self::Script(script) => {
                script.remember(session);
                Ok(())
            }
        }
    }
}

/// Что написать в лог об ошибке запроса.
///
/// Неразобранный ответ называем только путём: общий клиент кладёт в текст
/// такой ошибки начало тела, а тело здесь — секрет кода или токен.
/// `anix_api::qr` такую ошибку сюда не пропускает; это второй замок на
/// случай, если она появится другим путём.
fn log_text(error: &QrError) -> String {
    match error {
        QrError::Api(api @ anix_api::ApiError::Malformed { .. }) => {
            format!("{} вернул ответ, который не разобрался", api.path())
        }
        other => other.to_string(),
    }
}

fn emitter(handle: tauri::AppHandle) -> Emit {
    Arc::new(move |snapshot: &QrSnapshot| {
        let _ = handle.emit(EVENT, snapshot);
    })
}

/// Есть ли на этой платформе вход по QR: фронт рисует блок только при «да».
#[tauri::command]
pub fn qr_sign_in_available() -> bool {
    available()
}

/// Раздел входа открыт: показать код и ждать телефон. Повторный вызов
/// безвреден; вошедшему и на мобильных отвечает «не начат».
#[tauri::command]
pub async fn qr_sign_in_start(
    app: State<'_, Arc<App>>,
    qr: State<'_, QrSignIn>,
    handle: tauri::AppHandle,
) -> Result<QrSnapshot, crate::bridge::BridgeError> {
    if !available() || app.api().await.signed_in() {
        return Ok(qr.reset());
    }
    Ok(qr.start(Backend::pick(&app), emitter(handle)))
}

/// Раздел входа закрыт: опрос прекратить. Код живёт до своего срока.
#[tauri::command]
pub fn qr_sign_in_stop(qr: State<'_, QrSignIn>) -> QrSnapshot {
    qr.stop()
}

/// «Новый QR-код»: прежний выбросить и попросить другой.
#[tauri::command]
pub async fn qr_sign_in_refresh(
    app: State<'_, Arc<App>>,
    qr: State<'_, QrSignIn>,
    handle: tauri::AppHandle,
) -> Result<QrSnapshot, crate::bridge::BridgeError> {
    let idle = qr.reset();
    if !available() || app.api().await.signed_in() {
        return Ok(idle);
    }
    Ok(qr.start(Backend::pick(&app), emitter(handle)))
}

/// Что сейчас с входом по QR — без побочных действий.
#[tauri::command]
pub fn qr_sign_in_state(qr: State<'_, QrSignIn>) -> QrSnapshot {
    qr.snapshot()
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Подставной сервер: ответы по очереди, дальше — «код» и «ждём».
    #[derive(Default)]
    pub(super) struct Script {
        creates: Mutex<VecDeque<Result<QrCode, QrError>>>,
        statuses: Mutex<VecDeque<Result<QrStatus, QrError>>>,
        created: Mutex<u32>,
        asked: Mutex<u32>,
        remembered: Mutex<Vec<String>>,
        /// Срок жизни кодов «по умолчанию», с.
        expires_in: u64,
        /// Сколько сервер думает над вопросом о состоянии.
        answer_after: Mutex<Duration>,
        /// Вход уже выполнен другим способом (по паролю).
        signed_in: Mutex<bool>,
    }

    const SECRET: &str = "секрет-кода";
    const TOKEN: &str = "токен-профиля";

    impl Script {
        fn new(expires_in: u64) -> Arc<Self> {
            Arc::new(Self {
                expires_in,
                ..Self::default()
            })
        }

        fn then(self: &Arc<Self>, status: Result<QrStatus, QrError>) -> &Arc<Self> {
            self.statuses.lock().unwrap().push_back(status);
            self
        }

        pub(super) fn create(&self) -> Result<QrCode, QrError> {
            let mut created = self.created.lock().unwrap();
            *created += 1;
            self.creates.lock().unwrap().pop_front().unwrap_or_else(|| {
                Ok(QrCode::new(
                    format!("key-{created}"),
                    SECRET,
                    format!("{:04}", *created),
                    self.expires_in,
                    2,
                ))
            })
        }

        pub(super) fn status(&self) -> Result<QrStatus, QrError> {
            *self.asked.lock().unwrap() += 1;
            self.statuses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(QrStatus::Waiting))
        }

        pub(super) fn remember(&self, session: anix_api::Session) {
            self.remembered.lock().unwrap().push(session.token);
        }

        pub(super) fn signed_in(&self) -> bool {
            *self.signed_in.lock().unwrap()
        }

        pub(super) fn answer_after(&self) -> Duration {
            *self.answer_after.lock().unwrap()
        }

        fn created(&self) -> u32 {
            *self.created.lock().unwrap()
        }

        fn asked(&self) -> u32 {
            *self.asked.lock().unwrap()
        }
    }

    type Seen = Arc<Mutex<Vec<QrSnapshot>>>;

    fn begin(qr: &QrSignIn, script: &Arc<Script>) -> Seen {
        let seen: Seen = Arc::default();
        let sink = Arc::clone(&seen);
        qr.start(
            Backend::Script(Arc::clone(script)),
            Arc::new(move |snapshot: &QrSnapshot| sink.lock().unwrap().push(snapshot.clone())),
        );
        seen
    }

    async fn pass(seconds: u64) {
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }

    fn confirmed() -> Result<QrStatus, QrError> {
        Ok(QrStatus::Confirmed(Box::new(anix_api::Session {
            token: TOKEN.to_owned(),
            profile: None,
        })))
    }

    fn pin(state: &QrState) -> Option<&str> {
        match state {
            QrState::Code { pin, .. } => Some(pin),
            _ => None,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn scan_then_confirm_signs_in_and_leaks_nothing() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        script
            .then(Ok(QrStatus::Waiting))
            .then(Ok(QrStatus::Scanned))
            .then(confirmed());
        let seen = begin(&qr, &script);
        pass(10).await;

        let seen = seen.lock().unwrap().clone();
        assert!(matches!(
            seen.first().map(|s| &s.state),
            Some(QrState::Loading { notice: None })
        ));
        assert!(
            seen.iter()
                .any(|s| matches!(s.state, QrState::Code { scanned: false, .. }))
        );
        assert!(
            seen.iter()
                .any(|s| matches!(s.state, QrState::Code { scanned: true, .. }))
        );
        let last = seen.last().unwrap();
        assert!(matches!(last.state, QrState::SignedIn));
        assert!(!last.polling, "после входа опрос идёт");
        assert!(!qr.snapshot().polling);
        assert_eq!(*script.remembered.lock().unwrap(), [TOKEN]);
        assert_eq!(script.asked(), 3, "после подтверждения спрашивать нечего");

        // Ни токен, ни секрет, ни ключ со ссылкой фронту не уходят.
        for snapshot in &seen {
            let json = serde_json::to_string(snapshot).unwrap();
            for secret in [TOKEN, SECRET, "key-1", "sign-in/qr"] {
                assert!(!json.contains(secret), "в событии «{secret}»: {json}");
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn countdown_ticks_every_second() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        let seen = begin(&qr, &script);
        pass(5).await;
        let left: Vec<u64> = seen
            .lock()
            .unwrap()
            .iter()
            .filter_map(|s| match s.state {
                QrState::Code { remaining_s, .. } => Some(remaining_s),
                _ => None,
            })
            .collect();
        assert!(left.starts_with(&[600, 599, 598, 597]), "{left:?}");
        // Интервал опроса — 2 с: за 5 с спросили дважды, не пять раз.
        assert_eq!(script.asked(), 2);
        qr.stop();
    }

    #[tokio::test(start_paused = true)]
    async fn stale_code_is_renewed_three_times_then_gives_up() {
        let qr = QrSignIn::default();
        // Срок 5 с и два интервала по 2 с сверху — 9 с на код.
        let script = Script::new(5);
        let seen = begin(&qr, &script);
        pass(8).await;
        assert_eq!(script.created(), 1, "код сменили раньше срока");
        pass(60).await;

        assert_eq!(script.created(), 1 + MAX_RENEWALS);
        let snapshot = qr.snapshot();
        assert!(matches!(snapshot.state, QrState::Expired));
        assert!(!snapshot.polling);
        let asked = script.asked();
        pass(60).await;
        assert_eq!(script.asked(), asked, "после «устарел» опрос продолжается");
        assert!(matches!(
            seen.lock().unwrap().last().unwrap().state,
            QrState::Expired
        ));

        // «Новый QR-код» начинает счёт замен заново.
        qr.reset();
        begin(&qr, &script);
        pass(1).await;
        assert_eq!(pin(&qr.snapshot().state), Some("0005"));
        qr.stop();
    }

    #[tokio::test(start_paused = true)]
    async fn server_side_expiry_counts_as_stale() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        script.then(Ok(QrStatus::Expired));
        begin(&qr, &script);
        pass(4).await;
        assert_eq!(script.created(), 2);
        assert_eq!(pin(&qr.snapshot().state), Some("0002"));
        qr.stop();
    }

    #[tokio::test(start_paused = true)]
    async fn decline_and_too_many_attempts_bring_a_new_code_with_a_notice() {
        for (answer, notice) in [
            (QrStatus::Declined, Notice::Declined),
            (QrStatus::TooManyAttempts, Notice::TooManyAttempts),
        ] {
            let qr = QrSignIn::default();
            let script = Script::new(600);
            script.then(Ok(answer));
            let seen = begin(&qr, &script);
            pass(4).await;
            assert_eq!(script.created(), 2);
            match qr.snapshot().state {
                QrState::Code {
                    notice: found, pin, ..
                } => {
                    assert_eq!(found, Some(notice));
                    assert_eq!(pin, "0002");
                }
                _ => panic!("ожидали новый код"),
            }
            // Пояснение видно уже на загрузке нового кода.
            assert!(seen.lock().unwrap().iter().any(|s| {
                s.state
                    == QrState::Loading {
                        notice: Some(notice),
                    }
            }));
            qr.stop();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn stop_keeps_the_code_and_start_resumes_it() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        script.then(Ok(QrStatus::Scanned));
        begin(&qr, &script);
        pass(3).await;
        assert!(qr.snapshot().polling);

        let stopped = qr.stop();
        assert!(!stopped.polling);
        assert_eq!(pin(&stopped.state), Some("0001"), "код выброшен");
        let asked = script.asked();
        pass(30).await;
        assert_eq!(script.asked(), asked, "после остановки опрос идёт");

        // Вернулись раньше срока: тот же код, «открыта» не забыта.
        begin(&qr, &script);
        pass(3).await;
        assert_eq!(script.created(), 1, "вместо продолжения выдан новый код");
        let resumed = qr.snapshot();
        assert!(resumed.polling);
        assert!(matches!(
            resumed.state,
            QrState::Code { scanned: true, remaining_s, .. } if remaining_s < 570
        ));
        assert!(script.asked() > asked);

        // Вернулись после срока: код новый.
        qr.stop();
        pass(700).await;
        begin(&qr, &script);
        pass(1).await;
        assert_eq!(script.created(), 2);
        qr.stop();
    }

    #[tokio::test(start_paused = true)]
    async fn second_start_does_not_spawn_a_second_poll() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        begin(&qr, &script);
        begin(&qr, &script);
        pass(5).await;
        assert_eq!(script.created(), 1);
        assert_eq!(script.asked(), 2);
        qr.stop();
    }

    #[tokio::test(start_paused = true)]
    async fn confirmation_survives_a_stop_that_raced_the_answer() {
        // Раздел закрыли, пока вопрос был в пути, а ответ — «подтверждён»:
        // человек на телефоне своё сделал, вход не теряется.
        let qr = QrSignIn::default();
        let script = Script::new(600);
        script.then(confirmed());
        *script.answer_after.lock().unwrap() = Duration::from_secs(5);
        let seen = begin(&qr, &script);
        pass(3).await;
        assert_eq!(script.remembered.lock().unwrap().len(), 0);
        assert!(!qr.stop().polling);
        pass(10).await;

        assert!(matches!(qr.snapshot().state, QrState::SignedIn));
        assert_eq!(*script.remembered.lock().unwrap(), [TOKEN]);
        assert!(matches!(
            seen.lock().unwrap().last().unwrap().state,
            QrState::SignedIn
        ));
        assert_eq!(script.asked(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn late_confirmation_does_not_replace_another_sign_in() {
        // Вопрос в пути, а человек тем временем вошёл по паролю под другим
        // аккаунтом. Подтверждение с телефона аккаунт не подменяет — ни
        // после остановки, ни если «стоп» от фронта ещё не дошёл.
        for stopped in [true, false] {
            let qr = QrSignIn::default();
            let script = Script::new(600);
            script.then(confirmed());
            *script.answer_after.lock().unwrap() = Duration::from_secs(5);
            let seen = begin(&qr, &script);
            pass(3).await;
            *script.signed_in.lock().unwrap() = true;
            if stopped {
                qr.stop();
            }
            pass(10).await;

            assert!(
                script.remembered.lock().unwrap().is_empty(),
                "подтверждение подменило аккаунт (остановлен: {stopped})"
            );
            let snapshot = qr.snapshot();
            assert!(!snapshot.polling);
            assert!(
                matches!(snapshot.state, QrState::Idle),
                "отработанный код остался: {:?}",
                snapshot.state
            );
            assert!(
                seen.lock()
                    .unwrap()
                    .iter()
                    .all(|s| !matches!(s.state, QrState::SignedIn)),
                "фронту ушло «вошли»"
            );
            assert_eq!(script.asked(), 1, "после входа опрос продолжается");
        }
    }

    #[test]
    fn log_line_names_the_path_and_never_the_body() {
        let body =
            r#"{"code":0,"key":"ключ-кода","secret":"секрет-кода","pin":"1370","expires_in":"x"}"#;
        let source = serde_json::from_str::<u8>(body).unwrap_err();
        let error = QrError::Api(anix_api::ApiError::Malformed {
            path: "auth/qr/create".to_owned(),
            preview: body.to_owned(),
            source,
        });
        let line = log_text(&error);
        assert!(line.contains("auth/qr/create"), "{line}");
        for secret in ["ключ-кода", "секрет-кода", "1370", "secret"] {
            assert!(!line.contains(secret), "«{secret}» в «{line}»");
        }
        // Остальные ошибки говорят своё.
        assert!(log_text(&QrError::Rejected { code: 9 }).contains('9'));
        assert!(
            log_text(&QrError::Unreadable {
                path: "auth/qr/status".to_owned()
            })
            .contains("auth/qr/status")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn failed_create_explains_itself_and_stops() {
        for (error, reason) in [
            (QrError::TooManyRequests, Trouble::TooManyRequests),
            (QrError::Rejected { code: 9 }, Trouble::Other),
            (QrError::Malformed, Trouble::Other),
        ] {
            let qr = QrSignIn::default();
            let script = Script::new(600);
            script.creates.lock().unwrap().push_back(Err(error));
            let seen = begin(&qr, &script);
            pass(5).await;
            let snapshot = qr.snapshot();
            assert!(snapshot.state == QrState::Failed { reason });
            assert!(!snapshot.polling);
            assert_eq!(script.asked(), 0);
            assert_eq!(seen.lock().unwrap().last(), Some(&snapshot));

            // Возврат в раздел пробует заново.
            begin(&qr, &script);
            pass(1).await;
            assert_eq!(pin(&qr.snapshot().state), Some("0002"));
            qr.stop();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn poll_errors_do_not_drop_the_code() {
        let qr = QrSignIn::default();
        let script = Script::new(600);
        script
            .then(Err(QrError::TooManyRequests))
            .then(Err(QrError::Rejected { code: 500 }));
        begin(&qr, &script);
        pass(7).await;
        assert_eq!(script.created(), 1);
        assert_eq!(pin(&qr.snapshot().state), Some("0001"));
        assert!(qr.snapshot().polling);
        qr.stop();
    }

    #[test]
    fn code_is_drawn_as_runs_of_dark_modules() {
        let link = QrCode::new("6vSWrjQxo7IA6Tm7K0Ug9Y3Dqtulxd28", "s", "1370", 600, 3)
            .link(anix_api::QR_SITE_URL);
        let (size, path) = modules_path(&link).unwrap();
        // 71 знак со средней коррекцией — пятая версия, 37 модулей.
        assert_eq!(size, 37);
        assert!(path.starts_with("M0 0h7v1h-7z"), "{}", &path[..40]);
        assert!(
            path.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, 'M' | 'h' | 'v' | 'z' | ' ' | '-'))
        );
        // Площадь контура — число тёмных модулей исходной матрицы.
        let matrix = qrcodegen::QrCode::encode_text(&link, qrcodegen::QrCodeEcc::Medium).unwrap();
        let dark = (0..37)
            .flat_map(|y| (0..37).map(move |x| (x, y)))
            .filter(|&(x, y)| matrix.get_module(x, y))
            .count();
        let drawn: usize = path
            .split('M')
            .filter(|run| !run.is_empty())
            .map(|run| {
                let width = run.split('h').nth(1).unwrap().split('v').next().unwrap();
                width.parse::<usize>().unwrap()
            })
            .sum();
        assert_eq!(drawn, dark);
    }

    #[test]
    fn phones_do_not_get_the_block() {
        assert!(available_on("macos"));
        assert!(available_on("windows"));
        assert!(available_on("linux"));
        assert!(!available_on("android"));
        assert!(!available_on("ios"));
    }

    #[test]
    fn device_is_named_without_the_computer_name() {
        assert_eq!(device_name("macos"), "AnixApp (macOS)");
        assert_eq!(device_name("windows"), "AnixApp (Windows)");
    }
}
