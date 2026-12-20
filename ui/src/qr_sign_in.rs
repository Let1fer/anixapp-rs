//! Вход по QR с телефона — блок раздела «Аккаунт» (строка 16 макета
//! `docs/ux/m3/v11.html`, DESIGN.md, «Настройки»).
//!
//! Фронт здесь только показывает: код, срок, опрос, замену устаревшего
//! кода и запоминание входа ведёт ядро (`src-tauri/src/qr_sign_in.rs`).
//! Блок говорит ядру две вещи — «меня видно» и «меня не видно» — и рисует
//! состояния из события `auth://qr`. Таймеров во фронте нет: отсчёт срока
//! приходит от ядра раз в секунду, пока идёт опрос.
//!
//! Экраны не размонтируются (ADR-011): опрос идёт, только пока экран
//! показан, раздел открыт (`screen::is_active`, снятие блока) и на месте
//! блока не стоит форма пароля (`shown`). Форма заменяет блок, не снимая
//! его: ядро на «стоп» код не выбрасывает, и возврат продолжает тот же.

use std::cell::Cell;

use leptos::prelude::*;

use crate::bridge::{self, QrNotice, QrState, QrTrouble};

thread_local! {
    /// Нужен ли опрос сейчас — последнее слово блока.
    static WANTED: Cell<bool> = const { Cell::new(false) };
    /// Что ядру уже сказано.
    static TOLD: Cell<Option<bool>> = const { Cell::new(None) };
    /// Идёт ли разговор с ядром: команды уходят строго по одной.
    static TALKING: Cell<bool> = const { Cell::new(false) };
    /// Просили «Новый QR-код»: уходит той же очередью, что «начать» и
    /// «остановить».
    static REFRESH: Cell<bool> = const { Cell::new(false) };
}

/// Состояние входа по QR на всё приложение: его держит экран настроек, а
/// блок с кодом читает.
///
/// Подписка на событие — здесь, а не в блоке: подтверждение может прийти,
/// когда раздел уже закрыт, и вход всё равно обязан дойти до интерфейса.
pub fn watch(on_signed_in: impl Fn() + 'static) -> RwSignal<QrState> {
    let state = RwSignal::new(QrState::Idle);
    bridge::on_qr_sign_in(move |snapshot| {
        let signed_in = snapshot.state == QrState::SignedIn;
        let _ = state.try_set(snapshot.state);
        if signed_in {
            // Ядро опрос уже закончило: следующая просьба начнёт заново.
            TOLD.with(|told| told.set(Some(false)));
            on_signed_in();
        }
    });
    state
}

/// Доводит ядро до того, чего хочет блок. Команды идут по одной и по
/// порядку: «начать» и «остановить», отправленные подряд двумя задачами,
/// ядро вправе выполнить в любом порядке, и опрос остался бы идти при
/// закрытом разделе. «Новый QR-код» идёт той же очередью: в ядре это
/// «выбросить и начать», и «стоп», вставший посередине, оставил бы опрос
/// идти.
fn settle(state: RwSignal<QrState>) {
    if TALKING.with(|talking| talking.replace(true)) {
        return;
    }
    leptos::task::spawn_local(async move {
        loop {
            let wanted = WANTED.with(Cell::get);
            // Просьба о новом коде при закрытом разделе просто забывается.
            let refresh = REFRESH.with(|refresh| refresh.replace(false)) && wanted;
            if !refresh && TOLD.with(Cell::get) == Some(wanted) {
                break;
            }
            let answer = if refresh {
                bridge::qr_sign_in_refresh().await
            } else if wanted {
                bridge::qr_sign_in_start().await
            } else {
                bridge::qr_sign_in_stop().await
            };
            TOLD.with(|told| told.set(Some(wanted)));
            if let Ok(snapshot) = answer {
                let _ = state.try_set(snapshot.state);
            }
        }
        TALKING.with(|talking| talking.set(false));
    });
}

fn want(wanted: bool, state: RwSignal<QrState>) {
    WANTED.with(|cell| cell.set(wanted));
    settle(state);
}

/// Остаток срока — «4:32».
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Имя состояния для разметки (`data-qr-state`) — по нему смотрит
/// самопроверка.
fn kind(state: &QrState) -> &'static str {
    match state {
        QrState::Idle | QrState::Loading { .. } => "loading",
        QrState::Code { .. } => "code",
        QrState::SignedIn => "signed_in",
        QrState::Expired => "expired",
        QrState::Failed { .. } => "failed",
    }
}

/// Строка состояния под цифрами.
fn status_text(state: &QrState) -> &'static str {
    match state {
        QrState::Idle | QrState::Loading { notice: None } => "Получаем код…",
        QrState::Loading {
            notice: Some(QrNotice::Declined),
        } => "Вход отклонён на телефоне. Получаем новый код…",
        QrState::Loading {
            notice: Some(QrNotice::TooManyAttempts),
        } => "Код введён неверно слишком много раз. Получаем новый код…",
        // Открытая ссылка важнее пояснения о прошлом коде.
        QrState::Code { scanned: true, .. } => "Ссылка открыта на телефоне — введите на нём код",
        QrState::Code { notice: None, .. } => "Ждём телефон",
        QrState::Code {
            notice: Some(QrNotice::Declined),
            ..
        } => "Вход отклонён на телефоне — это новый код",
        QrState::Code {
            notice: Some(QrNotice::TooManyAttempts),
            ..
        } => "Код введён неверно слишком много раз — это новый код",
        QrState::SignedIn => "Вход подтверждён",
        QrState::Expired => "Код устарел. Получите новый, когда телефон будет под рукой.",
        QrState::Failed {
            reason: QrTrouble::Network,
        } => "Не удалось получить код. Проверьте подключение к интернету.",
        QrState::Failed {
            reason: QrTrouble::TooManyRequests,
        } => "Слишком много запросов. Попробуйте через несколько минут.",
        QrState::Failed {
            reason: QrTrouble::Other,
        } => "Не удалось получить код. Попробуйте ещё раз.",
    }
}

/// Хвост строки состояния с отсчётом. Отдельно от фразы: фраза — живая
/// область и читается вслух при смене, а отсчёт меняется каждую секунду.
fn remaining_text(state: &QrState) -> Option<String> {
    match state {
        // Ссылка открыта — человек уже вводит цифры, срок ему не до чтения.
        QrState::Code { scanned: true, .. } => None,
        QrState::Code {
            remaining_s,
            notice: None,
            ..
        } => Some(format!(" · код действует ещё {}", clock(*remaining_s))),
        QrState::Code { remaining_s, .. } => {
            Some(format!(" · действует ещё {}", clock(*remaining_s)))
        }
        _ => None,
    }
}

/// Подпись кнопки под строкой состояния.
fn refresh_label(state: &QrState) -> &'static str {
    match state {
        QrState::Failed { .. } => "Повторить",
        _ => "Новый QR-код",
    }
}

/// Блок «Вход с телефона»: код на белой карточке, три шага, цифры, строка
/// состояния и «Новый QR-код».
#[component]
pub fn QrSignIn(
    state: RwSignal<QrState>,
    /// Блок на виду, а не спрятан под формой пароля, которая встала на его
    /// место (`settings.rs`).
    #[prop(into)]
    shown: Signal<bool>,
) -> impl IntoView {
    // Опрос — только пока экран показан и блок не спрятан формой. Сам блок
    // стоит в разметке, лишь пока открыт раздел «Аккаунт» без входа:
    // снятие блока — тоже «стоп».
    let active = crate::screen::is_active();
    Effect::new(move |_| want(active.get() && shown.get(), state));
    on_cleanup(move || want(false, state));

    let refresh = move |_| {
        if !WANTED.with(Cell::get) {
            return;
        }
        let _ = state.try_set(QrState::Loading { notice: None });
        // Не своей задачей, а очередью `settle`: уход из раздела сразу
        // после нажатия обязан дойти до ядра после обновления, не раньше.
        REFRESH.with(|refresh| refresh.set(true));
        settle(state);
    };

    // Отсчёт приходит каждую секунду; картинку и цифры из-за него не
    // перерисовываем — они за своими `Memo`.
    let code = Memo::new(move |_| match state.get() {
        QrState::Code { size, path, .. } => Some((size, path)),
        _ => None,
    });
    let digits = Memo::new(move |_| match state.get() {
        QrState::Code { pin, .. } => pin.chars().collect::<Vec<_>>(),
        _ => Vec::new(),
    });
    let name = Memo::new(move |_| state.with(kind));
    let text = Memo::new(move |_| state.with(status_text));
    let left = Memo::new(move |_| state.with(remaining_text));
    let button = Memo::new(move |_| state.with(refresh_label));
    let waiting = Memo::new(move |_| {
        state.with(|state| {
            matches!(
                state,
                QrState::Idle | QrState::Loading { .. } | QrState::Code { .. }
            )
        })
    });

    view! {
        <section class="qr-sign-in" data-qr-state=move || name.get() aria-label="Вход с телефона">
            // Карточка всегда белая, в любой теме: код читает камера.
            <div
                class="qr-card"
                class:qr-card--wait=move || name.get() == "loading"
                class:qr-card--off=move || matches!(name.get(), "expired" | "failed")
            >
                {move || code.get().map(|(size, path)| view! {
                    <svg
                        class="qr-code"
                        viewBox=format!("0 0 {size} {size}")
                        shape-rendering="crispEdges"
                        role="img"
                        aria-label="QR-код для входа с телефона"
                    >
                        <path d=path />
                    </svg>
                })}
            </div>
            <div class="qr-guide">
                <h3 class="qr-title">"Вход с телефона"</h3>
                <ol class="qr-steps">
                    <li class="qr-step">
                        <span class="qr-step-n" aria-hidden="true">"1"</span>
                        "Наведите камеру телефона на QR-код"
                    </li>
                    <li class="qr-step">
                        <span class="qr-step-n" aria-hidden="true">"2"</span>
                        "Откройте ссылку — запустится Anixart"
                    </li>
                    <li class="qr-step">
                        <span class="qr-step-n" aria-hidden="true">"3"</span>
                        "Введите на телефоне этот код:"
                    </li>
                </ol>
                // Четыре ячейки стоят и без кода: блок не прыгает, когда
                // код приходит или меняется.
                <div
                    class="qr-digits"
                    role="img"
                    aria-label=move || {
                        let pin: String = digits.get().into_iter().collect();
                        if pin.is_empty() {
                            "Кода для телефона пока нет".to_string()
                        } else {
                            format!("Код для телефона: {pin}")
                        }
                    }
                >
                    {move || {
                        let found = digits.get();
                        (0..found.len().max(4))
                            .map(|index| {
                                let digit = found.get(index).map(char::to_string).unwrap_or_default();
                                view! { <span class="qr-digit" aria-hidden="true">{digit}</span> }
                            })
                            .collect_view()
                    }}
                </div>
                <p class="qr-status">
                    <span class="qr-spin" class:qr-spin--on=move || waiting.get() aria-hidden="true"></span>
                    <span class="qr-status-text">
                        <span role="status">{move || text.get()}</span>
                        <span class="qr-status-left">{move || left.get()}</span>
                    </span>
                </p>
                <button class="btn btn--text qr-refresh" type="button" on:click=refresh>
                    {move || button.get()}
                </button>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(remaining_s: u64, scanned: bool, notice: Option<QrNotice>) -> QrState {
        QrState::Code {
            size: 37,
            path: String::new(),
            pin: "4807".into(),
            remaining_s,
            scanned,
            notice,
        }
    }

    #[test]
    fn clock_shows_minutes_and_two_digit_seconds() {
        assert_eq!(clock(600), "10:00");
        assert_eq!(clock(272), "4:32");
        assert_eq!(clock(65), "1:05");
        assert_eq!(clock(9), "0:09");
        assert_eq!(clock(0), "0:00");
    }

    #[test]
    fn status_line_follows_the_state() {
        assert_eq!(status_text(&QrState::Idle), "Получаем код…");
        assert_eq!(status_text(&code(272, false, None)), "Ждём телефон");
        assert_eq!(
            remaining_text(&code(272, false, None)).as_deref(),
            Some(" · код действует ещё 4:32")
        );
        // Ссылку открыли: фраза оригинала, отсчёта нет.
        assert_eq!(
            status_text(&code(272, true, None)),
            "Ссылка открыта на телефоне — введите на нём код"
        );
        assert_eq!(remaining_text(&code(272, true, None)), None);
        // …и она важнее пояснения о прошлом коде.
        assert_eq!(
            status_text(&code(272, true, Some(QrNotice::Declined))),
            "Ссылка открыта на телефоне — введите на нём код"
        );
    }

    #[test]
    fn a_replaced_code_says_why() {
        let declined = code(598, false, Some(QrNotice::Declined));
        assert!(status_text(&declined).starts_with("Вход отклонён на телефоне"));
        assert_eq!(
            remaining_text(&declined).as_deref(),
            Some(" · действует ещё 9:58")
        );
        let many = code(598, false, Some(QrNotice::TooManyAttempts));
        assert!(status_text(&many).starts_with("Код введён неверно"));
        assert!(
            status_text(&QrState::Loading {
                notice: Some(QrNotice::Declined)
            })
            .contains("новый код")
        );
    }

    #[test]
    fn dead_ends_explain_themselves_and_offer_the_way_out() {
        assert!(status_text(&QrState::Expired).starts_with("Код устарел"));
        assert_eq!(refresh_label(&QrState::Expired), "Новый QR-код");
        for (reason, start) in [
            (QrTrouble::Network, "Не удалось получить код. Проверьте"),
            (QrTrouble::TooManyRequests, "Слишком много запросов"),
            (QrTrouble::Other, "Не удалось получить код. Попробуйте"),
        ] {
            let state = QrState::Failed { reason };
            assert!(status_text(&state).starts_with(start));
            assert_eq!(refresh_label(&state), "Повторить");
            assert_eq!(remaining_text(&state), None);
            assert_eq!(kind(&state), "failed");
        }
    }

    #[test]
    fn markup_state_names_are_stable() {
        // По этим именам смотрит самопроверка (`checkQrSignIn`).
        assert_eq!(kind(&QrState::Idle), "loading");
        assert_eq!(kind(&QrState::Loading { notice: None }), "loading");
        assert_eq!(kind(&code(1, false, None)), "code");
        assert_eq!(kind(&QrState::Expired), "expired");
        assert_eq!(kind(&QrState::SignedIn), "signed_in");
    }
}
