//! Экран стека со своим контейнером прокрутки.
//!
//! Прокручивается экран, а не страница: тогда шапка с навигацией никуда не
//! уезжает, а у каждого экрана своя позиция. Позицию не приходится угадывать
//! при возврате — содержимое остаётся смонтированным, высота не меняется.

use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::nav;
use crate::shell::Commands;

/// Показан ли экран, на котором живёт компонент.
///
/// Нужно всему, что продолжает работать вне вида: плеер обязан остановиться,
/// список — обновить то, что могло устареть.
#[derive(Clone, Copy)]
pub struct Active(#[allow(dead_code, reason = "читается через is_active")] pub Signal<bool>);

/// Умеет ли экран обновляться — подписан ли на «Обновить».
///
/// Ставит `Commands::on_refresh`. Нужен возврату на устаревший экран:
/// предлагать «Обновить» там, где обновлять нечем, — кнопка в никуда.
#[derive(Clone, Copy)]
pub struct Refreshable(pub StoredValue<bool>);

/// Через сколько отсутствия экран считается устаревшим, мс.
///
/// Десять минут: «Последние» и онгоинги меняются за час не раз, а чаще
/// перезапрашивать незачем — экраны не размонтируются (ADR-011), и
/// возврат через минуту обязан показать то же самое на том же месте.
const STALE_DEFAULT_MS: f64 = 10.0 * 60_000.0;

/// Сколько прокрутки ещё считается «у верха»: там перезапрос не сбивает
/// ни места, ни догруженного — смотреть было не на что, кроме начала.
const STALE_TOP_SLACK: i32 = 48;

thread_local! {
    static STALE_AFTER: std::cell::Cell<f64> = const { std::cell::Cell::new(STALE_DEFAULT_MS) };
}

/// Меняет порог устаревания — для самопроверки: ждать десять минут в
/// прогоне нельзя. Ноль и меньше — вернуть обычный.
pub fn set_stale_after(ms: f64) {
    STALE_AFTER.with(|cell| cell.set(if ms > 0.0 { ms } else { STALE_DEFAULT_MS }));
}

fn stale_after() -> f64 {
    STALE_AFTER.with(std::cell::Cell::get)
}

/// Метрики прокрутки экрана: верх, высота окна экрана, полная высота.
///
/// Нужны догрузке: считать надо расстояние до конца, а не факт видимости
/// маркера. Отдаём сигналом, чтобы обойтись без обработчика на `web_sys`.
#[derive(Clone, Copy)]
pub struct ScrollMetrics(pub RwSignal<(f64, f64, f64)>);

/// Ширина содержимого: читаемая колонка или вся ширина.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// 68ch: описание, настройки, формы — строка длиннее 75 знаков читается хуже.
    Reading,
    /// Страница детали: герой, содержимое и сайдбар. Ограничена, потому что
    /// растягивать этот набор на 2560 нечем — ряд действий и заголовок
    /// расползались на 1648 px, а строка описания всё равно упиралась в 68ch.
    Detail,
    /// Панели: экран сам делит место на панели содержимого (релиз на
    /// десктопе — основная и «Серии»; DESIGN.md, «Layout»). Поля экрана нет,
    /// фон между панелями — фон окна.
    Panes,
    /// Вся ширина: сетки и таблицы. На 2560 зажимать сетку значит оставить
    /// половину окна пустой.
    Full,
}

impl Width {
    fn attr(self) -> &'static str {
        match self {
            Width::Reading => "reading",
            Width::Detail => "detail",
            Width::Panes => "panes",
            Width::Full => "full",
        }
    }
}

/// Порог срабатывания жеста «потянуть, чтобы обновить», px.
///
/// 64 — та же величина, что у `SwipeRefreshLayout` в оригинале: меньше, и
/// обновление срабатывает от обычной попытки промотать список вверх.
const PULL_THRESHOLD: f64 = 64.0;

/// Дальше индикатор не едет, сколько ни тяни.
const PULL_MAX: f64 = 96.0;

/// Сопротивление: индикатор проходит долю пути пальца. Жест перестаёт быть
/// случайным — до порога надо протянуть вдвое больше.
const PULL_RESIST: f64 = 0.5;

/// Сколько крутится индикатор после отпускания.
///
/// Экран не сообщает, когда закончил перезагружаться, а мигнувший на два
/// кадра индикатор читается как «ничего не произошло».
const PULL_SPIN_MS: u64 = 700;

/// Состояние жеста «потянуть, чтобы обновить» у одного экрана.
#[derive(Clone, Copy)]
struct Pull {
    /// Насколько утянут индикатор, px. Ноль — его нет.
    offset: RwSignal<f64>,
    /// Обновление идёт: индикатор крутится, новый жест не слушаем.
    spinning: RwSignal<bool>,
    /// Где палец коснулся экрана. `None` — жест не наш: начали не сверху
    /// или повели вверх.
    start: StoredValue<Option<f64>>,
}

impl Pull {
    fn new() -> Self {
        Self {
            offset: RwSignal::new(0.0),
            spinning: RwSignal::new(false),
            start: StoredValue::new(None),
        }
    }

    /// Палец коснулся экрана. Жест наш, только если список в самом начале.
    fn begin(&self, y: f64, at_top: bool) {
        if self.spinning.try_get_untracked().unwrap_or(false) {
            return;
        }
        self.start.try_set_value(at_top.then_some(y));
    }

    /// Ведёт индикатор за пальцем. `true` — жест наш, прокрутку отменяем.
    fn drag(&self, y: f64, at_top: bool) -> bool {
        let Some(start) = self.start.try_get_value().flatten() else {
            return false;
        };
        let distance = y - start;
        // Повели вверх или экран всё-таки уехал — это обычная прокрутка.
        if distance <= 0.0 || !at_top {
            self.start.try_set_value(None);
            let _ = self.offset.try_set(0.0);
            return false;
        }
        let _ = self.offset.try_set((distance * PULL_RESIST).min(PULL_MAX));
        true
    }

    /// Отпустили. `true` — обновление вызвано.
    fn release(&self, commands: Option<Commands>) -> bool {
        self.start.try_set_value(None);
        let far = self.offset.try_get_untracked().unwrap_or(0.0) >= PULL_THRESHOLD;
        if !far || self.spinning.try_get_untracked().unwrap_or(false) {
            let _ = self.offset.try_set(0.0);
            return false;
        }
        let _ = self.spinning.try_set(true);
        let _ = self.offset.try_set(PULL_THRESHOLD);
        if let Some(commands) = commands {
            // Исполняет показанный экран — тот же путь, что у «Обновить»
            // из меню и по Cmd+R.
            Commands::fire(commands.refresh);
        }
        let pull = *self;
        set_timeout(
            move || {
                // Экран мог уйти вместе со своими сигналами, пока крутилось.
                let _ = pull.spinning.try_set(false);
                let _ = pull.offset.try_set(0.0);
            },
            Duration::from_millis(PULL_SPIN_MS),
        );
        true
    }
}

thread_local! {
    /// Жест показанного экрана: его же дёргает крючок самопроверки.
    static ACTIVE_PULL: RefCell<Option<(Pull, Option<Commands>)>> = const { RefCell::new(None) };
}

/// Палец ли под нами. Под мышью жест не ставится вовсе: тянуть нечем, а
/// колесо прокрутки в начале списка — не просьба обновить.
fn coarse_pointer() -> bool {
    web_sys::window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|query| query.matches())
}

/// Вертикаль первого касания. У `touchend` список `touches` уже пуст, но
/// его координата нам и не нужна.
fn touch_y(event: &web_sys::TouchEvent) -> Option<f64> {
    event.touches().get(0).map(|touch| touch.client_y() as f64)
}

/// Слушатели жеста на контейнере экрана — вместе с узлом, с которого их
/// надо снять.
type TouchClosure = Closure<dyn FnMut(web_sys::TouchEvent)>;
struct PullListeners {
    target: web_sys::EventTarget,
    start: TouchClosure,
    moved: TouchClosure,
    end: TouchClosure,
}

impl PullListeners {
    /// Снимает слушателей; замыкания роняются следом, вместе с `self`.
    fn remove(self) {
        let pairs = [
            ("touchstart", &self.start),
            ("touchmove", &self.moved),
            ("touchend", &self.end),
            ("touchcancel", &self.end),
        ];
        for (kind, closure) in pairs {
            let _ = self
                .target
                .remove_event_listener_with_callback(kind, closure.as_ref().unchecked_ref());
        }
    }
}

/// Стоит ли контейнер, на котором слушают касание, в самом верху.
fn at_top(event: &web_sys::TouchEvent) -> bool {
    event
        .current_target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|element| element.scroll_top() <= 0)
}

/// Ставит жест на контейнер экрана.
///
/// Слушатели вешаются руками, а не через `on:`: Leptos отдаёт касания
/// делегированием на документ, а там `touchmove` пассивный по умолчанию —
/// `preventDefault` молча ничего не делает, и вебвью уводит страницу в
/// свой overscroll вместо нашего индикатора.
///
/// Замыкания **не держат сам элемент** (верх считается по
/// `event.currentTarget`) и не уходят в `forget`: их хранит экран и снимает
/// при уничтожении. Иначе получался цикл «элемент → слушатель → замыкание в
/// памяти wasm → элемент», которого сборщик JS не видит, и каждый закрытый
/// вложенный экран (релиз, коллекция, профиль) навсегда оставался в памяти
/// отсоединённым деревом со всем своим содержимым.
fn install_pull(
    element: &web_sys::HtmlElement,
    pull: Pull,
    commands: Option<Commands>,
    active: Signal<bool>,
) -> PullListeners {
    let target: web_sys::EventTarget = element.clone().into();

    let start = TouchClosure::new(move |event: web_sys::TouchEvent| {
        // Скрытый экран продолжает жить (ADR-011) и касаний не получает,
        // но проверка дешевле, чем рассуждение о том, бывает ли иначе.
        if active.try_get_untracked() != Some(true) {
            return;
        }
        if let Some(y) = touch_y(&event) {
            pull.begin(y, at_top(&event));
        }
    });
    let _ = target.add_event_listener_with_callback("touchstart", start.as_ref().unchecked_ref());

    let moved = TouchClosure::new(move |event: web_sys::TouchEvent| {
        if active.try_get_untracked() != Some(true) {
            return;
        }
        if let Some(y) = touch_y(&event)
            && pull.drag(y, at_top(&event))
        {
            // Иначе поверх нашего индикатора вебвью нарисует свой
            // overscroll, а на iOS ещё и утащит страницу целиком.
            event.prevent_default();
        }
    });
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        "touchmove",
        moved.as_ref().unchecked_ref(),
        &options,
    );

    let end = TouchClosure::new(move |_: web_sys::TouchEvent| {
        pull.release(commands);
    });
    let _ = target.add_event_listener_with_callback("touchend", end.as_ref().unchecked_ref());
    let _ = target.add_event_listener_with_callback("touchcancel", end.as_ref().unchecked_ref());

    PullListeners {
        target,
        start,
        moved,
        end,
    }
}

/// Крючок самопроверки: проиграть жест на показанном экране.
///
/// Нужен потому, что настоящих касаний на маке не бывает вовсе: WebKit там
/// собран без touch-событий, `TouchEvent` в окне нет, и подделать жест
/// нечем. А проверить цепочку «жест → обновление → индикатор» надо на той
/// же машине, где идёт прогон. Ходит через то же состояние, что слушатели.
pub fn simulate_pull(distance: f64) -> String {
    let Some((pull, commands)) = ACTIVE_PULL.with(|slot| *slot.borrow()) else {
        return "жест: показанного экрана нет".to_string();
    };
    let at_top = nav::active_screen().is_none_or(|element| element.scroll_top() <= 0);
    pull.begin(0.0, at_top);
    let taken = pull.drag(distance, at_top);
    let fired = pull.release(commands);
    format!(
        "жест на {} px: {}, {}; слушатели {}",
        distance.round(),
        if taken {
            "принят"
        } else {
            "отклонён"
        },
        if fired {
            "обновление вызвано"
        } else {
            "обновления нет"
        },
        if coarse_pointer() {
            "поставлены"
        } else {
            "не поставлены (указатель точный)"
        },
    )
}

#[component]
pub fn Screen(
    /// Ключ записи стека — под ним хранится позиция и фокус.
    #[prop(into)]
    key: String,
    #[prop(into)] active: Signal<bool>,
    #[prop(default = Width::Full)] width: Width,
    /// Есть ли у экрана своя крупная шапка (релиз, коллекция, чужой
    /// профиль). На телефоне у такого экрана нет строки приложения —
    /// значит, отступать от строки состояния он обязан сам.
    #[prop(default = false)]
    own_header: bool,
    children: Children,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Section>::new();
    provide_context(Active(active));
    let metrics = RwSignal::new((0.0, 0.0, 0.0));
    provide_context(ScrollMetrics(metrics));
    // Под шапкой прокрутилось содержимое — по этому признаку под ней
    // появляется линия `separator` (DESIGN.md, «Шапка»). Memo, а не
    // прямое чтение: прокрутка пишет `metrics` на каждый кадр, а признак
    // меняется только на краю.
    let scrolled = Memo::new(move |_| metrics.get().0 > 0.0);
    let refreshable = StoredValue::new(false);
    provide_context(Refreshable(refreshable));

    let pull = Pull::new();
    let commands = use_context::<Commands>();
    let armed = coarse_pointer();
    if armed {
        // Слушатели ставятся один раз — когда появился узел — и снимаются
        // вместе с экраном. Корень вкладки живёт столько же, сколько окно
        // (ADR-011), но экран поверх стека (релиз, коллекция, профиль)
        // создаётся на каждый заход и уничтожается при «назад».
        let listeners = StoredValue::new_local(None::<PullListeners>);
        Effect::new(move |done: Option<bool>| {
            if done == Some(true) {
                return true;
            }
            let Some(element) = node.get() else {
                return false;
            };
            let installed = install_pull(&element, pull, commands, active);
            // Хранилища уже нет — экран ушёл раньше: снимаем сразу.
            if let Some(Some(orphan)) = listeners.try_update_value(|slot| {
                if slot.is_none() {
                    *slot = Some(installed);
                    None
                } else {
                    Some(installed)
                }
            }) {
                orphan.remove();
            }
            true
        });
        // Сначала снять слушателей, потом уронить их замыкания.
        on_cleanup(move || {
            if let Some(Some(installed)) = listeners.try_update_value(Option::take) {
                installed.remove();
            }
        });
    }

    let restore_key = key.clone();
    Effect::new(move |_| {
        if !active.get() {
            return;
        }
        // Крючок самопроверки дёргает жест показанного экрана, а показан
        // всегда один.
        ACTIVE_PULL.with(|slot| *slot.borrow_mut() = Some((pull, commands)));
        let Some(element) = node.get() else { return };
        let key = restore_key.clone();
        // Микрозадачей, а не сразу: атрибут `hidden` снимает свой эффект, и
        // до него у экрана нет раскладки — `offsetTop` там нулевой, а якорь
        // по нему и считается. Микрозадача выполняется после всех эффектов
        // того же обновления, до отрисовки — подскока не видно.
        //
        // Именно микрозадача, а не `requestAnimationFrame`: кадры не идут,
        // пока окно перекрыто другим, а самопроверка гоняет приложение
        // именно так. Проверено — с rAF восстановление не срабатывало вовсе.
        queue_microtask(move || nav::restore(&key, &element));
    });

    // Возврат на устаревший экран. Отсутствие считается и при уходе на
    // другой экран, и при уходе всего приложения в фон: с фона чаще всего
    // и возвращаются через час. У верха экран тихо перезапрашивает себя; в
    // глубине — нет: перезапрос сбросил бы догруженное и место, поэтому
    // сверху встаёт кнопка «Обновить», как «новые записи» в лентах.
    let away_since = StoredValue::new(None::<f64>);
    let stale = RwSignal::new(false);
    let returned = move || {
        let Some(since) = away_since.try_get_value().flatten() else {
            return;
        };
        away_since.set_value(None);
        if !refreshable.get_value() || js_sys::Date::now() - since < stale_after() {
            return;
        }
        // Микрозадачей и после восстановления прокрутки: эффект выше ставит
        // своё раньше, и место здесь уже то, куда вернулись.
        queue_microtask(move || {
            let top = node
                .get_untracked()
                .map_or(0, |element| element.scroll_top());
            if top <= STALE_TOP_SLACK {
                if let Some(commands) = commands {
                    Commands::fire(commands.refresh);
                }
            } else {
                let _ = stale.try_set(true);
            }
        });
    };
    Effect::new(move |was: Option<bool>| {
        let now = active.get();
        if was == Some(true) && !now {
            away_since.set_value(Some(js_sys::Date::now()));
        }
        if was == Some(false) && now {
            returned();
        }
        now
    });
    // Приложение ушло в фон и вернулось — для показанного экрана это тот же
    // возврат. `visibilitychange` всплывает с документа до окна.
    let hidden = window_event_listener_untyped("visibilitychange", move |_| {
        if !active.get_untracked() {
            return;
        }
        let gone = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.hidden());
        if gone {
            if away_since.get_value().is_none() {
                away_since.set_value(Some(js_sys::Date::now()));
            }
        } else {
            returned();
        }
    });
    on_cleanup(move || hidden.remove());
    // Любое обновление экрана — из меню, жестом, кнопкой — снимает кнопку.
    if let Some(commands) = commands {
        Effect::new(move |previous: Option<u32>| {
            let ticket = commands.refresh.get();
            if previous.is_some_and(|was| was != ticket) && active.get_untracked() {
                stale.set(false);
            }
            ticket
        });
    }

    view! {
        <section
            class="screen"
            node_ref=node
            tabindex="-1"
            data-active=move || if active.get() { "true" } else { "false" }
            data-pull=if armed { "on" } else { "off" }
            data-own-header=if own_header { "true" } else { "false" }
            data-scrolled=move || if scrolled.get() { "true" } else { "false" }
            hidden=move || !active.get()
            on:scroll=move |_| {
                if let Some(element) = node.get() {
                    metrics
                        .set((
                            element.scroll_top() as f64,
                            element.client_height() as f64,
                            element.scroll_height() as f64,
                        ));
                }
            }
        >
            // Индикатор обновления: круг со стрелкой под шапкой, который
            // едет за пальцем и остаётся крутиться, пока экран
            // перезагружается. Липкий, а не абсолютный: прокрутка
            // продолжается под ним.
            <div
                class="screen-pull"
                aria-hidden="true"
                hidden=move || pull.offset.get() <= 0.0 && !pull.spinning.get()
            >
                <div
                    class="screen-pull-dot"
                    style:transform=move || {
                        format!("translate(-50%, {:.1}px)", pull.offset.get())
                    }
                    style:opacity=move || {
                        format!("{:.2}", (pull.offset.get() / PULL_THRESHOLD).clamp(0.0, 1.0))
                    }
                >
                    <span
                        class="screen-pull-mark"
                        class:is-spinning=move || pull.spinning.get()
                        style:transform=move || {
                            format!("rotate({:.0}deg)", pull.offset.get() / PULL_MAX * 300.0)
                        }
                    >
                        <crate::icon::Icon name="arrow-clockwise" size=crate::icon::IconSize::Sm />
                    </span>
                </div>
            </div>
            // Кнопка устаревшего экрана: липкая и нулевой высоты, как
            // индикатор жеста, — содержимое под ней не сдвигается.
            <div class="screen-stale" hidden=move || !stale.get()>
                <button
                    class="screen-stale-button"
                    type="button"
                    data-stale="refresh"
                    on:click=move |_| {
                        stale.set(false);
                        if let Some(element) = node.get_untracked() {
                            element.set_scroll_top(0);
                        }
                        if let Some(commands) = commands {
                            Commands::fire(commands.refresh);
                        }
                    }
                >
                    <crate::icon::Icon name="arrow-clockwise" size=crate::icon::IconSize::Sm />
                    "Обновить"
                </button>
            </div>
            <div class="screen-inner" data-width=width.attr()>
                {children()}
            </div>
        </section>
    }
}

/// Показан ли экран прямо сейчас. Вне экрана считаем, что показан.
///
/// Понадобится плееру и спискам, которые обновляют устаревшее при показе.
#[allow(dead_code, reason = "нужна с приходом плеера и живых списков")]
pub fn is_active() -> Signal<bool> {
    use_context::<Active>()
        .map(|active| active.0)
        .unwrap_or_else(|| Signal::derive(|| true))
}
