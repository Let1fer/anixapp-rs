//! Пересборка скачанного в MP4 без перекодирования.
//!
//! `ffmpeg` не используем (ADR-006): он добавил бы восемьдесят мегабайт на
//! платформу, отдельный установщик бинаря и не работал бы на Android.
//! Пересборка без перекодирования — задача ограниченная: разобрать транспортный
//! поток, снять обёртки Annex-B и ADTS, записать MP4.

pub mod aac;
pub mod h264;
pub mod ts;

use std::io::{BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Тактовая частота меток времени в транспортном потоке.
const TS_CLOCK: u32 = 90_000;

#[derive(Debug, thiserror::Error)]
pub enum RemuxError {
    #[error("не удалось {action} {path}: {source}")]
    Io {
        action: &'static str,
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error(transparent)]
    Demux(#[from] ts::DemuxError),

    #[error(transparent)]
    Video(#[from] h264::H264Error),

    #[error(transparent)]
    Audio(#[from] aac::AacError),

    #[error("не удалось собрать MP4: {0}")]
    Mp4(#[from] mp4::Error),

    #[error("в скачанном не нашлось видео")]
    NoVideo,
}

/// Ошибка ввода-вывода с путём внутри: без пути в логе непонятно, что упало.
fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> RemuxError {
    let path = path.display().to_string();
    move |source| RemuxError::Io {
        action,
        path,
        source,
    }
}

/// Что нужно знать об отсчёте, чтобы потом описать его в MP4.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct SampleMeta {
    len: u32,
    /// Время декодирования в тактах дорожки.
    dts: u64,
    /// Смещение показа относительно декодирования.
    offset: i32,
    is_sync: bool,
}

/// Отсчёты, сложенные в файл рядом с результатом.
///
/// В памяти держать нельзя: серия на двадцать минут — это несколько сотен
/// мегабайт, и это только видео.
struct SampleStore {
    path: PathBuf,
    writer: BufWriter<std::fs::File>,
    samples: Vec<SampleMeta>,
}

impl SampleStore {
    fn create(path: PathBuf) -> Result<Self, RemuxError> {
        let file = std::fs::File::create(&path).map_err(io("создать", &path))?;
        Ok(Self {
            path,
            writer: BufWriter::new(file),
            samples: Vec::new(),
        })
    }

    /// Открывает существующий файл на дозапись — для продолжения прерванного.
    ///
    /// Файл обрезается до суммы сохранённых отсчётов: после точки
    /// сохранения в нём мог остаться хвост несохранённого сегмента
    /// (`push` прошёл, `checkpoint` упал — например, кончилось место).
    /// Дописанный после хвоста сегмент сдвигал бы смещения всех следующих
    /// отсчётов, и готовый MP4 был бы битым с этого места.
    fn append(path: PathBuf, samples: Vec<SampleMeta>) -> Result<Self, RemuxError> {
        let saved: u64 = samples.iter().map(|sample| u64::from(sample.len)).sum();
        let file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .map_err(io("открыть на дозапись", &path))?;
        file.set_len(saved)
            .map_err(io("обрезать до точки сохранения", &path))?;
        Ok(Self {
            path,
            writer: BufWriter::new(file),
            samples,
        })
    }

    fn push(
        &mut self,
        data: &[u8],
        dts: u64,
        offset: i32,
        is_sync: bool,
    ) -> Result<(), RemuxError> {
        self.writer
            .write_all(data)
            .map_err(io("записать", &self.path))?;
        self.samples.push(SampleMeta {
            len: u32::try_from(data.len()).unwrap_or(u32::MAX),
            dts,
            offset,
            is_sync,
        });
        Ok(())
    }

    fn flush(&mut self) -> Result<(), RemuxError> {
        self.writer.flush().map_err(io("сбросить", &self.path))
    }

    /// Готовит файл к чтению.
    fn finish(mut self) -> Result<(std::fs::File, Vec<SampleMeta>, PathBuf), RemuxError> {
        self.writer.flush().map_err(io("сбросить", &self.path))?;
        let file = std::fs::File::open(&self.path).map_err(io("открыть", &self.path))?;
        Ok((file, self.samples, self.path))
    }
}

/// Состояние сборки, записанное на диск.
///
/// Загрузка серии — это сотни мегабайт и минуты времени на медленной линии.
/// Начинать заново из-за закрытого приложения обидно, поэтому после каждого
/// сегмента состояние сохраняется, а файлы отсчётов остаются на месте.
#[derive(Debug, Serialize, Deserialize)]
struct SavedState {
    /// Сколько сегментов уже собрано — с него и продолжаем.
    segments_done: usize,
    /// Сколько байт уже скачано. Без этого продвижение при продолжении
    /// откатывалось бы к нулю у пользователя на глазах.
    #[serde(default)]
    bytes: u64,
    video: Vec<SampleMeta>,
    audio: Vec<SampleMeta>,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    audio_format: Option<aac::AudioFormat>,
    audio_frames: u64,
    origin: Option<u64>,
    /// Отпечаток варианта, под который начата сборка (`fetch::Variant`):
    /// качество, источник, число сегментов. У состояний старше этого поля
    /// его нет — такие не продолжаем (см. `Remuxer::resume`).
    #[serde(default)]
    variant: Option<String>,
}

/// Собирает MP4 из сегментов транспортного потока.
pub struct Remuxer {
    demuxer: ts::Demuxer,
    parameter_sets: h264::ParameterSets,
    audio_format: Option<aac::AudioFormat>,
    video: SampleStore,
    audio: SampleStore,
    /// Первое время декодирования: от него отсчитываются остальные, иначе
    /// дорожка начиналась бы с непонятного сдвига.
    origin: Option<u64>,
    audio_frames: u64,
    /// Отпечаток варианта — уходит в точку сохранения.
    variant: String,
}

impl Remuxer {
    /// Создаёт сборщик. Промежуточные файлы кладутся рядом с результатом,
    /// чтобы переименование в конце осталось в пределах одной файловой системы.
    pub fn new(output: &Path) -> Result<Self, RemuxError> {
        Self::fresh(output, "")
    }

    /// Чистый сборщик под вариант. Прежняя точка сохранения убирается
    /// раньше, чем обнуляются файлы отсчётов: иначе обрыв до первой новой
    /// точки оставил бы старое состояние рядом с новыми отсчётами, и
    /// возврат к прежнему качеству «продолжил» бы чужой поток.
    fn fresh(output: &Path, variant: &str) -> Result<Self, RemuxError> {
        let _ = std::fs::remove_file(with_suffix(output, "state"));
        Ok(Self {
            variant: variant.to_owned(),
            demuxer: ts::Demuxer::new(),
            parameter_sets: h264::ParameterSets::default(),
            audio_format: None,
            video: SampleStore::create(with_suffix(output, "video"))?,
            audio: SampleStore::create(with_suffix(output, "audio"))?,
            origin: None,
            audio_frames: 0,
        })
    }

    /// Продолжает прерванную сборку, если её состояние сохранилось.
    ///
    /// Возвращает сборщик и число уже собранных сегментов. Если продолжить
    /// не получается — начинает заново: потерять сохранённое состояние не
    /// страшно, страшно отдать пользователю битый файл.
    ///
    /// `variant` — отпечаток того, что качается сейчас. Состояние, начатое
    /// под другой отпечаток (другое качество, другой источник, другой
    /// плейлист), не продолжается: таблицы отсчётов и SPS от одного потока
    /// поверх сегментов другого дают битый MP4, который выглядит готовым.
    /// Состояние без отпечатка (записано до его появления) считается
    /// несовпавшим: под какое качество оно начато, узнать неоткуда, а цена
    /// ошибки — битый файл против одной перекачанной части серии.
    pub fn resume(output: &Path, variant: &str) -> Result<(Self, usize, u64), RemuxError> {
        let state_path = with_suffix(output, "state");
        let restored = std::fs::read_to_string(&state_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<SavedState>(&raw).ok())
            .filter(|state| state.segments_done > 0)
            .filter(|state| state.variant.as_deref() == Some(variant));

        let Some(state) = restored else {
            return Ok((Self::fresh(output, variant)?, 0, 0));
        };

        let video = SampleStore::append(with_suffix(output, "video"), state.video);
        let audio = SampleStore::append(with_suffix(output, "audio"), state.audio);
        let (Ok(video), Ok(audio)) = (video, audio) else {
            // Файлы отсчётов пропали, а состояние осталось — начинаем заново.
            return Ok((Self::fresh(output, variant)?, 0, 0));
        };

        Ok((
            Self {
                // Демультиплексор не восстанавливаем: сегменты HLS
                // самодостаточны, и разбор начинается с чистого листа.
                demuxer: ts::Demuxer::new(),
                parameter_sets: h264::ParameterSets {
                    sps: state.sps,
                    pps: state.pps,
                },
                audio_format: state.audio_format,
                video,
                audio,
                origin: state.origin,
                audio_frames: state.audio_frames,
                variant: variant.to_owned(),
            },
            state.segments_done,
            state.bytes,
        ))
    }

    /// Сохраняет состояние, чтобы прерванную сборку можно было продолжить.
    ///
    /// Зовётся раз в несколько сегментов (`fetch::CHECKPOINT_EVERY`). Файлы
    /// отсчётов при этом сбрасываются на диск: без этого сохранённые длины
    /// не совпали бы с содержимым.
    pub fn checkpoint(
        &mut self,
        output: &Path,
        segments_done: usize,
        bytes: u64,
    ) -> Result<(), RemuxError> {
        self.video.flush()?;
        self.audio.flush()?;

        let state = SavedState {
            segments_done,
            bytes,
            video: self.video.samples.clone(),
            audio: self.audio.samples.clone(),
            sps: self.parameter_sets.sps.clone(),
            pps: self.parameter_sets.pps.clone(),
            audio_format: self.audio_format,
            audio_frames: self.audio_frames,
            origin: self.origin,
            variant: Some(self.variant.clone()),
        };
        let path = with_suffix(output, "state");
        let json = serde_json::to_string(&state).expect("состояние всегда сериализуется");
        // Через временный файл: оборванная запись оставила бы обрезанный
        // JSON, и продолжение начиналось бы заново.
        let temporary = with_suffix(output, "state.tmp");
        std::fs::write(&temporary, json).map_err(io("записать", &temporary))?;
        std::fs::rename(&temporary, &path).map_err(io("переименовать", &path))
    }

    /// Добавляет очередной сегмент.
    ///
    /// Сегмент закрывается целиком: накопленные PES выталкиваются в конце
    /// сегмента, а не началом следующего. Сегменты HLS самодостаточны —
    /// каждый начинает свои PES заново, — а точка сохранения не помнит
    /// содержимого демультиплексора: висящий PES при продолжении пропадал,
    /// и файл после обрыва выходил на кадр-другой короче (тест
    /// `resume_after_stale_checkpoint_matches_clean_build`).
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), RemuxError> {
        let mut units = self.demuxer.push(bytes)?;
        units.extend(self.demuxer.finish());
        self.consume(units)
    }

    fn consume(&mut self, units: Vec<ts::Access>) -> Result<(), RemuxError> {
        for unit in units {
            match unit.kind {
                ts::StreamKind::H264 => {
                    let Some(dts) = unit.dts else { continue };
                    let origin = *self.origin.get_or_insert(dts);
                    let frame = h264::convert(&unit.data, &mut self.parameter_sets);
                    if frame.data.is_empty() {
                        // Единица из одних наборов параметров — отсчёта не даёт.
                        continue;
                    }
                    let offset = unit.pts.map(|pts| pts as i64 - dts as i64).unwrap_or(0);
                    self.video.push(
                        &frame.data,
                        dts.saturating_sub(origin),
                        i32::try_from(offset).unwrap_or(0),
                        frame.is_keyframe,
                    )?;
                }
                ts::StreamKind::Aac => {
                    let Ok((format, frames)) = aac::parse(&unit.data) else {
                        continue;
                    };
                    self.audio_format.get_or_insert(format);
                    for frame in frames {
                        // Время считаем по номеру кадра, а не по метке PES:
                        // в кадре ровно 1024 отсчёта, и так дорожка не уплывает.
                        let dts = self.audio_frames * u64::from(aac::SAMPLES_PER_FRAME);
                        self.audio.push(&frame.data, dts, 0, true)?;
                        self.audio_frames += 1;
                    }
                }
            }
        }
        Ok(())
    }

    /// Дописывает MP4 и убирает промежуточные файлы.
    pub fn finish(mut self, output: &Path) -> Result<(), RemuxError> {
        let tail = self.demuxer.finish();
        self.consume(tail)?;

        // Разбираем себя целиком: дальше нужны и файлы отсчётов, и параметры,
        // а частичный перенос из `self` компилятор не пропустит.
        let Self {
            parameter_sets,
            audio_format,
            video,
            audio,
            ..
        } = self;

        let (video_file, video_samples, video_path) = video.finish()?;
        let (audio_file, audio_samples, audio_path) = audio.finish()?;

        // Промежуточные файлы убираем в любом случае: оставленные, они молча
        // съедают место, равное самой серии.
        let state_path = with_suffix(output, "state");
        let cleanup = || {
            let _ = std::fs::remove_file(&video_path);
            let _ = std::fs::remove_file(&audio_path);
            let _ = std::fs::remove_file(&state_path);
        };

        let result = (|| {
            let track = parameter_sets.track()?;
            if video_samples.is_empty() {
                return Err(RemuxError::NoVideo);
            }
            let mut video_file = video_file;
            let mut audio_file = audio_file;
            write_mp4(
                output,
                audio_format,
                track,
                (&mut video_file, &video_samples),
                (&mut audio_file, &audio_samples),
            )
        })();

        cleanup();
        result
    }
}

/// Записывает MP4 из подготовленных дорожек.
fn write_mp4(
    output: &Path,
    audio_format: Option<aac::AudioFormat>,
    video_track: (u16, u16, Vec<u8>, Vec<u8>),
    video: (&mut std::fs::File, &[SampleMeta]),
    audio: (&mut std::fs::File, &[SampleMeta]),
) -> Result<(), RemuxError> {
    {
        let file = std::fs::File::create(output).map_err(io("создать", output))?;
        let config = mp4::Mp4Config {
            major_brand: str::parse("isom").expect("константа"),
            minor_version: 512,
            compatible_brands: vec![
                str::parse("isom").expect("константа"),
                str::parse("iso2").expect("константа"),
                str::parse("avc1").expect("константа"),
                str::parse("mp41").expect("константа"),
            ],
            // Шкала фильма совпадает с видеодорожкой намеренно. При обычной
            // 1000 длительность каждого отсчёта пересчитывается с усечением:
            // 3750 тактов при 24 кадрах в секунду дают 41 мс вместо 41.67, и
            // на серии в двадцать минут это накапливается в двадцать секунд
            // занижения. При равных шкалах пересчёт точный.
            timescale: TS_CLOCK,
        };
        let mut writer = mp4::Mp4Writer::write_start(BufWriter::new(file), &config)?;

        let (width, height, sps, pps) = video_track;
        writer.add_track(&mp4::TrackConfig {
            track_type: mp4::TrackType::Video,
            timescale: TS_CLOCK,
            language: "und".into(),
            media_conf: mp4::MediaConfig::AvcConfig(mp4::AvcConfig {
                width,
                height,
                seq_param_set: sps,
                pic_param_set: pps,
            }),
        })?;

        let audio_timescale = match audio_format {
            Some(format) if !audio.1.is_empty() => {
                let rate = format.sample_rate()?;
                writer.add_track(&mp4::TrackConfig {
                    track_type: mp4::TrackType::Audio,
                    timescale: rate,
                    language: "und".into(),
                    media_conf: mp4::MediaConfig::AacConfig(mp4::AacConfig {
                        bitrate: 0,
                        profile: mp4::AudioObjectType::try_from(format.object_type)?,
                        freq_index: mp4::SampleFreqIndex::try_from(format.freq_index)?,
                        chan_conf: mp4::ChannelConfig::try_from(format.channels)?,
                    }),
                })?;
                Some(rate)
            }
            // Звука может не быть вовсе — видео от этого не портится.
            _ => None,
        };

        write_track(&mut writer, 1, video.0, video.1)?;
        if audio_timescale.is_some() {
            write_track(&mut writer, 2, audio.0, audio.1)?;
        }

        writer.write_end()?;
        Ok(())
    }
}

/// Переносит отсчёты одной дорожки из промежуточного файла в MP4.
fn write_track<W: Write + Seek>(
    writer: &mut mp4::Mp4Writer<W>,
    track_id: u32,
    source: &mut std::fs::File,
    samples: &[SampleMeta],
) -> Result<(), RemuxError> {
    let path = Path::new("промежуточный файл");
    for (index, meta) in samples.iter().enumerate() {
        let mut bytes = vec![0u8; meta.len as usize];
        source
            .read_exact(&mut bytes)
            .map_err(io("прочитать", path))?;

        // Длительность отсчёта — расстояние до следующего. Последнему берём
        // предыдущую: иначе он получил бы нулевую и плеер обрезал бы конец.
        let duration = samples
            .get(index + 1)
            .map(|next| next.dts.saturating_sub(meta.dts))
            .or_else(|| {
                samples
                    .get(index.checked_sub(1)?)
                    .map(|prev| meta.dts.saturating_sub(prev.dts))
            })
            .unwrap_or(0);

        writer.write_sample(
            track_id,
            &mp4::Mp4Sample {
                start_time: meta.dts,
                duration: u32::try_from(duration).unwrap_or(0),
                rendering_offset: meta.offset,
                is_sync: meta.is_sync,
                bytes: bytes.into(),
            },
        )?;
    }
    Ok(())
}

/// `серия.mp4` → `серия.mp4.video`.
fn with_suffix(output: &Path, suffix: &str) -> PathBuf {
    let mut name = output.as_os_str().to_os_string();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    /// Сегменты фикстуры самопроверки — настоящий H.264 + AAC в TS.
    fn fixture_segments() -> Vec<Vec<u8>> {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/fixtures/hls/360");
        (0..8)
            .map(|index| {
                std::fs::read(dir.join(format!("seg{index:02}.ts"))).expect("сегмент фикстуры")
            })
            .collect()
    }

    /// Обрыв после редкой точки сохранения: в файлах отсчётов лежат
    /// сегменты, которых точка не помнит. Продолжение обязано их отрезать и
    /// собрать тот же файл, что и сборка без обрыва, — байт в байт.
    #[test]
    fn resume_after_stale_checkpoint_matches_clean_build() {
        const TAKE: usize = 5;
        let segments = fixture_segments();
        let dir = tempfile::tempdir().unwrap();

        let clean = dir.path().join("clean.mp4");
        let mut remuxer = Remuxer::new(&clean).unwrap();
        for segment in &segments {
            remuxer.push(segment).unwrap();
        }
        remuxer.finish(&clean).unwrap();

        let broken = dir.path().join("broken.mp4");
        let mut remuxer = Remuxer::new(&broken).unwrap();
        for (index, segment) in segments.iter().enumerate().take(TAKE) {
            remuxer.push(segment).unwrap();
            if index == 1 {
                remuxer.checkpoint(&broken, 2, 0).unwrap();
            }
        }
        // «Падение»: сброшенные на диск, но не сохранённые сегменты 2–4.
        remuxer.video.flush().unwrap();
        remuxer.audio.flush().unwrap();
        drop(remuxer);

        let (mut remuxer, done, _) = Remuxer::resume(&broken, "").unwrap();
        assert_eq!(done, 2, "продолжаем с точки сохранения");
        for segment in &segments[done..] {
            remuxer.push(segment).unwrap();
        }
        remuxer.finish(&broken).unwrap();

        let (a, b) = (
            std::fs::read(&clean).unwrap(),
            std::fs::read(&broken).unwrap(),
        );
        assert_eq!(a.len(), b.len(), "размер совпадает");
        assert!(a == b, "файл после продолжения совпадает с чистой сборкой");
    }

    /// Хвост, начатый под одно качество, не продолжается под другим: сборка
    /// идёт с нуля и даёт тот же файл, что чистая.
    #[test]
    fn checkpoint_of_another_variant_is_not_resumed() {
        let segments = fixture_segments();
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("серия.mp4");

        let (mut remuxer, done, _) = Remuxer::resume(&output, "1080").unwrap();
        assert_eq!(done, 0);
        for segment in &segments[..4] {
            remuxer.push(segment).unwrap();
        }
        remuxer.checkpoint(&output, 4, 1000).unwrap();
        drop(remuxer);

        // Тот же вариант — продолжается.
        let (remuxer, done, bytes) = Remuxer::resume(&output, "1080").unwrap();
        assert_eq!((done, bytes), (4, 1000));
        drop(remuxer);

        // Другой — с нуля, и прежней точки больше нет: обрыв до первой
        // новой не должен вернуть её к жизни.
        let (mut remuxer, done, bytes) = Remuxer::resume(&output, "480").unwrap();
        assert_eq!((done, bytes), (0, 0), "чужой хвост продолжать нельзя");
        assert!(!with_suffix(&output, "state").exists());
        for segment in &segments {
            remuxer.push(segment).unwrap();
        }
        remuxer.finish(&output).unwrap();

        let clean = dir.path().join("clean.mp4");
        let mut remuxer = Remuxer::new(&clean).unwrap();
        for segment in &segments {
            remuxer.push(segment).unwrap();
        }
        remuxer.finish(&clean).unwrap();
        assert!(std::fs::read(&clean).unwrap() == std::fs::read(&output).unwrap());
    }

    /// Точка сохранения, записанная до появления отпечатка, не
    /// продолжается ни под каким вариантом.
    #[test]
    fn checkpoint_without_a_variant_is_not_resumed() {
        let segments = fixture_segments();
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("серия.mp4");
        let mut remuxer = Remuxer::new(&output).unwrap();
        for segment in &segments[..2] {
            remuxer.push(segment).unwrap();
        }
        remuxer.checkpoint(&output, 2, 0).unwrap();
        drop(remuxer);

        // Убираем поле — так выглядит состояние прежней версии.
        let state_path = with_suffix(&output, "state");
        let mut state: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&state_path).unwrap()).unwrap();
        state.as_object_mut().unwrap().remove("variant");
        std::fs::write(&state_path, state.to_string()).unwrap();

        let (_, done, _) = Remuxer::resume(&output, "").unwrap();
        assert_eq!(done, 0);
    }

    use super::*;

    #[test]
    fn intermediate_files_sit_next_to_the_result() {
        // Переименование в конце должно оставаться на одной файловой системе.
        let output = Path::new("/tmp/серия.mp4");
        assert_eq!(
            with_suffix(output, "video"),
            PathBuf::from("/tmp/серия.mp4.video")
        );
    }

    #[test]
    fn empty_input_reports_missing_video() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out.mp4");
        let remuxer = Remuxer::new(&output).unwrap();
        assert!(matches!(
            remuxer.finish(&output),
            // Без SPS дорожку описать нечем — это и сообщается.
            Err(RemuxError::Video(h264::H264Error::NoSps))
        ));
    }

    #[test]
    fn intermediate_files_are_removed_even_on_failure() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out.mp4");
        let remuxer = Remuxer::new(&output).unwrap();
        assert!(with_suffix(&output, "video").exists(), "файл создан");

        let _ = remuxer.finish(&output);
        assert!(
            !with_suffix(&output, "video").exists(),
            "промежуточный файл остался и молча занимает место"
        );
        assert!(!with_suffix(&output, "audio").exists());
    }
}
