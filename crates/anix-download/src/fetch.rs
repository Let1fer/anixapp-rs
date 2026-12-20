//! Загрузка серии: скачивание сегментов и сборка в MP4.
//!
//! Сегменты качаются параллельно, а собираются строго по порядку: разбор
//! транспортного потока последователен, ему нельзя дать сегмент вперёд.
//! Поэтому готовые ждут своей очереди в окне ограниченного размера.
//!
//! Заголовки, зеркала и повторы — забота `anix-proxy`: загрузчику передают
//! уже проксированный адрес манифеста, а относительные ссылки сегментов
//! разрешаются относительно него и остаются проксированными.

use std::path::{Path, PathBuf};

use url::Url;

use crate::hls;
use crate::remux::{RemuxError, Remuxer};

/// Сколько сегментов качать одновременно.
///
/// Восемь — компромисс: CDN отвечает быстрее при нескольких потоках, но окно
/// готовых сегментов держится в памяти, а каждый весит около двух мегабайт.
pub const CONCURRENCY: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("не удалось получить плейлист {url}: {source}")]
    Playlist {
        url: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("плейлист {url} ответил HTTP {status}")]
    PlaylistStatus { url: String, status: u16 },

    #[error(transparent)]
    Hls(#[from] hls::HlsError),

    #[error("сегмент {index} из {total} не скачался: {reason}")]
    Segment {
        index: usize,
        total: usize,
        reason: String,
    },

    #[error(transparent)]
    Remux(#[from] RemuxError),

    #[error("загрузка отменена")]
    Cancelled,
}

/// Насколько продвинулась загрузка.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub segments_done: usize,
    pub segments_total: usize,
    pub bytes: u64,
}

impl Progress {
    /// Доля выполненного, 0.0–1.0.
    pub fn fraction(&self) -> f64 {
        if self.segments_total == 0 {
            return 0.0;
        }
        self.segments_done as f64 / self.segments_total as f64
    }
}

/// Что решает вызывающий по ходу загрузки.
pub trait Watcher: Send {
    /// Сообщает о продвижении. Зовётся после каждого собранного сегмента.
    fn progress(&mut self, progress: Progress);

    /// Продолжать ли. `false` — прерваться и убрать недописанное.
    fn should_continue(&self) -> bool {
        true
    }
}

/// Наблюдатель, которому всё равно.
pub struct Silent;

impl Watcher for Silent {
    fn progress(&mut self, _progress: Progress) {}
}

/// Что именно качается по этому пути: качество и источник.
///
/// Путь файла у серии один на все качества и озвучки
/// (`<название>/NN серия.mp4`), а недокачанное переживает паузу, сбой и
/// перезапуск. Без этой привязки хвост, начатый в 1080, продолжался в 480
/// (сменили настройку, выбрали другое качество в диалоге, поставили ту же
/// серию из другой озвучки) — и склейка двух потоков выходила «готовой».
///
/// Адрес манифеста сюда не годится: он проксированный (порт и токен живут
/// до перезапуска) и подписан на считанные часы. Источник называет
/// вызывающий — тем, что не меняется от размотки к размотке.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Variant {
    /// Высота кадра выбранного качества.
    pub quality: u32,
    /// Постоянное имя источника: номер источника и адрес эмбеда.
    pub source: String,
}

impl Variant {
    /// Отпечаток недокачанного: вариант, способ загрузки и размер — число
    /// сегментов плейлиста или длина файла. Размер ловит то, чего не видно
    /// в варианте: источник перезалил серию под тем же адресом.
    fn fingerprint(&self, kind: &str, size: u64) -> String {
        format!("{kind}|{}|{size}|{}", self.quality, self.source)
    }
}

/// Скачивает серию по указанному пути, не различая вариантов.
///
/// Для одноразовых загрузок, у которых путь свой и вариант один (фикстура
/// самопроверки, тесты). Очередь зовёт [`episode_as`].
pub async fn episode(
    http: &reqwest::Client,
    source: &Url,
    output: &Path,
    watcher: &mut impl Watcher,
) -> Result<(), DownloadError> {
    episode_as(http, source, output, &Variant::default(), watcher).await
}

/// Скачивает вариант серии по указанному пути.
///
/// Выбирает способ по ссылке: плейлист HLS собирается из сегментов, а прямой
/// файл качается частями по Range — пересобирать его не нужно, он уже MP4.
/// Недокачанное продолжается, только если оно начато под тот же вариант
/// ([`Variant`]); иначе загрузка идёт с начала.
pub async fn episode_as(
    http: &reqwest::Client,
    source: &Url,
    output: &Path,
    variant: &Variant,
    watcher: &mut impl Watcher,
) -> Result<(), DownloadError> {
    if is_playlist(source) {
        from_playlist(http, source, output, variant, watcher).await
    } else {
        direct(http, source, output, variant, watcher).await
    }
}

/// Плейлист ли это. Смотрим на путь: у kodik он выглядит как
/// `720.mp4:hls:manifest.m3u8`, то есть `.mp4` в имени ещё ничего не значит.
fn is_playlist(url: &Url) -> bool {
    let path = url.path().to_ascii_lowercase();
    path.ends_with(".m3u8") || path.contains(":hls:")
}

/// Скачивает серию из плейлиста и собирает её в MP4.
///
/// Файл появляется под именем с суффиксом `.part` и переименовывается в конце:
/// незаконченная загрузка не должна выглядеть как готовая серия.
async fn from_playlist(
    http: &reqwest::Client,
    manifest: &Url,
    output: &Path,
    variant: &Variant,
    watcher: &mut impl Watcher,
) -> Result<(), DownloadError> {
    let text = fetch_playlist(http, manifest).await?;
    let segments = hls::parse(&text, manifest)?;
    let total = segments.len();

    let partial = partial_path(output);
    let mark = variant.fingerprint("hls", total as u64);
    let (mut remuxer, done, mut bytes) = Remuxer::resume(&partial, &mark)?;
    if done > 0 {
        log_resume(done, total);
    } else {
        // С нуля: недописанный файл прямой загрузки по тому же пути (та же
        // серия из источника с готовым MP4) больше ничей.
        let _ = std::fs::remove_file(&partial);
        let _ = std::fs::remove_file(mark_path(&partial));
    }

    let result = assemble(
        http,
        &segments,
        &mut remuxer,
        &partial,
        &mut bytes,
        watcher,
        total,
        done,
    )
    .await;

    match result {
        Ok(()) => {
            remuxer.finish(&partial)?;
            std::fs::rename(&partial, output).map_err(|source| {
                DownloadError::Remux(RemuxError::Io {
                    action: "переименовать",
                    path: partial.display().to_string(),
                    source,
                })
            })?;
            Ok(())
        }
        Err(err) => {
            // Промежуточные файлы и состояние остаются: по ним загрузка
            // продолжится. Убирает их только `finish` при успехе или
            // снятие записи из очереди.
            Err(err)
        }
    }
}

/// Через сколько сегментов сохранять состояние сборки (≈ минута видео).
const CHECKPOINT_EVERY: usize = 10;

/// Качает сегменты окном и отдаёт их сборщику по порядку.
#[allow(clippy::too_many_arguments)]
async fn assemble(
    http: &reqwest::Client,
    segments: &[hls::Segment],
    remuxer: &mut Remuxer,
    partial: &Path,
    bytes: &mut u64,
    watcher: &mut impl Watcher,
    total: usize,
    already_done: usize,
) -> Result<(), DownloadError> {
    use futures_util::stream::{FuturesOrdered, StreamExt};

    let mut pending = FuturesOrdered::new();
    let mut next = already_done;
    let mut done = already_done;

    // Заполняем окно, дальше поддерживаем его размер: на каждый собранный
    // сегмент ставим в очередь следующий.
    while done < total {
        while pending.len() < CONCURRENCY && next < total {
            let url = segments[next].url.clone();
            let client = http.clone();
            let index = next;
            pending.push_back(async move { (index, segment(&client, &url).await) });
            next += 1;
        }

        let Some((index, outcome)) = pending.next().await else {
            break;
        };
        let data = outcome.map_err(|reason| DownloadError::Segment {
            index,
            total,
            reason,
        })?;
        *bytes += data.len() as u64;
        remuxer.push(&data)?;
        done += 1;
        // Точка сохранения раз в `CHECKPOINT_EVERY` сегментов: с неё
        // продолжится прерванная загрузка. После каждого сегмента она
        // сериализовала все таблицы отсчётов — к концу серии мегабайты
        // JSON на сегмент, сотни мегабайт записи за серию. Обрыв теперь
        // стоит до десятка сегментов перекачки; лишнее после точки
        // `Remuxer::resume` отрезает.
        if done.is_multiple_of(CHECKPOINT_EVERY) {
            remuxer.checkpoint(partial, done, *bytes)?;
        }

        watcher.progress(Progress {
            segments_done: done,
            segments_total: total,
            bytes: *bytes,
        });
        if !watcher.should_continue() {
            // Остановка (пауза или отмена) — не обрыв: момент выбран, и
            // точку сохранения ставим здесь же, чтобы «Продолжить» не
            // перекачивало до десятка сегментов после последней.
            if !done.is_multiple_of(CHECKPOINT_EVERY) {
                remuxer.checkpoint(partial, done, *bytes)?;
            }
            return Err(DownloadError::Cancelled);
        }
    }
    Ok(())
}

async fn fetch_playlist(http: &reqwest::Client, url: &Url) -> Result<String, DownloadError> {
    let response =
        http.get(url.clone())
            .send()
            .await
            .map_err(|source| DownloadError::Playlist {
                url: url.to_string(),
                source,
            })?;
    let status = response.status();
    if !status.is_success() {
        return Err(DownloadError::PlaylistStatus {
            url: url.to_string(),
            status: status.as_u16(),
        });
    }
    response
        .text()
        .await
        .map_err(|source| DownloadError::Playlist {
            url: url.to_string(),
            source,
        })
}

/// Качает один сегмент. Повторы живут в прокси, здесь их нет.
async fn segment(http: &reqwest::Client, url: &Url) -> Result<Vec<u8>, String> {
    let response = http
        .get(url.clone())
        .send()
        .await
        .map_err(|err| err.to_string())?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|err| err.to_string())
}

fn log_resume(done: usize, total: usize) {
    tracing::info!(done, total, "продолжаю прерванную загрузку");
}

/// `серия.mp4` → `серия.mp4.part`.
pub fn partial_path(output: &Path) -> PathBuf {
    let mut name = output.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

/// `серия.mp4.part` → `серия.mp4.part.variant`: отпечаток варианта, под
/// который начат недописанный файл прямой загрузки. У HLS отпечаток лежит
/// в состоянии сборки (`.state`), а у прямого файла состояния нет.
fn mark_path(partial: &Path) -> PathBuf {
    let mut name = partial.as_os_str().to_os_string();
    name.push(".variant");
    PathBuf::from(name)
}

/// Размер куска при загрузке прямой ссылки.
///
/// Четыре мегабайта: меньше — накладные расходы на запрос заметны, больше —
/// потерянный при обрыве кусок приходится качать заново.
const CHUNK: u64 = 4 * 1024 * 1024;

/// С какого куска продолжать прямую загрузку: сколько целых кусков уже
/// лежит в недописанном файле и сколько байт от него оставить.
///
/// Продолжать можно только там, где файл делится на куски (сервер умеет
/// Range и назвал размер); иначе — честно сначала, `(0, 0)`. Хвост после
/// последнего целого куска отбрасывается: кусок пишется одним вызовом, но
/// обрыв питания мог оставить его половину. Файл длиннее самого источника —
/// чужой или от другого качества, его тоже не продолжаем.
pub fn resume_point(existing: u64, total: Option<u64>, chunk: u64) -> (usize, u64) {
    let Some(total) = total.filter(|total| *total > chunk) else {
        return (0, 0);
    };
    if existing >= total {
        return (0, 0);
    }
    let whole = existing / chunk;
    (whole as usize, whole * chunk)
}

/// Качает прямую ссылку частями по Range.
///
/// Пересборка не нужна: по такой ссылке уже лежит готовый MP4. Части идут
/// параллельно, но записываются по порядку — так файл дописывается
/// последовательно и не требует места под всё сразу. Остановленная загрузка
/// (пауза, отмена, обрыв) оставляет недописанный файл, и следующая попытка
/// продолжает с последнего целого куска — если сервер умеет Range.
async fn direct(
    http: &reqwest::Client,
    source: &Url,
    output: &Path,
    variant: &Variant,
    watcher: &mut impl Watcher,
) -> Result<(), DownloadError> {
    use futures_util::stream::{FuturesOrdered, StreamExt};
    use std::io::Write;

    let total_bytes = content_length(http, source).await;
    let partial = partial_path(output);
    // Недописанное — наше, только если рядом лежит отпечаток этого же
    // варианта и той же длины файла. Без отпечатка (файл от версии до него
    // или от сборки HLS) под какое качество он начат, узнать неоткуда:
    // начинаем заново — это один перекачанный хвост против битой серии.
    let mark = variant.fingerprint("file", total_bytes.unwrap_or(0));
    let mark_file = mark_path(&partial);
    let ours = std::fs::read_to_string(&mark_file).is_ok_and(|saved| saved == mark);
    let existing = if ours {
        std::fs::metadata(&partial)
            .map(|meta| meta.len())
            .unwrap_or(0)
    } else {
        0
    };
    let (start, keep) = resume_point(existing, total_bytes, CHUNK);
    let fail = |action: &'static str| {
        let path = partial.display().to_string();
        move |source: std::io::Error| {
            DownloadError::Remux(RemuxError::Io {
                action,
                path,
                source,
            })
        }
    };
    let file = if start > 0 {
        // Продолжение: оставляем целые куски и дописываем в конец.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&partial)
            .map_err(fail("открыть"))?;
        file.set_len(keep).map_err(fail("обрезать"))?;
        let mut file = file;
        {
            use std::io::Seek;
            file.seek(std::io::SeekFrom::End(0))
                .map_err(fail("перемотать"))?;
        }
        tracing::info!(start, keep, "продолжаю прерванную загрузку файла");
        file
    } else {
        // С нуля. Порядок важен при обрыве: сначала уходит прежний
        // отпечаток (и всё остальное от прежней попытки, включая состояние
        // сборки HLS), потом обнуляется файл, и только потом пишется новый
        // отпечаток — он никогда не лежит рядом с чужими данными.
        discard(output);
        let file = std::fs::File::create(&partial).map_err(fail("создать"))?;
        std::fs::write(&mark_file, &mark).map_err(|source| {
            DownloadError::Remux(RemuxError::Io {
                action: "записать",
                path: mark_file.display().to_string(),
                source,
            })
        })?;
        file
    };
    let mut writer = std::io::BufWriter::new(file);

    // Без Content-Length делить нечего — качаем одним потоком.
    let chunks: Vec<(u64, u64)> = match total_bytes {
        Some(size) if size > CHUNK => (0..size)
            .step_by(CHUNK as usize)
            .map(|start| (start, (start + CHUNK - 1).min(size - 1)))
            .collect(),
        _ => Vec::new(),
    };
    let total = chunks.len().max(1);

    let mut pending = FuturesOrdered::new();
    let mut next = start;
    let mut done = start;
    let mut bytes = keep;

    while done < total {
        while pending.len() < CONCURRENCY && next < total {
            let client = http.clone();
            let url = source.clone();
            let range = chunks.get(next).copied();
            let index = next;
            pending.push_back(async move { (index, part(&client, &url, range).await) });
            next += 1;
        }

        let Some((index, outcome)) = pending.next().await else {
            break;
        };
        let data = outcome.map_err(|reason| DownloadError::Segment {
            index,
            total,
            reason,
        })?;
        bytes += data.len() as u64;
        writer.write_all(&data).map_err(|source| {
            DownloadError::Remux(RemuxError::Io {
                action: "записать",
                path: partial.display().to_string(),
                source,
            })
        })?;
        done += 1;

        watcher.progress(Progress {
            segments_done: done,
            segments_total: total,
            bytes,
        });
        if !watcher.should_continue() {
            // Недописанное остаётся: с него продолжит «Продолжить» или
            // «Повторить». Убирает его снятие записи из очереди (`discard`).
            writer.flush().map_err(fail("сбросить"))?;
            return Err(DownloadError::Cancelled);
        }
    }

    writer.flush().map_err(|source| {
        DownloadError::Remux(RemuxError::Io {
            action: "сбросить",
            path: partial.display().to_string(),
            source,
        })
    })?;
    drop(writer);

    std::fs::rename(&partial, output).map_err(|source| {
        DownloadError::Remux(RemuxError::Io {
            action: "переименовать",
            path: partial.display().to_string(),
            source,
        })
    })?;
    let _ = std::fs::remove_file(&mark_file);
    Ok(())
}

/// Размер файла, если сервер его сообщает.
async fn content_length(http: &reqwest::Client, url: &Url) -> Option<u64> {
    let response = http.head(url.clone()).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    // Без поддержки Range делить файл нельзя: части приедут с начала.
    let accepts_ranges = response
        .headers()
        .get(reqwest::header::ACCEPT_RANGES)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("bytes"));
    if !accepts_ranges {
        return None;
    }
    // Заголовок, а не `response.content_length()`: тот меряет тело, а у
    // ответа на HEAD тела нет — размер выходил нулевым, файл считался
    // неделимым и качался одним куском без возможности продолжить.
    response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse().ok())
}

/// Качает один кусок. `None` — файл целиком.
async fn part(
    http: &reqwest::Client,
    url: &Url,
    range: Option<(u64, u64)>,
) -> Result<Vec<u8>, String> {
    let mut request = http.get(url.clone());
    if let Some((start, end)) = range {
        request = request.header(reqwest::header::RANGE, format!("bytes={start}-{end}"));
    }
    let response = request.send().await.map_err(|err| err.to_string())?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|err| err.to_string())
}

/// Убирает всё, что осталось от незаконченной загрузки.
///
/// Зовётся при снятии записи из очереди: сами по себе промежуточные файлы
/// молча занимают место, равное самой серии.
pub fn discard(output: &Path) {
    let partial = partial_path(output);
    for suffix in ["", ".video", ".audio", ".state", ".state.tmp", ".variant"] {
        let mut name = partial.as_os_str().to_os_string();
        name.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfinished_download_is_named_apart() {
        assert_eq!(
            partial_path(Path::new("/тут/серия 1.mp4")),
            PathBuf::from("/тут/серия 1.mp4.part")
        );
    }

    #[test]
    fn playlist_is_told_apart_from_a_direct_file() {
        let playlist = |raw: &str| is_playlist(&Url::parse(raw).unwrap());

        assert!(playlist("https://h/a/manifest.m3u8"));
        // У kodik `.mp4` стоит в середине имени, а плейлист опознаётся по `:hls:`.
        assert!(playlist("https://h/a/720.mp4:hls:manifest.m3u8"));
        assert!(
            playlist("https://h/a/720.mp4:hls:seg-1.ts"),
            "сегмент тоже HLS"
        );

        assert!(!playlist("https://h/a/video.mp4"));
        assert!(!playlist("https://cache.libria.fun/a/720.mp4"));
    }

    #[test]
    fn fingerprint_tells_variants_apart() {
        let variant = |quality: u32, source: &str| Variant {
            quality,
            source: source.into(),
        };
        let base = variant(1080, "7/https://k/1").fingerprint("hls", 240);
        assert_eq!(base, variant(1080, "7/https://k/1").fingerprint("hls", 240));
        // Другое качество, другой источник, другой размер, другой способ.
        assert_ne!(base, variant(480, "7/https://k/1").fingerprint("hls", 240));
        assert_ne!(base, variant(1080, "8/https://k/1").fingerprint("hls", 240));
        assert_ne!(base, variant(1080, "7/https://k/1").fingerprint("hls", 241));
        assert_ne!(
            base,
            variant(1080, "7/https://k/1").fingerprint("file", 240)
        );
    }

    #[test]
    fn discard_removes_the_variant_mark_too() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("серия.mp4");
        let partial = partial_path(&output);
        std::fs::write(&partial, b"x").unwrap();
        std::fs::write(mark_path(&partial), b"x").unwrap();
        discard(&output);
        assert!(!partial.exists() && !mark_path(&partial).exists());
    }

    #[test]
    fn direct_download_resumes_from_the_last_whole_chunk() {
        const MB: u64 = 1024 * 1024;
        // Два целых куска и хвост третьего: хвост отбрасывается.
        assert_eq!(resume_point(9 * MB, Some(20 * MB), 4 * MB), (2, 8 * MB));
        assert_eq!(resume_point(8 * MB, Some(20 * MB), 4 * MB), (2, 8 * MB));
        // Меньше куска — продолжать нечего.
        assert_eq!(resume_point(MB, Some(20 * MB), 4 * MB), (0, 0));
        assert_eq!(resume_point(0, Some(20 * MB), 4 * MB), (0, 0));
    }

    #[test]
    fn direct_download_starts_over_when_ranges_are_unknown() {
        const MB: u64 = 1024 * 1024;
        // Сервер без Range или без размера: части приехали бы с начала.
        assert_eq!(resume_point(9 * MB, None, 4 * MB), (0, 0));
        // Файл в один кусок не делится.
        assert_eq!(resume_point(MB, Some(3 * MB), 4 * MB), (0, 0));
        // Недописанное длиннее источника — это не тот файл.
        assert_eq!(resume_point(30 * MB, Some(20 * MB), 4 * MB), (0, 0));
        assert_eq!(resume_point(20 * MB, Some(20 * MB), 4 * MB), (0, 0));
    }

    #[test]
    fn progress_fraction_survives_an_empty_playlist() {
        let nothing = Progress {
            segments_done: 0,
            segments_total: 0,
            bytes: 0,
        };
        assert_eq!(nothing.fraction(), 0.0, "делить на ноль нельзя");

        let half = Progress {
            segments_done: 5,
            segments_total: 10,
            bytes: 0,
        };
        assert_eq!(half.fraction(), 0.5);
    }
}
