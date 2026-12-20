//! Оценка размера загрузок и решение «хватит ли места».
//!
//! Размер серии заранее неизвестен: у HLS есть длительность и число
//! сегментов, но не вес. Поэтому оценка — длительность × средний поток
//! качества, а если серии этого релиза в этом качестве уже скачаны — их
//! средний размер. Отсюда «≈» во всех подписях.
//!
//! Сколько свободно на диске, модуль не знает: это платформенный вызов, и
//! живёт он в приложении. Сюда число приходит готовым.

use std::path::Path;

use crate::queue::{Entry, Status};

/// Длительность серии, когда её негде взять: обычная серия с заставками.
pub const DEFAULT_EPISODE_SECONDS: f64 = 24.0 * 60.0;

/// Запас, без которого место считается кончившимся: сборка MP4 держит рядом
/// с файлом промежуточные дорожки, а система на последних мегабайтах
/// начинает отказывать всем подряд.
pub const RESERVE_BYTES: u64 = 300 * 1024 * 1024;

/// Средний поток по высоте кадра, бит/с (видео вместе со звуком).
///
/// Замеры по скачанному с kodik и AniLibria: 720p — около 260 МБ за серию
/// в 24 минуты. Между строками таблицы — линейно, за краями — по крайней.
const BITRATES: [(u32, f64); 6] = [
    (240, 350_000.0),
    (360, 500_000.0),
    (480, 780_000.0),
    (720, 1_480_000.0),
    (1080, 3_000_000.0),
    (2160, 9_000_000.0),
];

/// Средний поток для высоты кадра, бит/с.
pub fn bitrate(quality: u32) -> f64 {
    let (lowest, highest) = (BITRATES[0], BITRATES[BITRATES.len() - 1]);
    if quality <= lowest.0 {
        return lowest.1;
    }
    if quality >= highest.0 {
        return highest.1;
    }
    for pair in BITRATES.windows(2) {
        let ((low, slow), (high, fast)) = (pair[0], pair[1]);
        if quality <= high {
            let share = f64::from(quality - low) / f64::from(high - low);
            return slow + (fast - slow) * share;
        }
    }
    highest.1
}

/// Оценка веса одной серии по длительности и качеству.
pub fn episode_bytes(quality: u32, seconds: f64) -> u64 {
    let seconds = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        DEFAULT_EPISODE_SECONDS
    };
    (bitrate(quality) / 8.0 * seconds) as u64
}

/// Средний размер уже скачанных серий релиза в этом качестве — по файлам
/// на диске. `None` — таких нет, и оценивать надо по таблице.
pub fn known_episode_bytes(entries: &[Entry], release_id: i64, quality: u32) -> Option<u64> {
    let sizes: Vec<u64> = entries
        .iter()
        .filter(|entry| entry.release_id == release_id && entry.status == Status::Done)
        .filter(|entry| {
            entry
                .meta
                .as_ref()
                .is_some_and(|meta| meta.quality == quality)
        })
        .filter_map(|entry| file_size(&entry.path))
        .filter(|size| *size > 0)
        .collect();
    if sizes.is_empty() {
        return None;
    }
    Some(sizes.iter().sum::<u64>() / sizes.len() as u64)
}

fn file_size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|meta| meta.len())
}

/// Сколько ещё предстоит скачать записи очереди: оценка полного размера
/// минус уже скачанное. У начатой серии полный размер считается по её же
/// доле — это точнее таблицы.
pub fn entry_bytes_left(entry: &Entry, fallback_quality: u32, known: Option<u64>) -> u64 {
    let fraction = entry.fraction();
    if fraction > 0.0 && entry.bytes > 0 {
        let total = entry.bytes as f64 / fraction;
        return (total - entry.bytes as f64).max(0.0) as u64;
    }
    let quality = entry
        .meta
        .as_ref()
        .map(|meta| meta.quality)
        .or(entry.quality)
        .unwrap_or(fallback_quality);
    known.unwrap_or_else(|| episode_bytes(quality, DEFAULT_EPISODE_SECONDS))
}

/// Сколько ещё нужно очереди: всё, что ждёт или качается. Пауза в счёт не
/// идёт — она ничего не качает, пока её не снимут.
pub fn queue_bytes_left(entries: &[Entry], fallback_quality: u32) -> u64 {
    entries
        .iter()
        .filter(|entry| matches!(entry.status, Status::Queued | Status::Running))
        .map(|entry| {
            let quality = entry
                .meta
                .as_ref()
                .map(|meta| meta.quality)
                .or(entry.quality)
                .unwrap_or(fallback_quality);
            let known = known_episode_bytes(entries, entry.release_id, quality);
            entry_bytes_left(entry, fallback_quality, known)
        })
        .sum()
}

/// Поместится ли загрузка: нужное и запас — в свободное. Свободное место
/// неизвестно (`None`) — не пугаем: запретить загрузку по незнанию хуже,
/// чем дать ей упасть с понятной ошибкой.
pub fn fits(needed: u64, free: Option<u64>) -> bool {
    match free {
        Some(free) => needed.saturating_add(RESERVE_BYTES) <= free,
        None => true,
    }
}

/// Сколько не хватает: нужное с запасом минус свободное. Ноль — хватает
/// или свободное место неизвестно.
pub fn shortfall(needed: u64, free: Option<u64>) -> u64 {
    match free {
        Some(free) if needed > 0 => needed.saturating_add(RESERVE_BYTES).saturating_sub(free),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::Meta;
    use std::path::PathBuf;

    const MB: u64 = 1024 * 1024;

    fn entry(id: u64, status: Status) -> Entry {
        Entry {
            id,
            release_id: 7,
            voiceover_id: 1,
            source_id: 1,
            position: id as i32,
            title: "Т".into(),
            embed_url: format!("https://k/{id}"),
            status,
            path: PathBuf::from(format!("/нет/{id:02} серия.mp4")),
            segments_done: 0,
            segments_total: 0,
            bytes: 0,
            meta: None,
            voiceover: None,
            quality: None,
        }
    }

    #[test]
    fn bitrate_follows_the_table_and_interpolates() {
        assert_eq!(bitrate(720), 1_480_000.0);
        assert_eq!(bitrate(100), 350_000.0, "ниже таблицы — по нижней строке");
        assert_eq!(bitrate(4320), 9_000_000.0);
        let between = bitrate(600);
        assert!(between > bitrate(480) && between < bitrate(720));
    }

    #[test]
    fn episode_size_is_about_what_was_measured() {
        // 720p, 24 минуты — около 250 МБ.
        let size = episode_bytes(720, 24.0 * 60.0) / MB;
        assert!((240..=270).contains(&size), "{size} МБ");
        // Чем ниже качество, тем меньше.
        assert!(episode_bytes(480, 1440.0) < episode_bytes(720, 1440.0));
        // Без длительности берётся обычная серия.
        assert_eq!(episode_bytes(720, 0.0), episode_bytes(720, 1440.0));
        assert_eq!(episode_bytes(720, f64::NAN), episode_bytes(720, 1440.0));
    }

    #[test]
    fn downloaded_episodes_refine_the_estimate() {
        let dir = tempfile::tempdir().unwrap();
        let mut entries = Vec::new();
        for (id, size) in [(1u64, 100usize), (2, 300)] {
            let mut done = entry(id, Status::Done);
            done.path = dir.path().join(format!("{id}.mp4"));
            std::fs::write(&done.path, vec![0u8; size]).unwrap();
            done.meta = Some(Meta {
                quality: 720,
                opening: None,
                ending: None,
            });
            entries.push(done);
        }
        assert_eq!(known_episode_bytes(&entries, 7, 720), Some(200));
        assert_eq!(
            known_episode_bytes(&entries, 7, 480),
            None,
            "другое качество"
        );
        assert_eq!(known_episode_bytes(&entries, 8, 720), None, "другой релиз");
    }

    #[test]
    fn started_download_is_measured_by_its_own_share() {
        let mut running = entry(1, Status::Running);
        running.segments_done = 25;
        running.segments_total = 100;
        running.bytes = 50 * MB;
        // Четверть — 50 МБ, значит осталось 150.
        assert_eq!(entry_bytes_left(&running, 1080, None), 150 * MB);

        let mut waiting = entry(2, Status::Queued);
        waiting.quality = Some(480);
        assert_eq!(
            entry_bytes_left(&waiting, 1080, None),
            episode_bytes(480, DEFAULT_EPISODE_SECONDS),
            "качество записи главнее настройки"
        );
        assert_eq!(entry_bytes_left(&waiting, 1080, Some(9)), 9);
    }

    #[test]
    fn queue_needs_only_what_waits_or_runs() {
        let entries = vec![
            entry(1, Status::Queued),
            entry(2, Status::Paused),
            entry(3, Status::Done),
            entry(4, Status::Failed("обрыв".into())),
        ];
        assert_eq!(
            queue_bytes_left(&entries, 720),
            episode_bytes(720, DEFAULT_EPISODE_SECONDS)
        );
        assert_eq!(queue_bytes_left(&[], 720), 0);
    }

    #[test]
    fn space_is_short_when_the_reserve_does_not_fit() {
        let gb = 1024 * MB;
        assert!(fits(gb, Some(2 * gb)));
        assert!(!fits(gb, Some(gb)), "без запаса — не помещается");
        assert!(fits(gb, None), "свободное неизвестно — не пугаем");

        assert_eq!(shortfall(gb, Some(2 * gb)), 0);
        assert_eq!(shortfall(gb, Some(gb)), RESERVE_BYTES);
        assert_eq!(shortfall(0, Some(0)), 0, "пустой очереди ничего не нужно");
        assert_eq!(shortfall(gb, None), 0);
    }
}
