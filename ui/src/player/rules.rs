//! Чистые правила панели плеера (`docs/PLAYER.md` §3, §4.11, §4.12):
//! карта клавиш, время подписью, доступное имя шкалы, видимость кнопки
//! пропуска, шаги скорости. Без DOM — проверяются `cargo test`.

use crate::components::plural;

/// Что сделать по клавише.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyAction {
    TogglePlay,
    /// Сдвиг позиции на столько секунд.
    Seek(f64),
    /// Громкость на столько (доля, ±0,05).
    Volume(f64),
    ToggleMute,
    Fullscreen,
    Skip,
    NextEpisode,
    PreviousEpisode,
    /// Скорость на шаг вверх или вниз.
    Rate(i32),
    /// Доля длительности: 0–9 → 0–90 %.
    Fraction(f64),
    Start,
    End,
    /// Покадрово: пауза и шаг на кадр назад (−1) или вперёд (+1) (№40).
    Frame(i32),
    /// Справка по клавишам «?» (№40).
    Help,
}

/// Клавиша по физическому коду (`e.code`), а не по символу: в русской
/// раскладке F приходит как «а» (замер M2).
///
/// `shift` — зажат ли Shift. Сочетания с Cmd, Ctrl и Alt сюда не доходят:
/// их отсекает вызывающий.
pub fn key_action(code: &str, shift: bool) -> Option<KeyAction> {
    Some(match code {
        "Space" | "KeyK" => KeyAction::TogglePlay,
        "KeyJ" => KeyAction::Seek(-10.0),
        "KeyL" => KeyAction::Seek(10.0),
        "ArrowLeft" => KeyAction::Seek(if shift { -10.0 } else { -5.0 }),
        "ArrowRight" => KeyAction::Seek(if shift { 10.0 } else { 5.0 }),
        "ArrowUp" => KeyAction::Volume(0.05),
        "ArrowDown" => KeyAction::Volume(-0.05),
        "KeyM" => KeyAction::ToggleMute,
        "KeyF" => KeyAction::Fullscreen,
        "KeyS" => KeyAction::Skip,
        "KeyN" if shift => KeyAction::NextEpisode,
        "KeyP" if shift => KeyAction::PreviousEpisode,
        "Comma" if shift => KeyAction::Rate(-1),
        "Period" if shift => KeyAction::Rate(1),
        "Comma" => KeyAction::Frame(-1),
        "Period" => KeyAction::Frame(1),
        "Slash" if shift => KeyAction::Help,
        "Home" => KeyAction::Start,
        "End" => KeyAction::End,
        _ => {
            let digit = code.strip_prefix("Digit")?.parse::<u8>().ok()?;
            KeyAction::Fraction(f64::from(digit) / 10.0)
        }
    })
}

/// Длительность кадра для покадрового шага. У kodik 23,976 кадра в
/// секунду; точнее знать нельзя — `<video>` частоту кадров не сообщает.
pub const FRAME_SECONDS: f64 = 1.0 / 23.976;

/// Справка «?»: клавиша и что она делает (§4.11).
pub const KEY_HELP: [(&str, &str); 14] = [
    ("Пробел, K", "пуск и пауза"),
    ("J / L", "10 секунд назад и вперёд"),
    ("← / →", "5 секунд, с Shift — 10"),
    ("↑ / ↓", "громкость"),
    ("M", "звук"),
    ("F", "полный экран"),
    ("S", "пропустить опенинг или вперёд"),
    ("Shift+N / Shift+P", "следующая и предыдущая серия"),
    ("< / >", "скорость"),
    (", / .", "кадр назад и вперёд, на паузе"),
    ("0–9", "перейти к 0–90 % серии"),
    ("Home / End", "начало и конец"),
    ("?", "эта справка"),
    ("Esc", "закрыть меню, выйти из полного экрана"),
];

/// Справка «?» с шагом перемотки из настроек: строка S называет оба
/// действия — «Пропустить опенинг или вперёд на 85 с» (`docs/archive/PLAYER-UX.md`,
/// 1.3).
pub fn key_help(step: f64) -> Vec<(&'static str, String)> {
    KEY_HELP
        .iter()
        .map(|(keys, what)| {
            let what = if *keys == "S" {
                format!("Пропустить опенинг или вперёд на {} с", step.round())
            } else {
                (*what).to_string()
            };
            (*keys, what)
        })
        .collect()
}

/// Сегмент меток пропуска.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Opening,
    Ending,
}

impl Segment {
    pub fn index(self) -> usize {
        match self {
            Self::Opening => 0,
            Self::Ending => 1,
        }
    }
}

/// Сколько держать палец, чтобы включилось ×2 (№30).
pub const LONG_PRESS_MS: u32 = 500;

/// Скорость на время долгого нажатия: вдвое от текущей, но не выше 3×
/// (№30, оригинал). `None` — быстрее уже некуда.
pub fn boost_rate(current: f64) -> Option<f64> {
    let boosted = (current * 2.0).min(3.0);
    (boosted > current + 0.01).then_some(boosted)
}

/// Сколько плашка автопропуска ждёт «Отмены» (№15, Jellyfin).
pub const AUTOSKIP_DELAY_MS: u32 = 2_000;

/// Какой сегмент пропустить сам (№15): тот, где сейчас позиция, если
/// его не запретили — «Отменой» или ручной перемоткой внутрь. Окно то же,
/// что у кнопки пропуска: в последние 3 с сегмента прыгать уже незачем.
pub fn autoskip_segment(
    time: f64,
    opening: Option<(f64, f64)>,
    ending: Option<(f64, f64)>,
    banned: [bool; 2],
) -> Option<Segment> {
    [(Segment::Opening, opening), (Segment::Ending, ending)]
        .into_iter()
        .find_map(|(segment, span)| {
            let (start, end) = span?;
            (!banned[segment.index()] && time >= start && skip_visible(time, start, end))
                .then_some(segment)
        })
}

/// В какой сегмент попала ручная перемотка — его автопропуск запрещается
/// до конца серии (§4.12).
pub fn segment_at(
    time: f64,
    opening: Option<(f64, f64)>,
    ending: Option<(f64, f64)>,
) -> Option<Segment> {
    [(Segment::Opening, opening), (Segment::Ending, ending)]
        .into_iter()
        .find_map(|(segment, span)| {
            let (start, end) = span?;
            (time >= start && time < end).then_some(segment)
        })
}

/// Масштаб кадра (№39): вписать (поля), растянуть, заполнить с обрезкой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Contain,
    Fill,
    Cover,
}

impl Fit {
    pub const ALL: [Fit; 3] = [Fit::Contain, Fit::Fill, Fit::Cover];

    pub fn attr(self) -> &'static str {
        match self {
            Self::Contain => "contain",
            Self::Fill => "fill",
            Self::Cover => "cover",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Contain => "Вписать",
            Self::Fill => "Растянуть",
            Self::Cover => "Заполнить",
        }
    }
}

/// Скорости меню — десять, как в оригинале (`menu/player_speed.xml`): 2,25 и
/// 2,75 там нет, и сетка из двенадцати занимала пол-кадра.
pub const RATES: [f64; 10] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// Соседняя скорость из меню.
pub fn step_rate(current: f64, step: i32) -> f64 {
    let index = RATES
        .iter()
        .position(|rate| (rate - current).abs() < 0.01)
        .unwrap_or(3) as i32;
    RATES[(index + step).clamp(0, RATES.len() as i32 - 1) as usize]
}

/// Скорость подписью: «1×», «1,5×», «0,25×».
pub fn rate_label(rate: f64) -> String {
    let text = format!("{rate}").replace('.', ",");
    format!("{text}×")
}

/// Время подписью: «4:05», «23:40», «1:02:03». Отрицательное и не число —
/// ноль.
pub fn clock(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let (hours, minutes, secs) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// Длительность словами для экранного диктора: «12 минут 34 секунды».
pub fn spoken(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as i64
    } else {
        0
    };
    let (hours, minutes, secs) = (total / 3600, total / 60 % 60, total % 60);
    let mut parts = Vec::new();
    if hours > 0 {
        parts.push(format!("{hours} {}", plural(hours, "час", "часа", "часов")));
    }
    if minutes > 0 {
        parts.push(format!(
            "{minutes} {}",
            plural(minutes, "минута", "минуты", "минут")
        ));
    }
    if secs > 0 || parts.is_empty() {
        parts.push(format!(
            "{secs} {}",
            plural(secs, "секунда", "секунды", "секунд")
        ));
    }
    parts.join(" ")
}

/// `aria-valuetext` шкалы: «12 минут 34 секунды из 23 минут 40 секунд».
///
/// «Из» требует родительного падежа: «из 23 минут», «из 1 минуты».
pub fn timeline_text(time: f64, duration: f64) -> String {
    if !duration.is_finite() || duration <= 0.0 {
        return spoken(time);
    }
    format!("{} из {}", spoken(time), spoken_genitive(duration))
}

fn spoken_genitive(seconds: f64) -> String {
    let total = seconds.floor() as i64;
    let (hours, minutes, secs) = (total / 3600, total / 60 % 60, total % 60);
    let mut parts = Vec::new();
    // Родительный: «1 часа», «2 часов»; «1 минуты», «5 минут».
    let word = |count: i64, one: &'static str, many: &'static str| {
        if count % 10 == 1 && count % 100 != 11 {
            one
        } else {
            many
        }
    };
    if hours > 0 {
        parts.push(format!("{hours} {}", word(hours, "часа", "часов")));
    }
    if minutes > 0 {
        parts.push(format!("{minutes} {}", word(minutes, "минуты", "минут")));
    }
    if secs > 0 || parts.is_empty() {
        parts.push(format!("{secs} {}", word(secs, "секунды", "секунд")));
    }
    parts.join(" ")
}

/// Доля пройденного, 0–1.
pub fn fraction(time: f64, duration: f64) -> f64 {
    if !duration.is_finite() || duration <= 0.0 || !time.is_finite() {
        return 0.0;
    }
    (time / duration).clamp(0.0, 1.0)
}

/// Кнопку пропуска видно от `start − 0,35 с` до `end − 3 с` (§4.12).
pub fn skip_visible(time: f64, start: f64, end: f64) -> bool {
    time >= start - 0.35 && time < end - 3.0
}

/// Шаг перемотки по умолчанию, пока не пришли настройки (№14,
/// `SwiftPlayerActivity:3051`).
pub const SKIP_FORWARD_SECONDS: f64 = 85.0;

/// Что сделает кнопка перемотки ⏩ и клавиша S (`docs/archive/PLAYER-UX.md`, 1.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SkipAction {
    /// Прыжок в конец размеченного участка: значок Fill.
    SegmentEnd { segment: Segment, end: f64 },
    /// Эндинг до конца серии, а следующая в этой озвучке есть — к ней.
    Next,
    /// Вперёд на шаг из настроек, не дальше конца: значок Light.
    Forward { step: f64, target: f64 },
}

impl SkipAction {
    /// Внутри размеченного участка — значок Fill.
    pub fn marked(self) -> bool {
        !matches!(self, Self::Forward { .. })
    }

    /// Доступное имя и подсказка: называет действие, а не значок.
    pub fn label(self, next: Option<i32>) -> String {
        match self {
            Self::SegmentEnd {
                segment: Segment::Opening,
                ..
            } => "Пропустить опенинг".into(),
            Self::SegmentEnd {
                segment: Segment::Ending,
                ..
            } => "Пропустить эндинг".into(),
            Self::Next => match next {
                Some(position) => format!("Следующая серия {position}"),
                None => "Следующая серия".into(),
            },
            Self::Forward { step, .. } => {
                let seconds = step.round() as i64;
                format!(
                    "Вперёд на {seconds} {}",
                    plural(seconds, "секунду", "секунды", "секунд")
                )
            }
        }
    }

    /// Что сказать OSD после нажатия. У перехода к следующей серии — ничего:
    /// там экран загрузки.
    pub fn osd(self) -> Option<String> {
        match self {
            Self::SegmentEnd {
                segment: Segment::Opening,
                ..
            } => Some("Опенинг пропущен".into()),
            Self::SegmentEnd {
                segment: Segment::Ending,
                ..
            } => Some("Эндинг пропущен".into()),
            Self::Next => None,
            Self::Forward { step, .. } => Some(shift_label(step)),
        }
    }
}

/// Одно правило перемотки на обеих раскладках: внутри размеченного
/// опенинга — в его конец; внутри эндинга — к следующей серии, если эндинг
/// до конца серии и она есть в этой озвучке, иначе в его конец; в любом
/// другом месте — вперёд на `step`, не дальше конца. «Внутри» —
/// `start ≤ time < end`. Без длительности кнопки нет — `None`.
pub fn skip_action(
    time: f64,
    opening: Option<(f64, f64)>,
    ending: Option<(f64, f64)>,
    ending_at_end: bool,
    has_next: bool,
    step: f64,
    duration: f64,
) -> Option<SkipAction> {
    if !duration.is_finite() || duration <= 0.0 {
        return None;
    }
    let inside =
        |span: Option<(f64, f64)>| span.filter(|(start, end)| time >= *start && time < *end);
    if let Some((_, end)) = inside(opening) {
        return Some(SkipAction::SegmentEnd {
            segment: Segment::Opening,
            end,
        });
    }
    if let Some((_, end)) = inside(ending) {
        return Some(if ending_at_end && has_next {
            SkipAction::Next
        } else {
            SkipAction::SegmentEnd {
                segment: Segment::Ending,
                end,
            }
        });
    }
    Some(SkipAction::Forward {
        step,
        target: (time + step).min(duration),
    })
}

/// Окно двойного щелчка: второй щелчок раньше этого отменяет паузу первого
/// и переключает полный экран (№1).
pub const DOUBLE_CLICK_MS: f64 = 300.0;

/// Отсчёт карточки следующей серии (№17).
pub const NEXT_COUNTDOWN: u32 = 10;

/// Сколько показывается подсказка «С 12:34 · С начала» (№20).
pub const RESUME_HINT_MS: u32 = 5_000;

/// Через сколько ожидания показать «Медленная загрузка» (№23).
pub const SLOW_AFTER_MS: u32 = 10_000;

/// Зона двойного касания: левые 35 % — назад, правые 35 % — вперёд,
/// середина — пуск и пауза (№28, `PlayerGestureController:222-303`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapZone {
    Back,
    Centre,
    Forward,
}

pub fn tap_zone(share: f64) -> TapZone {
    if share < 0.35 {
        TapZone::Back
    } else if share > 0.65 {
        TapZone::Forward
    } else {
        TapZone::Centre
    }
}

/// Прямоугольник в координатах окна: левый, верхний, правый, нижний край.
pub type Strip = (f64, f64, f64, f64);

/// Попало ли касание в полосу управления (`docs/archive/PLAYER-UX.md`, 4.1): в
/// один из прямоугольников — верхнюю полосу, шкалу с рядом под ней,
/// центральную группу, — расширенный на `margin` со всех сторон. Такое
/// касание мимо кнопки панель не прячет, а продлевает: недолёт до кнопки
/// не убирает панель из-под пальца.
pub fn in_strip(x: f64, y: f64, strips: &[Strip], margin: f64) -> bool {
    strips.iter().any(|(left, top, right, bottom)| {
        x >= left - margin && x <= right + margin && y >= top - margin && y <= bottom + margin
    })
}

/// Шаг двойного касания и окно, в котором касания копятся: «+10», «+20»…
pub const DOUBLE_TAP_STEP: f64 = 10.0;
pub const DOUBLE_TAP_STREAK_MS: f64 = 800.0;

/// Свайп по горизонтали: `pct² / 25` секунд, знак — по направлению
/// (`PlayerGestureController:415-573`). Через всю ширину — 400 с.
pub fn swipe_seconds(share: f64) -> f64 {
    let percent = (share * 100.0).clamp(-100.0, 100.0);
    percent.signum() * percent * percent / 25.0
}

/// Мёртвая зона у краёв экрана, css px: оттуда начинается системная
/// «назад» жестом, и свайп плеера её не должен перехватывать.
pub const EDGE_DEAD_ZONE: f64 = 28.0;

/// Сколько пикселей сдвига отличают свайп от касания.
pub const SWIPE_SLOP: f64 = 12.0;

/// Сдвиг подписью: «+10 с», «−1:25».
pub fn shift_label(seconds: f64) -> String {
    let sign = if seconds < 0.0 { "−" } else { "+" };
    let size = seconds.abs();
    if size < 60.0 {
        format!("{sign}{} с", size.round())
    } else {
        format!("{sign}{}", clock(size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_zones_are_35_30_35() {
        assert_eq!(tap_zone(0.1), TapZone::Back);
        assert_eq!(tap_zone(0.34), TapZone::Back);
        assert_eq!(tap_zone(0.5), TapZone::Centre);
        assert_eq!(tap_zone(0.66), TapZone::Forward);
    }

    #[test]
    fn strips_take_a_margin_around_controls() {
        let bottom: Strip = (0.0, 300.0, 800.0, 380.0);
        let centre: Strip = (330.0, 160.0, 470.0, 230.0);
        let strips = [bottom, centre];
        assert!(in_strip(400.0, 350.0, &strips, 16.0), "в нижней полосе");
        assert!(in_strip(400.0, 290.0, &strips, 16.0), "над шкалой, в поле");
        assert!(
            !in_strip(400.0, 280.0, &strips, 16.0),
            "выше поля — свободное место"
        );
        assert!(
            in_strip(320.0, 200.0, &strips, 16.0),
            "у центральной группы"
        );
        assert!(
            !in_strip(200.0, 60.0, &strips, 16.0),
            "верх без верхней полосы"
        );
        assert!(
            !in_strip(200.0, 60.0, &[], 16.0),
            "полос нет — свободно всё"
        );
        assert!(
            in_strip(800.0 + 16.0, 380.0 + 16.0, &strips, 16.0),
            "угол поля включён"
        );
    }

    #[test]
    fn swipe_is_quadratic() {
        assert_eq!(swipe_seconds(0.5), 100.0);
        assert_eq!(swipe_seconds(-0.1), -4.0);
        assert_eq!(swipe_seconds(1.5), 400.0, "дальше ширины — как вся ширина");
        assert_eq!(shift_label(10.0), "+10 с");
        assert_eq!(shift_label(-85.0), "−1:25");
    }

    #[test]
    fn keys_go_by_physical_code() {
        assert_eq!(key_action("KeyF", false), Some(KeyAction::Fullscreen));
        assert_eq!(key_action("Space", false), Some(KeyAction::TogglePlay));
        assert_eq!(key_action("KeyK", false), Some(KeyAction::TogglePlay));
        assert_eq!(key_action("ArrowRight", false), Some(KeyAction::Seek(5.0)));
        assert_eq!(key_action("ArrowRight", true), Some(KeyAction::Seek(10.0)));
        assert_eq!(key_action("KeyJ", false), Some(KeyAction::Seek(-10.0)));
        assert_eq!(key_action("Digit5", false), Some(KeyAction::Fraction(0.5)));
        assert_eq!(key_action("KeyN", false), None, "N без Shift — ничего");
        assert_eq!(key_action("KeyN", true), Some(KeyAction::NextEpisode));
        assert_eq!(key_action("Period", true), Some(KeyAction::Rate(1)));
        assert_eq!(key_action("KeyQ", false), None);
    }

    #[test]
    fn rates_step_within_menu() {
        assert_eq!(step_rate(1.0, 1), 1.25);
        assert_eq!(step_rate(3.0, 1), 3.0);
        assert_eq!(step_rate(0.25, -1), 0.25);
        assert_eq!(step_rate(1.1, 1), 1.25, "неизвестная — от единицы");
        assert_eq!(rate_label(1.5), "1,5×");
        assert_eq!(rate_label(1.0), "1×");
    }

    #[test]
    fn clock_formats() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(245.7), "4:05");
        assert_eq!(clock(1420.0), "23:40");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(f64::NAN), "0:00");
        assert_eq!(clock(-5.0), "0:00");
    }

    #[test]
    fn timeline_is_spoken_with_cases() {
        assert_eq!(
            timeline_text(754.0, 1420.0),
            "12 минут 34 секунды из 23 минут 40 секунд"
        );
        assert_eq!(
            timeline_text(61.0, 61.0),
            "1 минута 1 секунда из 1 минуты 1 секунды"
        );
        assert_eq!(timeline_text(0.0, 3600.0), "0 секунд из 1 часа");
        assert_eq!(timeline_text(5.0, f64::NAN), "5 секунд");
    }

    #[test]
    fn skip_button_window() {
        assert!(!skip_visible(4.5, 5.0, 20.0));
        assert!(skip_visible(4.7, 5.0, 20.0));
        assert!(skip_visible(16.9, 5.0, 20.0));
        assert!(!skip_visible(17.0, 5.0, 20.0));
    }

    const OPENING: Option<(f64, f64)> = Some((5.0, 20.0));
    const ENDING: Option<(f64, f64)> = Some((45.0, 58.0));

    fn act(time: f64, ending_at_end: bool, has_next: bool) -> Option<SkipAction> {
        skip_action(time, OPENING, ENDING, ending_at_end, has_next, 85.0, 60.0)
    }

    #[test]
    fn skip_inside_opening_jumps_to_its_end() {
        let opening = SkipAction::SegmentEnd {
            segment: Segment::Opening,
            end: 20.0,
        };
        assert_eq!(act(5.0, true, true), Some(opening), "начало — уже внутри");
        assert_eq!(act(19.9, true, true), Some(opening));
        assert!(opening.marked());
        assert_eq!(opening.label(None), "Пропустить опенинг");
        assert_eq!(opening.osd().as_deref(), Some("Опенинг пропущен"));
    }

    #[test]
    fn skip_inside_ending_at_end_goes_next() {
        assert_eq!(act(45.0, true, true), Some(SkipAction::Next));
        assert_eq!(SkipAction::Next.label(Some(8)), "Следующая серия 8");
        assert_eq!(SkipAction::Next.osd(), None, "дальше — экран загрузки");
        assert!(SkipAction::Next.marked());
    }

    #[test]
    fn skip_inside_ending_otherwise_jumps_to_its_end() {
        let ending = SkipAction::SegmentEnd {
            segment: Segment::Ending,
            end: 58.0,
        };
        assert_eq!(act(50.0, false, true), Some(ending), "эндинг не в конце");
        assert_eq!(act(50.0, true, false), Some(ending), "следующей нет");
        assert_eq!(ending.label(None), "Пропустить эндинг");
        assert_eq!(ending.osd().as_deref(), Some("Эндинг пропущен"));
    }

    #[test]
    fn skip_elsewhere_moves_forward_by_step() {
        let forward = |time: f64, target: f64| {
            Some(SkipAction::Forward { step: 85.0, target }).filter(|_| time >= 0.0)
        };
        assert_eq!(
            act(4.9, true, true),
            forward(4.9, 60.0),
            "до опенинга, у конца — не дальше конца"
        );
        assert_eq!(
            act(20.0, true, true),
            forward(20.0, 60.0),
            "конец опенинга — уже снаружи"
        );
        assert_eq!(
            act(58.0, true, true),
            forward(58.0, 60.0),
            "конец эндинга — снаружи"
        );
        let long = skip_action(30.0, OPENING, ENDING, true, true, 85.0, 1440.0);
        assert_eq!(
            long,
            Some(SkipAction::Forward {
                step: 85.0,
                target: 115.0
            })
        );
        let bare = skip_action(600.0, None, None, false, false, 85.0, 1440.0).unwrap();
        assert!(!bare.marked(), "без меток — значок Light");
        assert_eq!(bare.label(None), "Вперёд на 85 секунд");
        assert_eq!(
            bare.osd().as_deref(),
            Some("+1:25"),
            "решение владельца: «+1:25»"
        );
        assert_eq!(
            skip_action(1.0, None, None, false, false, 1.0, 60.0)
                .unwrap()
                .label(None),
            "Вперёд на 1 секунду"
        );
        assert_eq!(
            skip_action(1.0, None, None, false, false, 85.0, 0.0),
            None,
            "без длительности кнопки нет"
        );
        assert_eq!(
            skip_action(1.0, None, None, false, false, 85.0, f64::NAN),
            None
        );
    }

    #[test]
    fn help_names_both_skip_actions_with_the_step() {
        let help = key_help(85.0);
        let s = help.iter().find(|(keys, _)| *keys == "S").unwrap();
        assert_eq!(s.1, "Пропустить опенинг или вперёд на 85 с");
        assert_eq!(help.len(), KEY_HELP.len());
    }

    #[test]
    fn frame_step_and_help_keys() {
        assert_eq!(key_action("Period", false), Some(KeyAction::Frame(1)));
        assert_eq!(key_action("Comma", false), Some(KeyAction::Frame(-1)));
        assert_eq!(
            key_action("Comma", true),
            Some(KeyAction::Rate(-1)),
            "с Shift — скорость"
        );
        assert_eq!(key_action("Slash", true), Some(KeyAction::Help));
        assert_eq!(key_action("Slash", false), None);
    }

    #[test]
    fn autoskip_picks_the_current_segment_unless_banned() {
        let opening = Some((5.0, 20.0));
        let ending = Some((45.0, 58.0));
        assert_eq!(
            autoskip_segment(4.0, opening, ending, [false; 2]),
            None,
            "до начала"
        );
        assert_eq!(
            autoskip_segment(5.5, opening, ending, [false; 2]),
            Some(Segment::Opening)
        );
        assert_eq!(
            autoskip_segment(5.5, opening, ending, [true, false]),
            None,
            "отменён"
        );
        assert_eq!(
            autoskip_segment(17.5, opening, ending, [false; 2]),
            None,
            "последние 3 с"
        );
        assert_eq!(
            autoskip_segment(46.0, opening, ending, [true, false]),
            Some(Segment::Ending)
        );
        assert_eq!(
            autoskip_segment(46.0, None, None, [false; 2]),
            None,
            "меток нет"
        );
    }

    #[test]
    fn manual_seek_lands_in_a_segment() {
        let opening = Some((5.0, 20.0));
        assert_eq!(segment_at(10.0, opening, None), Some(Segment::Opening));
        assert_eq!(
            segment_at(20.0, opening, None),
            None,
            "конец сегмента — уже после"
        );
        assert_eq!(segment_at(20.1, opening, None), None);
    }

    #[test]
    fn boost_doubles_up_to_three() {
        assert_eq!(boost_rate(1.0), Some(2.0));
        assert_eq!(boost_rate(1.25), Some(2.5));
        assert_eq!(boost_rate(2.0), Some(3.0), "не выше 3×");
        assert_eq!(boost_rate(3.0), None, "быстрее некуда");
    }

    #[test]
    fn fraction_is_clamped() {
        assert_eq!(fraction(30.0, 60.0), 0.5);
        assert_eq!(fraction(90.0, 60.0), 1.0);
        assert_eq!(fraction(5.0, 0.0), 0.0);
    }
}
