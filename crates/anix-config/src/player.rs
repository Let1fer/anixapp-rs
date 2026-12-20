//! Правила плеера, которые решает ядро (ADR-017, `docs/PLAYER.md` §4.1).
//!
//! Фронт выполняет механику — таймеры, счётчики попыток, сравнение текущей
//! секунды с порогом, — а сами пороги и пределы приходят отсюда готовыми
//! данными. Иначе правило «досмотрено ли» жило бы в двух местах и
//! разъехалось бы: «Продолжить» на главной считало бы одно, плеер — другое.
//!
//! Крейт не знает про резолверы, поэтому метки приходят сюда простыми
//! интервалами [`Span`], а не типом из `anix-resolve`.

use serde::{Deserialize, Serialize};

/// Первые полминуты не запоминаем: возвращать зрителя на 12-ю секунду
/// бессмысленно.
pub const RESUME_FROM: f64 = 30.0;

/// Без размеченного эндинга серия считается досмотренной за столько секунд
/// до конца — запас на титры.
pub const FINISHED_BEFORE_END: f64 = 90.0;

/// Без эндинга карточка следующей серии появляется за столько секунд до конца.
pub const NEXT_CARD_BEFORE_END: f64 = 20.0;

/// Автопереход срабатывает не раньше, чем за столько секунд до конца.
pub const AUTONEXT_BEFORE_END: f64 = 1.25;

/// Автопереход не трогает совсем короткие ролики: это заглушка или трейлер.
pub const AUTONEXT_MIN_DURATION: f64 = 30.0;

/// Флаг «автопереход уже сработал» сбрасывается, когда до конца снова
/// больше стольких секунд, — зритель перемотал назад.
pub const AUTONEXT_RESET_BEFORE_END: f64 = 8.0;

/// Эндинг стоит «в конце серии», если от его конца до конца серии не больше
/// стольких секунд…
const ENDING_TAIL_SECONDS: f64 = 12.0;
/// …или если он кончается позже этой доли длительности.
const ENDING_TAIL_SHARE: f64 = 0.97;

/// Настройки плеера, общие на всё приложение.
///
/// Скорость и автопропуск одни на всё, а не на релиз: так решил пользователь
/// (`docs/PLAYER.md`, вопросы 4 и 7). На всех полях `serde(default)` —
/// файл старой версии обязан читаться.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerSettings {
    /// Скорость воспроизведения.
    pub rate: f64,
    /// Переходить к следующей серии по окончании. Включено по умолчанию —
    /// поэтому «Вы ещё смотрите?» обязателен (вопрос 2).
    pub autoplay_next: bool,
    /// Пропускать опенинг и эндинг без нажатия.
    pub auto_skip: bool,
    /// Движок: `auto` — выбирает ядро по платформе, `hls` — hls.js, `native` —
    /// родной HLS вебвью. Ручной выбор нужен на случай, если hls.js на
    /// macOS окажется дорог по энергии (замер M6), и самопроверке, чтобы
    /// пройти оба пути.
    pub engine: String,
    /// Качество «Авто»: hls.js сам выбирает уровень по каналу (этап 4c).
    /// Выключено по умолчанию — играет выбранное качество
    /// (`preferred_quality`), как до появления «Авто».
    pub auto_quality: bool,
    /// Шаг кнопки «+N с» у серий без меток пропуска (№14, фаза G). 85 —
    /// как в оригинале; допустимо 5–239.
    pub skip_forward_seconds: u32,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            rate: 1.0,
            autoplay_next: true,
            auto_skip: false,
            engine: "auto".into(),
            auto_quality: false,
            skip_forward_seconds: 85,
        }
    }
}

impl PlayerSettings {
    /// Шаг «+N с», пригодный к показу: вне 5–239 — 85, как в оригинале.
    pub fn sanitized_skip(seconds: u32) -> u32 {
        if (5..=239).contains(&seconds) {
            seconds
        } else {
            85
        }
    }

    /// Скорость, пригодная для `<video>`: вне 0.25–4 вебвью бросает исключение.
    pub fn sanitized_rate(rate: f64) -> f64 {
        if rate.is_finite() {
            rate.clamp(0.25, 4.0)
        } else {
            1.0
        }
    }
}

/// Интервал в секундах от начала серии.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: f64,
    pub end: f64,
}

impl Span {
    /// Обрезает интервал по длительности. Интервал, начавшийся после конца
    /// серии или ставший короче двух секунд, исчезает: кнопку негде показать.
    fn clipped(self, duration: f64) -> Option<Self> {
        if !self.start.is_finite() || !self.end.is_finite() || self.start >= duration {
            return None;
        }
        let span = Self {
            start: self.start.max(0.0),
            end: self.end.min(duration),
        };
        (span.end - span.start >= 2.0).then_some(span)
    }
}

/// Метки пропуска, разложенные по длительности серии.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkipLayout {
    pub opening: Option<Span>,
    pub ending: Option<Span>,
    /// Эндинг стоит в конце серии, а не перед сценой после титров.
    /// Только тогда он означает «серия кончилась».
    pub ending_at_end: bool,
}

/// Пороги конца серии — один источник истины для плеера, «Продолжить» и
/// отметок в списке серий.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EndPolicy {
    /// Начало эндинга, если он стоит в конце серии.
    pub ending_start: Option<f64>,
    /// С этой секунды серия досмотрена.
    pub finished_at: f64,
    /// С этой секунды стоит предлагать продолжить (и до `finished_at`).
    pub resumable_from: f64,
    /// С этой секунды показывается карточка следующей серии.
    pub next_card_at: f64,
    /// С этой секунды срабатывает автопереход; `None` — ролик слишком короткий.
    pub autonext_at: Option<f64>,
    /// Флаг автоперехода сбрасывается, когда до конца больше стольких секунд.
    pub autonext_reset_before_end: f64,
}

impl EndPolicy {
    /// Пороги для серии без меток.
    pub fn plain(duration: f64) -> Self {
        Self::with_ending(duration, None)
    }

    fn with_ending(duration: f64, ending_start: Option<f64>) -> Self {
        let duration = if duration.is_finite() {
            duration.max(0.0)
        } else {
            0.0
        };
        let finished_at = ending_start.unwrap_or((duration - FINISHED_BEFORE_END).max(0.0));
        Self {
            ending_start,
            finished_at,
            resumable_from: RESUME_FROM,
            next_card_at: ending_start.unwrap_or((duration - NEXT_CARD_BEFORE_END).max(0.0)),
            autonext_at: (duration > AUTONEXT_MIN_DURATION)
                .then_some(duration - AUTONEXT_BEFORE_END),
            autonext_reset_before_end: AUTONEXT_RESET_BEFORE_END,
        }
    }

    /// Досмотрено ли к секунде `seconds`.
    pub fn is_finished(&self, seconds: f64) -> bool {
        // Нулевой порог — длительность неизвестна; досмотренным такое не считаем.
        self.finished_at > 0.0 && seconds >= self.finished_at
    }

    /// Стоит ли продолжать с секунды `seconds`.
    pub fn is_resumable(&self, seconds: f64) -> bool {
        seconds >= self.resumable_from && !self.is_finished(seconds)
    }
}

/// Раскладывает метки по длительности и считает пороги конца серии.
pub fn layout(
    opening: Option<Span>,
    ending: Option<Span>,
    duration: f64,
) -> (SkipLayout, EndPolicy) {
    if !duration.is_finite() || duration <= 0.0 {
        return (
            SkipLayout {
                opening: None,
                ending: None,
                ending_at_end: false,
            },
            EndPolicy::plain(0.0),
        );
    }
    let opening = opening.and_then(|span| span.clipped(duration));
    let ending = ending.and_then(|span| span.clipped(duration));
    let ending_at_end = ending.is_some_and(|span| {
        duration - span.end <= ENDING_TAIL_SECONDS || span.end / duration >= ENDING_TAIL_SHARE
    });
    let policy = EndPolicy::with_ending(
        duration,
        ending.filter(|_| ending_at_end).map(|span| span.start),
    );
    (
        SkipLayout {
            opening,
            ending,
            ending_at_end,
        },
        policy,
    )
}

/// Пределы восстановления и задержки интерфейса (`docs/PLAYER.md` §4.4).
///
/// Механику — счётчики и таймеры — ведёт фронт, а числа берёт отсюда.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerPolicy {
    /// `recoverMediaError` не чаще раза в столько миллисекунд…
    pub media_recover_interval_ms: u32,
    /// …и не больше стольких раз подряд.
    pub media_recover_max: u32,
    /// Сколько раз понижать качество, прежде чем сдаться.
    pub quality_steps_max: u32,
    /// Сколько раз разматывать ссылку заново при сетевой ошибке.
    pub fresh_reload_max: u32,
    /// Сторож старта: столько миллисекунд без движения после `play`.
    pub start_watchdog_ms: u32,
    /// Сторож застревания: проверка раз в столько миллисекунд.
    pub stall_check_ms: u32,
    /// Через сколько миллисекунд без движения прятать панель после мыши и
    /// клавиш (вопрос 5).
    pub autohide_ms: u32,
    /// То же после касания: пальцу нужно больше времени дотянуться до
    /// кнопки (правка 2026-11-12, ADR-019).
    pub autohide_touch_ms: u32,
    /// Через сколько миллисекунд ожидания показывать крутилку.
    pub buffering_delay_ms: u32,
    /// Как часто писать прогресс во время воспроизведения, в секундах.
    pub progress_every_s: f64,
}

impl Default for PlayerPolicy {
    fn default() -> Self {
        Self {
            media_recover_interval_ms: 5_000,
            media_recover_max: 3,
            quality_steps_max: 3,
            fresh_reload_max: 2,
            start_watchdog_ms: 5_000,
            stall_check_ms: 5_000,
            autohide_ms: 3_000,
            autohide_touch_ms: 5_000,
            buffering_delay_ms: 500,
            progress_every_s: 5.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: f64, end: f64) -> Option<Span> {
        Some(Span { start, end })
    }

    #[test]
    fn plain_episode_finishes_ninety_seconds_before_end() {
        let policy = EndPolicy::plain(1440.0);
        assert_eq!(policy.finished_at, 1350.0);
        assert!(!policy.is_finished(1349.0));
        assert!(policy.is_finished(1350.0));
        assert_eq!(policy.next_card_at, 1420.0);
        assert_eq!(policy.autonext_at, Some(1438.75));
    }

    #[test]
    fn ending_at_the_end_moves_finished_to_its_start() {
        let (skip, policy) = layout(span(90.0, 180.0), span(1330.0, 1420.0), 1440.0);
        assert!(skip.ending_at_end);
        assert_eq!(policy.ending_start, Some(1330.0));
        assert_eq!(policy.finished_at, 1330.0);
        assert_eq!(policy.next_card_at, 1330.0);
    }

    #[test]
    fn ending_before_after_credits_scene_does_not_finish_episode() {
        // Эндинг кончается за 60 с до конца: дальше идёт сцена после титров.
        let (skip, policy) = layout(None, span(1290.0, 1380.0), 1440.0);
        assert!(!skip.ending_at_end);
        assert_eq!(policy.ending_start, None);
        assert_eq!(policy.finished_at, 1350.0);
    }

    #[test]
    fn ending_close_by_share_counts_as_at_end() {
        // До конца 30 с, но это 97,9 % длительности длинного фильма.
        let (skip, _) = layout(None, span(5600.0, 5770.0), 5800.0);
        assert!(skip.ending_at_end);
    }

    #[test]
    fn marks_are_clipped_by_duration() {
        let (skip, _) = layout(span(-3.0, 20.0), span(50.0, 70.0), 60.0);
        assert_eq!(skip.opening, span(0.0, 20.0));
        assert_eq!(skip.ending, span(50.0, 60.0));
        let (skip, _) = layout(span(61.0, 80.0), span(59.0, 70.0), 60.0);
        assert_eq!(skip.opening, None, "начался после конца серии");
        assert_eq!(skip.ending, None, "после обрезки короче двух секунд");
    }

    #[test]
    fn unknown_duration_gives_no_marks_and_never_finishes() {
        for duration in [0.0, f64::NAN, f64::INFINITY, -5.0] {
            let (skip, policy) = layout(span(5.0, 20.0), None, duration);
            assert_eq!(skip.opening, None);
            assert!(!policy.is_finished(10_000.0));
            assert_eq!(policy.autonext_at, None);
        }
    }

    #[test]
    fn short_clip_has_no_autonext() {
        assert_eq!(EndPolicy::plain(25.0).autonext_at, None);
        assert_eq!(EndPolicy::plain(31.0).autonext_at, Some(29.75));
    }

    #[test]
    fn resumable_window() {
        let policy = EndPolicy::plain(1440.0);
        assert!(!policy.is_resumable(29.0));
        assert!(policy.is_resumable(30.0));
        assert!(policy.is_resumable(1349.0));
        assert!(!policy.is_resumable(1350.0));
    }

    #[test]
    fn rate_is_kept_within_what_video_accepts() {
        assert_eq!(PlayerSettings::sanitized_rate(1.5), 1.5);
        assert_eq!(PlayerSettings::sanitized_rate(10.0), 4.0);
        assert_eq!(PlayerSettings::sanitized_rate(0.0), 0.25);
        assert_eq!(PlayerSettings::sanitized_rate(f64::NAN), 1.0);
    }

    #[test]
    fn old_settings_file_reads_with_defaults() {
        let settings: PlayerSettings = serde_json::from_str(r#"{"rate":1.25}"#).unwrap();
        assert_eq!(settings.rate, 1.25);
        assert!(settings.autoplay_next);
        assert_eq!(settings.engine, "auto");
    }
}
