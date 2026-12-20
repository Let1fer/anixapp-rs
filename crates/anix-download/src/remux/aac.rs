//! AAC: разбор обёртки ADTS.
//!
//! В транспортном потоке звук идёт кадрами ADTS — у каждого свой заголовок
//! на семь или девять байт. В MP4 заголовки не нужны: параметры описываются
//! один раз в дорожке, а в поток идут только полезные данные.

/// Заголовок ADTS без контрольной суммы.
const HEADER_SHORT: usize = 7;
/// Заголовок с контрольной суммой.
const HEADER_WITH_CRC: usize = 9;
/// Отсчётов в одном кадре AAC — величина фиксированная.
pub const SAMPLES_PER_FRAME: u32 = 1024;

#[derive(Debug, thiserror::Error)]
pub enum AacError {
    #[error("в звуковом потоке не нашлось ни одного кадра ADTS")]
    NoFrames,
    #[error("неизвестная частота дискретизации: индекс {0}")]
    UnknownSampleRate(u8),
    #[error("неизвестная конфигурация каналов: {0}")]
    UnknownChannels(u8),
}

/// Параметры звука, взятые из заголовка ADTS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioFormat {
    /// Тип объекта AAC: 2 — Low Complexity, самый частый.
    pub object_type: u8,
    /// Индекс частоты дискретизации по таблице стандарта.
    pub freq_index: u8,
    pub channels: u8,
}

impl AudioFormat {
    /// Частота в герцах.
    pub fn sample_rate(&self) -> Result<u32, AacError> {
        const RATES: [u32; 13] = [
            96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025,
            8_000, 7_350,
        ];
        RATES
            .get(usize::from(self.freq_index))
            .copied()
            .ok_or(AacError::UnknownSampleRate(self.freq_index))
    }
}

/// Один кадр без заголовка.
#[derive(Debug, Clone)]
pub struct Frame {
    pub data: Vec<u8>,
}

/// Разбирает поток кадров ADTS.
///
/// Формат в кадрах одинаков, поэтому возвращается один на всю единицу доступа:
/// смена частоты или числа каналов посреди серии не встречается.
pub fn parse(payload: &[u8]) -> Result<(AudioFormat, Vec<Frame>), AacError> {
    let mut frames = Vec::new();
    let mut format = None;
    let mut offset = 0;

    while offset + HEADER_SHORT <= payload.len() {
        let header = &payload[offset..];
        // Синхрослово: двенадцать единиц.
        if header[0] != 0xFF || header[1] & 0xF0 != 0xF0 {
            // Рассинхронизация — ищем следующее синхрослово, а не сдаёмся.
            offset += 1;
            continue;
        }

        let protection_absent = header[1] & 0x01 != 0;
        let header_len = if protection_absent {
            HEADER_SHORT
        } else {
            HEADER_WITH_CRC
        };

        let frame_len = ((usize::from(header[3]) & 0x03) << 11)
            | (usize::from(header[4]) << 3)
            | (usize::from(header[5]) >> 5);
        if frame_len <= header_len || offset + frame_len > payload.len() {
            break;
        }

        format.get_or_insert(AudioFormat {
            // В заголовке лежит тип объекта минус один.
            object_type: ((header[2] >> 6) & 0x03) + 1,
            freq_index: (header[2] >> 2) & 0x0F,
            channels: ((header[2] & 0x01) << 2) | ((header[3] >> 6) & 0x03),
        });

        frames.push(Frame {
            data: payload[offset + header_len..offset + frame_len].to_vec(),
        });
        offset += frame_len;
    }

    match format {
        Some(format) if !frames.is_empty() => Ok((format, frames)),
        _ => Err(AacError::NoFrames),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Начало настоящего звукового кадра из сегмента kodik.
    /// `FF F1` — синхрослово MPEG-4 без контрольной суммы.
    const REAL_HEADER: [u8; 7] = [0xFF, 0xF1, 0x4C, 0x80, 0x1E, 0xFF, 0xFC];

    /// Собирает кадр с заданной длиной и телом.
    fn frame(body: &[u8]) -> Vec<u8> {
        let total = HEADER_SHORT + body.len();
        let mut out = REAL_HEADER.to_vec();
        out[3] = (out[3] & 0xFC) | ((total >> 11) & 0x03) as u8;
        out[4] = ((total >> 3) & 0xFF) as u8;
        out[5] = (out[5] & 0x1F) | (((total & 0x07) << 5) as u8);
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn real_header_describes_stereo_at_48_khz() {
        let payload = frame(&[0xAA; 240]);
        let (format, frames) = parse(&payload).unwrap();

        assert_eq!(format.object_type, 2, "AAC Low Complexity");
        assert_eq!(format.freq_index, 3);
        assert_eq!(format.sample_rate().unwrap(), 48_000);
        assert_eq!(format.channels, 2, "стерео");
        assert_eq!(frames.len(), 1);
        // Заголовок отброшен, тело осталось целиком.
        assert_eq!(frames[0].data.len(), 240);
    }

    #[test]
    fn several_frames_are_split_by_declared_length() {
        let mut payload = frame(&[0x11; 100]);
        payload.extend(frame(&[0x22; 50]));
        let (_, frames) = parse(&payload).unwrap();

        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].data.len(), 100);
        assert_eq!(frames[1].data.len(), 50);
        assert!(frames[1].data.iter().all(|b| *b == 0x22));
    }

    #[test]
    fn garbage_before_the_first_frame_is_skipped() {
        // Единица доступа может начаться не с синхрослова.
        let mut payload = vec![0x00, 0x13, 0x37];
        payload.extend(frame(&[0x33; 80]));
        let (_, frames) = parse(&payload).unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].data.len(), 80);
    }

    #[test]
    fn truncated_last_frame_is_dropped_not_guessed() {
        // Кадр заявляет длину больше остатка — брать нечего.
        let mut payload = frame(&[0x44; 100]);
        let full = payload.len();
        payload.extend(frame(&[0x55; 100]));
        payload.truncate(full + 20);

        let (_, frames) = parse(&payload).unwrap();
        assert_eq!(frames.len(), 1, "оборванный кадр не должен попадать в MP4");
    }

    #[test]
    fn stream_without_frames_is_an_error() {
        assert!(matches!(parse(&[0x00; 64]), Err(AacError::NoFrames)));
        assert!(matches!(parse(&[]), Err(AacError::NoFrames)));
    }

    #[test]
    fn unknown_sample_rate_index_is_reported() {
        let format = AudioFormat {
            object_type: 2,
            freq_index: 15,
            channels: 2,
        };
        assert!(matches!(
            format.sample_rate(),
            Err(AacError::UnknownSampleRate(15))
        ));
    }
}
