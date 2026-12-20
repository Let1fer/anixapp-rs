//! Машина восстановления плеера (`docs/PLAYER.md` §4.4).
//!
//! Чистая логика без DOM и таймеров: на вход — сбой и текущее время, на
//! выход — следующий шаг. Пределы приходят из ядра (`PlayerPolicy`),
//! механику — вызов движка, повторную размотку — выполняет плеер.
//! Каждая клетка «состояние × сбой» покрыта тестом.

/// Что сломалось.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Фатальная ошибка декодера или буфера (`MEDIA_ERROR`).
    Media,
    /// Фатальная сетевая ошибка: обрыв, таймаут, 403/404/410 на манифесте
    /// или сегменте. Протухшая ссылка выглядит именно так.
    Network,
    /// Прочее фатальное: формат не поддержан, движок не поднялся.
    Other,
    /// Сторож старта: после `play` позиция не сдвинулась.
    StartTimeout,
    /// Сторож застревания: играем, но позиция стоит, а буфера нет.
    Stall,
}

/// Следующий шаг.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// `hls.recoverMediaError()` — пересобрать буфер, ссылку не трогать.
    RecoverMedia,
    /// `hls.startLoad(currentTime)` — дозапросить с текущей секунды.
    Nudge,
    /// Размотать заново с качеством ниже текущего; ступень выбирает ядро.
    LowerQuality,
    /// Размотать заново в обход кэша и продолжить с той же секунды.
    Reload,
    /// Перейти на следующий движок из списка ядра (`engines`).
    NextEngine,
    /// Сдаться: экран ошибки.
    GiveUp,
}

/// Пределы — копия нужных полей `PlayerPolicy` из ядра.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub media_recover_interval_ms: f64,
    pub media_recover_max: u32,
    pub quality_steps_max: u32,
    pub fresh_reload_max: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            media_recover_interval_ms: 5_000.0,
            media_recover_max: 3,
            quality_steps_max: 3,
            fresh_reload_max: 2,
        }
    }
}

/// Сколько застреваний подряд лечим подталкиванием, прежде чем считать
/// это сетью.
const STALL_NUDGES: u32 = 2;

/// Сколько секунд нормального воспроизведения прощают прошлые сбои.
pub const HEALTHY_AFTER_SECONDS: f64 = 10.0;

/// Счётчики попыток одной серии.
#[derive(Debug, Clone, PartialEq)]
pub struct Recovery {
    limits: Limits,
    media_attempts: u32,
    last_media_at: Option<f64>,
    quality_steps: u32,
    reloads: u32,
    stalls: u32,
    /// Номер текущего движка в списке ядра и сколько их всего.
    engine: usize,
    engines: usize,
    /// Можно ли ещё понижать качество: есть ли вариант ниже текущего.
    lower_available: bool,
}

impl Recovery {
    pub fn new(limits: Limits, engines: usize) -> Self {
        Self {
            limits,
            media_attempts: 0,
            last_media_at: None,
            quality_steps: 0,
            reloads: 0,
            stalls: 0,
            engine: 0,
            engines: engines.max(1),
            lower_available: true,
        }
    }

    /// Номер текущего движка.
    pub fn engine(&self) -> usize {
        self.engine
    }

    /// Плеер сообщает, есть ли куда понижать качество.
    pub fn set_lower_available(&mut self, available: bool) {
        self.lower_available = available;
    }

    /// Воспроизведение шло нормально `HEALTHY_AFTER_SECONDS`: прошлые сбои
    /// прощаются. Иначе длинная серия с редкими обрывами исчерпала бы
    /// попытки к середине. Движок и качество не возвращаются — то, что
    /// заработало, не трогаем.
    pub fn healthy(&mut self) {
        self.media_attempts = 0;
        self.last_media_at = None;
        self.reloads = 0;
        self.stalls = 0;
    }

    /// Решает, что делать со сбоем, случившимся в момент `now_ms`.
    pub fn on_fault(&mut self, fault: Fault, now_ms: f64) -> Step {
        match fault {
            Fault::Media => self.media(now_ms),
            Fault::Stall if self.stalls < STALL_NUDGES => {
                self.stalls += 1;
                Step::Nudge
            }
            Fault::Network | Fault::StartTimeout | Fault::Stall => self.network(),
            Fault::Other => self.next_engine(),
        }
    }

    fn media(&mut self, now_ms: f64) -> Step {
        // Повтор `recoverMediaError` чаще раза в интервал бесполезен: буфер
        // ломается тем же кадром снова. Тогда сразу на качество ниже.
        let too_soon = self
            .last_media_at
            .is_some_and(|at| now_ms - at < self.limits.media_recover_interval_ms);
        if !too_soon && self.media_attempts < self.limits.media_recover_max {
            self.media_attempts += 1;
            self.last_media_at = Some(now_ms);
            return Step::RecoverMedia;
        }
        if self.lower_available && self.quality_steps < self.limits.quality_steps_max {
            self.quality_steps += 1;
            return Step::LowerQuality;
        }
        self.next_engine()
    }

    fn network(&mut self) -> Step {
        if self.reloads < self.limits.fresh_reload_max {
            self.reloads += 1;
            return Step::Reload;
        }
        self.next_engine()
    }

    fn next_engine(&mut self) -> Step {
        if self.engine + 1 < self.engines {
            self.engine += 1;
            // Новый движок начинает с чистого листа.
            self.healthy();
            self.quality_steps = 0;
            return Step::NextEngine;
        }
        Step::GiveUp
    }
}

/// Нужна ли повторная размотка перед пуском: ссылка устарела
/// (`stale_after` от ядра, мс эпохи).
pub fn stale(now_ms: f64, stale_after_ms: f64) -> bool {
    stale_after_ms > 0.0 && now_ms >= stale_after_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(engines: usize) -> Recovery {
        Recovery::new(Limits::default(), engines)
    }

    #[test]
    fn media_error_recovers_media_first() {
        let mut r = machine(2);
        assert_eq!(r.on_fault(Fault::Media, 0.0), Step::RecoverMedia);
    }

    #[test]
    fn media_error_too_soon_goes_to_lower_quality() {
        let mut r = machine(2);
        r.on_fault(Fault::Media, 0.0);
        assert_eq!(r.on_fault(Fault::Media, 4_999.0), Step::LowerQuality);
    }

    #[test]
    fn media_recovery_is_limited() {
        let mut r = machine(2);
        for at in [0.0, 6_000.0, 12_000.0] {
            assert_eq!(r.on_fault(Fault::Media, at), Step::RecoverMedia);
        }
        assert_eq!(r.on_fault(Fault::Media, 18_000.0), Step::LowerQuality);
    }

    #[test]
    fn quality_steps_are_limited_then_engine_changes() {
        let mut r = machine(2);
        r.on_fault(Fault::Media, 0.0);
        for _ in 0..3 {
            assert_eq!(r.on_fault(Fault::Media, 1.0), Step::LowerQuality);
        }
        assert_eq!(r.on_fault(Fault::Media, 2.0), Step::NextEngine);
        assert_eq!(r.engine(), 1);
    }

    #[test]
    fn no_lower_quality_skips_to_engine() {
        let mut r = machine(2);
        r.set_lower_available(false);
        r.on_fault(Fault::Media, 0.0);
        assert_eq!(r.on_fault(Fault::Media, 1.0), Step::NextEngine);
    }

    #[test]
    fn network_error_reloads_fresh_twice() {
        let mut r = machine(2);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::Reload);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::Reload);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::NextEngine);
    }

    #[test]
    fn single_engine_gives_up() {
        let mut r = machine(1);
        r.on_fault(Fault::Network, 0.0);
        r.on_fault(Fault::Network, 0.0);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::GiveUp);
        assert_eq!(r.on_fault(Fault::Other, 0.0), Step::GiveUp);
    }

    #[test]
    fn last_engine_gives_up_after_its_own_attempts() {
        let mut r = machine(2);
        r.on_fault(Fault::Other, 0.0);
        assert_eq!(r.engine(), 1);
        assert_eq!(
            r.on_fault(Fault::Network, 0.0),
            Step::Reload,
            "новый движок — новые попытки"
        );
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::Reload);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::GiveUp);
    }

    #[test]
    fn start_timeout_counts_as_network() {
        let mut r = machine(1);
        assert_eq!(r.on_fault(Fault::StartTimeout, 0.0), Step::Reload);
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::Reload);
        assert_eq!(r.on_fault(Fault::StartTimeout, 0.0), Step::GiveUp);
    }

    #[test]
    fn stall_is_nudged_then_reloaded() {
        let mut r = machine(1);
        assert_eq!(r.on_fault(Fault::Stall, 0.0), Step::Nudge);
        assert_eq!(r.on_fault(Fault::Stall, 0.0), Step::Nudge);
        assert_eq!(r.on_fault(Fault::Stall, 0.0), Step::Reload);
    }

    #[test]
    fn other_error_switches_engine_immediately() {
        let mut r = machine(2);
        assert_eq!(r.on_fault(Fault::Other, 0.0), Step::NextEngine);
    }

    #[test]
    fn healthy_playback_forgives_past_failures() {
        let mut r = machine(1);
        r.on_fault(Fault::Network, 0.0);
        r.on_fault(Fault::Network, 0.0);
        r.healthy();
        assert_eq!(r.on_fault(Fault::Network, 0.0), Step::Reload);
        r.on_fault(Fault::Stall, 0.0);
        r.on_fault(Fault::Stall, 0.0);
        r.healthy();
        assert_eq!(r.on_fault(Fault::Stall, 0.0), Step::Nudge);
    }

    #[test]
    fn healthy_keeps_quality_steps() {
        let mut r = machine(2);
        r.on_fault(Fault::Media, 0.0);
        for _ in 0..3 {
            r.on_fault(Fault::Media, 1.0);
        }
        r.healthy();
        r.on_fault(Fault::Media, 100_000.0);
        assert_eq!(
            r.on_fault(Fault::Media, 100_001.0),
            Step::NextEngine,
            "понижения качества не возвращаются"
        );
    }

    #[test]
    fn stale_link_check() {
        assert!(!stale(1_000.0, 2_000.0));
        assert!(stale(2_000.0, 2_000.0));
        assert!(!stale(5_000.0, 0.0), "срок неизвестен — не устаревает");
    }
}
