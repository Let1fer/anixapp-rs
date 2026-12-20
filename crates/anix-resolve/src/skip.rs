//! Метки пропуска: опенинг и эндинг.
//!
//! Kodik отдаёт их на странице плеера вызовом
//! `parseSkipButton("1:49-3:19,23:32-25:13", "anime")` — списком интервалов
//! без подписей, что из них что. Классификация — порт `classifySkipRanges`
//! из `anixapp/electron/lib/skip-marks.js`.
//!
//! Разбирать приходится эвристикой, потому что первым интервалом часто идёт
//! короткий бампер озвучки, а не опенинг. Пропустить его вместе с началом серии
//! — заметная ошибка: зритель теряет первые секунды сюжета.
//!
//! **Отступление от `anixapp`.** Там бампер сливается с опенингом независимо от
//! разрыва между ними: условие `intro.end > opening.start + 8` отсекает только
//! перекрывающиеся интервалы. При метках `0:05-0:25,1:30-3:00` это даёт один
//! пропуск с 0:05 до 3:00 и съедает 65 секунд реального содержания серии.
//! Мы сливаем только вплотную стоящие интервалы.

use serde::{Deserialize, Serialize};

/// Короче типичного опенинга — значит, бампер озвучки.
const INTRO_MAX_DURATION: f64 = 45.0;
/// Типичная длительность опенинга.
const OP_MIN_DURATION: f64 = 50.0;
const OP_MAX_DURATION: f64 = 200.0;
/// Позже этой секунды интервал уже не может быть опенингом.
const OP_LATEST_START: f64 = 720.0;
/// Раньше этой секунды интервал не может быть эндингом.
const ED_EARLIEST_START: f64 = 480.0;
/// Максимальный разрыв, при котором бампер и опенинг считаются одним куском.
const INTRO_MERGE_GAP: f64 = 8.0;

/// Интервал в секундах от начала серии.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Range {
    pub start: f64,
    pub end: f64,
}

impl Range {
    /// Интервал короче двух секунд смысла не имеет — кнопку показывать негде.
    fn new(start: f64, end: f64) -> Option<Self> {
        if !start.is_finite() || !end.is_finite() || end - start < 2.0 {
            return None;
        }
        Some(Self { start, end })
    }

    pub fn duration(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    /// Короткий бампер в начале серии, а не опенинг.
    fn is_intro(&self) -> bool {
        let duration = self.duration();
        duration > 0.0 && duration < INTRO_MAX_DURATION && self.start < 90.0
    }

    fn looks_like_opening(&self) -> bool {
        !self.is_intro()
            && (OP_MIN_DURATION..=OP_MAX_DURATION).contains(&self.duration())
            && self.start < OP_LATEST_START
    }

    /// Сливает бампер с опенингом, если он стоит вплотную.
    ///
    /// Иначе получились бы два пропуска подряд с секундной паузой между ними.
    /// Разрыв больше [`INTRO_MERGE_GAP`] означает, что между ними идёт
    /// содержание серии, и слияние его бы проглотило.
    fn merged_with_intro(self, intro: Option<Range>) -> Range {
        match intro {
            Some(intro) if (self.start - intro.end).abs() <= INTRO_MERGE_GAP => Range {
                start: intro.start.min(self.start),
                end: self.end,
            },
            _ => self,
        }
    }
}

/// Что можно пропустить в серии.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct SkipMarks {
    pub opening: Option<Range>,
    pub ending: Option<Range>,
}

impl SkipMarks {
    fn new(opening: Option<Range>, ending: Option<Range>) -> Option<Self> {
        (opening.is_some() || ending.is_some()).then_some(Self { opening, ending })
    }
}

/// Разбирает `1:49`, `23:32` или `1:02:05` в секунды.
fn parse_clock(raw: &str) -> Option<f64> {
    let parts: Vec<f64> = raw
        .trim()
        .split(':')
        .map(|part| part.trim().parse::<f64>().ok())
        .collect::<Option<_>>()?;
    match parts.as_slice() {
        [hours, minutes, seconds] => Some(hours * 3600.0 + minutes * 60.0 + seconds),
        [minutes, seconds] => Some(minutes * 60.0 + seconds),
        [seconds] => Some(*seconds),
        _ => None,
    }
}

/// Разбирает список интервалов вида `1:49-3:19,23:32-25:13`.
pub fn parse_ranges(raw: &str) -> Vec<Range> {
    raw.split(',')
        .filter_map(|part| {
            let (from, to) = part.split_once('-')?;
            Range::new(parse_clock(from)?, parse_clock(to)?)
        })
        .collect()
}

/// Выбирает опенинг среди кандидатов.
fn pick_opening(candidates: &[Range]) -> Option<Range> {
    let longest = |list: Vec<Range>| {
        list.into_iter()
            .max_by(|a, b| a.duration().total_cmp(&b.duration()))
    };

    let typical: Vec<Range> = candidates
        .iter()
        .copied()
        .filter(Range::looks_like_opening)
        .collect();
    if let Some(found) = longest(typical) {
        return Some(found);
    }

    let early: Vec<Range> = candidates
        .iter()
        .copied()
        .filter(|r| r.start < 600.0 && !r.is_intro())
        .collect();
    if let Some(found) = longest(early) {
        return Some(found);
    }

    // Одинокий бампер опенингом не считаем: пропуск с 0:00 съест начало серии.
    if candidates.len() == 1 && candidates[0].is_intro() {
        return None;
    }
    candidates.iter().copied().find(|r| !r.is_intro())
}

/// Раскладывает интервалы на опенинг и эндинг.
pub fn classify(ranges: &[Range]) -> Option<SkipMarks> {
    let intro = ranges.iter().copied().find(Range::is_intro);

    match ranges {
        [] => None,

        [only] => {
            if only.is_intro() {
                None
            } else if only.start >= 600.0 {
                SkipMarks::new(None, Some(*only))
            } else {
                SkipMarks::new(Some(*only), None)
            }
        }

        [first, second] => {
            if first.is_intro() {
                // Бампер и что-то ещё: понять, опенинг это или эндинг.
                if second.start >= ED_EARLIEST_START && !second.looks_like_opening() {
                    return SkipMarks::new(None, Some(*second));
                }
                if second.looks_like_opening() {
                    return SkipMarks::new(Some(second.merged_with_intro(Some(*first))), None);
                }
                return match pick_opening(ranges) {
                    Some(opening) if opening == *second => {
                        SkipMarks::new(Some(second.merged_with_intro(Some(*first))), None)
                    }
                    _ => {
                        SkipMarks::new(None, (second.start >= ED_EARLIEST_START).then_some(*second))
                    }
                };
            }
            // Обычная пара: опенинг и эндинг.
            SkipMarks::new(Some(*first), Some(*second))
        }

        _ => {
            let (ending, rest) = ranges.split_last()?;
            let opening = pick_opening(rest).map(|op| op.merged_with_intro(intro));
            SkipMarks::new(opening, Some(*ending))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(raw: &str) -> Vec<Range> {
        parse_ranges(raw)
    }

    #[test]
    fn parses_clock_formats() {
        assert_eq!(parse_clock("90"), Some(90.0));
        assert_eq!(parse_clock("1:30"), Some(90.0));
        assert_eq!(parse_clock("1:02:05"), Some(3725.0));
        assert_eq!(parse_clock("не время"), None);
    }

    #[test]
    fn parses_range_list() {
        let list = ranges("1:49-3:19,23:32-25:13");
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0],
            Range {
                start: 109.0,
                end: 199.0
            }
        );
        assert_eq!(
            list[1],
            Range {
                start: 1412.0,
                end: 1513.0
            }
        );
    }

    #[test]
    fn drops_degenerate_ranges() {
        // Меньше двух секунд и мусор — кнопку показывать негде.
        assert!(ranges("1:00-1:01").is_empty());
        assert!(ranges("что-то").is_empty());
        assert!(ranges("").is_empty());
    }

    #[test]
    fn single_late_range_is_the_ending() {
        // Реальные метки серии: parseSkipButton("22:47-25:00", "anime").
        let marks = classify(&ranges("22:47-25:00")).unwrap();
        assert!(marks.opening.is_none());
        assert_eq!(marks.ending.unwrap().start, 1367.0);
    }

    #[test]
    fn single_early_range_is_the_opening() {
        let marks = classify(&ranges("1:30-3:00")).unwrap();
        assert_eq!(marks.opening.unwrap().start, 90.0);
        assert!(marks.ending.is_none());
    }

    #[test]
    fn lone_voiceover_intro_is_not_an_opening() {
        // Пропуск с 0:00 съел бы начало серии — лучше не предлагать ничего.
        assert!(classify(&ranges("0:00-0:20")).is_none());
    }

    #[test]
    fn plain_pair_is_opening_and_ending() {
        let marks = classify(&ranges("1:49-3:19,23:32-25:13")).unwrap();
        assert_eq!(marks.opening.unwrap().start, 109.0);
        assert_eq!(marks.ending.unwrap().start, 1412.0);
    }

    #[test]
    fn intro_next_to_opening_is_merged_into_one_skip() {
        // Бампер 0:05-0:25 вплотную к опенингу 0:28-2:00: два пропуска подряд
        // с трёхсекундной паузой раздражают, поэтому склеиваем.
        let marks = classify(&ranges("0:05-0:25,0:28-2:00")).unwrap();
        let opening = marks.opening.unwrap();
        assert_eq!(opening.start, 5.0);
        assert_eq!(opening.end, 120.0);
    }

    #[test]
    fn intro_far_from_opening_is_not_merged() {
        // Между 0:25 и 1:30 идёт содержание серии: слить их значило бы
        // проглотить холодное открытие. `anixapp` здесь сливает — см. модуль.
        let marks = classify(&ranges("0:05-0:25,1:30-3:00")).unwrap();
        let opening = marks.opening.unwrap();
        assert_eq!(opening.start, 90.0);
        assert_eq!(opening.end, 180.0);
    }

    #[test]
    fn intro_plus_ending_gives_no_opening() {
        // Настоящего опенинга в метках нет — в начале не скипаем.
        let marks = classify(&ranges("0:05-0:25,22:00-24:00")).unwrap();
        assert!(marks.opening.is_none());
        assert_eq!(marks.ending.unwrap().start, 1320.0);
    }

    #[test]
    fn three_ranges_take_last_as_ending() {
        let marks = classify(&ranges("0:05-0:25,0:30-2:00,23:00-25:00")).unwrap();
        assert_eq!(marks.opening.unwrap().start, 5.0, "бампер слит с опенингом");
        assert_eq!(marks.ending.unwrap().start, 1380.0);
    }

    #[test]
    fn empty_input_yields_nothing() {
        assert!(classify(&[]).is_none());
    }
}
