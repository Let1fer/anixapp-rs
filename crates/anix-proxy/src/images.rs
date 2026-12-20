//! Картинки: ресайз под размер показа и дисковый кэш.
//!
//! Зачем. Постеры приезжают 600×850 и весят около 190 КБ, а показываются в
//! 150×226 логических точек — страница каталога тянула 4.5 МБ. Кэша при этом
//! не было вовсе: порт прокси меняется на каждом запуске, поэтому кэш вебвью
//! промахивался всегда. Замеры — в `docs/UX.md`.
//!
//! Что делаем: уменьшаем до запрошенной ширины, кодируем JPEG q80 и кладём на
//! диск. Ширины дискретны — иначе кэш забьётся вариантами по пикселю.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Разрешённые ширины. Соответствуют плотности сетки из `DESIGN.md`
/// (132/168/184 логических) с запасом на экраны с двойной плотностью.
/// 96 и 192 — аватары (кружки 32–48 и шапка профиля): анимированный GIF
/// на 160 вместо 96 весил 1.2 МБ против 0.47 (замер 2026-11-05).
/// 960 — баннер «Интересного» в 440 логических при двойной плотности
/// (`docs/UX-PASS-2.md`, этап 3).
const WIDTHS: [u32; 8] = [96, 160, 192, 240, 320, 480, 720, 960];

/// Качество JPEG. На постерах разница с 90 не видна, а вес вдвое меньше.
const QUALITY: u8 = 80;

/// Ближайшая разрешённая ширина не меньше запрошенной.
pub fn normalize_width(requested: u32) -> u32 {
    WIDTHS
        .into_iter()
        .find(|width| *width >= requested)
        .unwrap_or_else(|| WIDTHS[WIDTHS.len() - 1])
}

/// Путь в кэше. Ключ — адрес и ширина: одна картинка в разных размерах это
/// разные файлы.
pub fn cache_path(dir: &Path, url: &str, width: u32) -> PathBuf {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    width.hash(&mut hasher);
    // Не криптография: ключ кэша, коллизия стоит одной перекачки.
    dir.join(format!("{:016x}-{width}.jpg", hasher.finish()))
}

/// Потолок дискового кэша. Без него кэш рос вечно: каждый постер в двух-трёх
/// ширинах и GIF-аватары по сотням КБ (на машине разработчика — 37 МБ за
/// месяц прогонов), а на телефоне место ограничено.
pub const CACHE_LIMIT: u64 = 300 * 1024 * 1024;

/// Сколько записей в кэш между обрезками.
pub const TRIM_EVERY: u64 = 200;

/// Обрезает кэш до `limit` байт, начиная с давно не тронутых: попадание
/// обновляет время изменения файла ([`touch`]), так что вытесняются
/// давно не показанные. Временные `*.tmp` недописанных записей старше
/// минуты убираются заодно. Возвращает освобождённые байты.
pub fn trim(dir: &Path, limit: u64) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let now = std::time::SystemTime::now();
    let mut freed = 0;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        let stale_tmp = entry.path().extension().is_some_and(|ext| ext == "tmp")
            && now.duration_since(modified).unwrap_or_default().as_secs() > 60;
        if stale_tmp {
            if std::fs::remove_file(entry.path()).is_ok() {
                freed += meta.len();
            }
            continue;
        }
        files.push((modified, meta.len(), entry.path()));
    }
    let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
    if total <= limit {
        return freed;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
            freed += len;
        }
    }
    freed
}

/// Отмечает попадание: файл становится «свежим» для [`trim`].
pub fn touch(path: &Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

/// Атомарная запись: во временный файл и `rename`. Убитый посреди записи
/// процесс (на Android — обычное дело) иначе оставлял обрезанный JPEG,
/// который потом навсегда отдавался «из кэша».
pub fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}

/// Тип по первым байтам: в кэше лежат и JPEG, и GIF под одним
/// расширением, а вебвью нужен честный `Content-Type`.
pub fn mime(bytes: &[u8]) -> &'static str {
    match bytes {
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        _ => "image/jpeg",
    }
}

/// Уменьшает и перекодирует.
///
/// Возвращает `None`, если картинку не удалось разобрать: тогда отдаём
/// исходные байты как есть — лучше тяжёлый постер, чем пустое место.
pub fn resize(bytes: &[u8], width: u32) -> Option<Vec<u8>> {
    if mime(bytes) == "image/gif" {
        return resize_gif(bytes, width);
    }
    let image = image::load_from_memory(bytes).ok()?;
    // Увеличивать нечего: если картинка уже меньше, только перекодируем.
    let image = if image.width() > width {
        let height = (image.height() as f32 * width as f32 / image.width() as f32).round() as u32;
        image.resize(width, height.max(1), image::imageops::FilterType::Lanczos3)
    } else {
        image
    };

    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY);
    image
        .into_rgb8()
        .write_with_encoder(encoder)
        .ok()
        .map(|()| out)
}

/// Больше этого не декодируем: картинка отдаётся как есть.
pub const MAX_RESIZE: usize = 15 * 1024 * 1024;

/// Потолок кадров GIF: дальше — отдаём исходник, не перекодируя.
const MAX_GIF_FRAMES: usize = 1000;

/// GIF — это аватары, и они бывают анимированными: 897×500 на 3.5 МБ
/// показывались кружком в 36 px, мимо ресайза и мимо кэша, заново при
/// каждом показе (2026-11-05). Уменьшаем каждый кадр, задержки и повтор
/// сохраняем — анимация остаётся.
///
/// Мера — короткая сторона, а не ширина: аватар обрезается кругом по
/// короткой стороне (`object-fit: cover`), и широкий GIF по ширине 160
/// вышел бы 160×89 и расплылся бы в круге.
fn resize_gif(bytes: &[u8], side: u32) -> Option<Vec<u8>> {
    use image::AnimationDecoder;
    use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};

    use image::ImageDecoder;

    let decoder = GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    let short = w.min(h).max(1);
    if short <= side {
        // Меньше не сделать — отдаём как есть, но уже из кэша.
        return Some(bytes.to_vec());
    }
    let scale = side as f32 / short as f32;
    let (nw, nh) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );

    let mut out = Vec::new();
    {
        // Скорость квантования 10 из 30: заметно быстрее медленного
        // режима, а на кружке в 36 px разницы не видно.
        let mut encoder = GifEncoder::new_with_speed(&mut out, 10);
        encoder.set_repeat(Repeat::Infinite).ok()?;
        // Кадр за кадром: развернуть все кадры разом — это по 1.8 МБ RGBA на
        // кадр 897×500, сотни мегабайт на один аватар. Потолок по числу
        // кадров — от бесконечных GIF.
        for (index, frame) in decoder.into_frames().enumerate() {
            if index >= MAX_GIF_FRAMES {
                return Some(bytes.to_vec());
            }
            let frame = frame.ok()?;
            let delay = frame.delay();
            let small = image::imageops::resize(
                frame.buffer(),
                nw,
                nh,
                image::imageops::FilterType::Triangle,
            );
            encoder
                .encode_frame(image::Frame::from_parts(small, 0, 0, delay))
                .ok()?;
        }
    }
    // Уменьшенный не должен весить больше исходного.
    (out.len() < bytes.len())
        .then_some(out)
        .or_else(|| Some(bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_are_discrete() {
        // Запрос по пикселю не должен плодить варианты в кэше.
        assert_eq!(normalize_width(72), 96);
        assert_eq!(normalize_width(150), 160);
        assert_eq!(normalize_width(192), 192);
        assert_eq!(normalize_width(161), 192);
        assert_eq!(normalize_width(193), 240);
        assert_eq!(normalize_width(880), 960);
        assert_eq!(normalize_width(10_000), 960);
    }

    #[test]
    fn cache_key_separates_sizes_and_urls() {
        let dir = Path::new("/tmp");
        let a = cache_path(dir, "https://example.com/a.jpg", 160);
        let b = cache_path(dir, "https://example.com/a.jpg", 240);
        let c = cache_path(dir, "https://example.com/b.jpg", 160);
        assert_ne!(a, b, "разные размеры — разные файлы");
        assert_ne!(a, c, "разные адреса — разные файлы");
    }

    #[test]
    fn animated_gif_shrinks_and_keeps_frames() {
        use image::AnimationDecoder;
        use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};

        // Широкий анимированный аватар: 400×200, три кадра.
        let mut source = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut source);
            encoder.set_repeat(Repeat::Infinite).unwrap();
            for shade in [0u8, 120, 240] {
                let buffer = image::RgbaImage::from_fn(400, 200, |x, y| {
                    image::Rgba([(x % 256) as u8, (y % 256) as u8, shade, 255])
                });
                let delay = image::Delay::from_numer_denom_ms(100, 1);
                encoder
                    .encode_frame(image::Frame::from_parts(buffer, 0, 0, delay))
                    .unwrap();
            }
        }
        let small = resize(&source, 160).expect("GIF должен разобраться");
        assert_eq!(mime(&small), "image/gif", "остаётся GIF — анимация жива");
        let frames = GifDecoder::new(std::io::Cursor::new(&small))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), 3, "все кадры на месте");
        let first = frames[0].buffer();
        assert_eq!(
            (first.width(), first.height()),
            (320, 160),
            "короткая сторона — 160"
        );
        assert!(
            small.len() < source.len(),
            "{} против {}",
            small.len(),
            source.len()
        );
    }

    #[test]
    fn trim_drops_least_recently_used_first() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old.jpg");
        let fresh = dir.path().join("fresh.jpg");
        store(&old, &[0; 600]).unwrap();
        store(&fresh, &[0; 600]).unwrap();
        // «Старый» — давно не показанный.
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(past)
            .unwrap();
        assert_eq!(trim(dir.path(), 1000), 600);
        assert!(!old.exists(), "вытеснен давно не тронутый");
        assert!(fresh.exists());
        assert_eq!(
            trim(dir.path(), 1000),
            0,
            "в пределах потолка ничего не трогаем"
        );
    }

    #[test]
    fn mime_by_magic_bytes() {
        assert_eq!(mime(b"GIF89a..."), "image/gif");
        assert_eq!(mime(b"\x89PNG\r\n"), "image/png");
        assert_eq!(mime(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
        assert_eq!(mime(&[0xFF, 0xD8, 0xFF]), "image/jpeg");
    }

    #[test]
    fn broken_bytes_do_not_panic() {
        assert!(resize(b"not an image at all", 160).is_none());
    }

    #[test]
    fn real_image_shrinks() {
        // Рисуем градиент 600x850 — пропорции постера Anixart.
        let source = image::RgbImage::from_fn(600, 850, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut original = Vec::new();
        image::DynamicImage::ImageRgb8(source)
            .write_to(
                &mut std::io::Cursor::new(&mut original),
                image::ImageFormat::Jpeg,
            )
            .unwrap();

        let small = resize(&original, 160).expect("картинка должна разобраться");
        let decoded = image::load_from_memory(&small).unwrap();
        assert_eq!(decoded.width(), 160);
        assert_eq!(decoded.height(), 227, "пропорция сохраняется");
        assert!(
            small.len() < original.len(),
            "уменьшенная должна весить меньше: {} против {}",
            small.len(),
            original.len()
        );
    }
}
