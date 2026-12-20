//! H.264: перевод из Annex-B в формат MP4 и разбор SPS.
//!
//! В транспортном потоке кадры лежат в Annex-B: единицы NAL разделены
//! стартовыми кодами `00 00 01`. В MP4 они хранятся иначе — каждой единице
//! предшествует её длина, а наборы параметров (SPS и PPS) уезжают в описание
//! дорожки `avcC`, а не в поток.
//!
//! Размеры кадра приходится вынимать из SPS: в транспортном потоке их больше
//! нигде нет, а дорожке MP4 они нужны. Разбором занимается `h264-reader` —
//! свой был написан и выброшен: полторы сотни строк следования спецификации,
//! где ошибка молча даёт неверный размер кадра, а у библиотеки реализация
//! полная и обкатанная.

/// Тип единицы NAL, младшие пять бит первого байта.
mod nal {
    pub const NON_IDR: u8 = 1;
    pub const IDR: u8 = 5;
    pub const SPS: u8 = 7;
    pub const PPS: u8 = 8;
    /// Разделитель единиц доступа — в MP4 не нужен.
    pub const AUD: u8 = 9;
}

#[derive(Debug, thiserror::Error)]
pub enum H264Error {
    #[error("в потоке не нашлось SPS — описать дорожку нечем")]
    NoSps,
    #[error("в потоке не нашлось PPS — описать дорожку нечем")]
    NoPps,
    #[error("SPS не разбирается: {0}")]
    BadSps(String),
    #[error("в SPS нет размеров кадра: {0}")]
    NoDimensions(String),
}

/// Разрезает Annex-B на единицы NAL.
///
/// Стартовый код бывает трёх- и четырёхбайтным, причём в одном потоке
/// одновременно, поэтому ищем `00 00 01` и уже потом отбрасываем ведущий ноль.
pub fn split_nal_units(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }

    let mut units = Vec::with_capacity(starts.len());
    for (index, start) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .map(|next| {
                // Отрезаем стартовый код следующей единицы вместе с ведущим
                // нулём четырёхбайтного варианта.
                let mut end = next - 3;
                if end > *start && data[end - 1] == 0 {
                    end -= 1;
                }
                end
            })
            .unwrap_or(data.len());
        if end > *start {
            units.push(&data[*start..end]);
        }
    }
    units
}

/// Тип единицы NAL.
pub fn nal_type(unit: &[u8]) -> Option<u8> {
    unit.first().map(|byte| byte & 0x1F)
}

/// Кадр в том виде, в котором его принимает MP4.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Единицы NAL с четырёхбайтным префиксом длины.
    pub data: Vec<u8>,
    /// Опорный кадр: с него можно начинать декодирование.
    pub is_keyframe: bool,
}

/// Наборы параметров, нужные для описания дорожки.
#[derive(Debug, Clone, Default)]
pub struct ParameterSets {
    pub sps: Option<Vec<u8>>,
    pub pps: Option<Vec<u8>>,
}

impl ParameterSets {
    /// Собирает описание дорожки: размеры кадра и сами наборы.
    pub fn track(&self) -> Result<(u16, u16, Vec<u8>, Vec<u8>), H264Error> {
        let sps = self.sps.as_ref().ok_or(H264Error::NoSps)?;
        let pps = self.pps.as_ref().ok_or(H264Error::NoPps)?;
        let size = frame_size(sps)?;
        Ok((size.0, size.1, sps.clone(), pps.clone()))
    }
}

/// Переводит единицу доступа из Annex-B в формат MP4.
///
/// Наборы параметров попутно запоминаются: в потоке они повторяются перед
/// каждым опорным кадром, а дорожке нужны один раз.
pub fn convert(access: &[u8], sets: &mut ParameterSets) -> Frame {
    let mut data = Vec::with_capacity(access.len());
    let mut is_keyframe = false;

    for unit in split_nal_units(access) {
        match nal_type(unit) {
            Some(nal::SPS) => {
                sets.sps.get_or_insert_with(|| unit.to_vec());
                continue;
            }
            Some(nal::PPS) => {
                sets.pps.get_or_insert_with(|| unit.to_vec());
                continue;
            }
            // Разделитель в MP4 бессмыслен и только занимает место.
            Some(nal::AUD) => continue,
            Some(nal::IDR) => is_keyframe = true,
            Some(nal::NON_IDR) | Some(_) | None => {}
        }
        data.extend_from_slice(&u32::try_from(unit.len()).unwrap_or(u32::MAX).to_be_bytes());
        data.extend_from_slice(unit);
    }

    Frame { data, is_keyframe }
}

/// Достаёт размеры кадра из SPS.
///
/// Разбором занимается `h264-reader`. Свой был написан и выброшен: полторы
/// сотни строк следования спецификации, где ошибка молча даёт неверный размер
/// кадра и битый файл, а у библиотеки реализация полная и обкатанная.
pub fn frame_size(sps: &[u8]) -> Result<(u16, u16), H264Error> {
    use h264_reader::nal::{Nal, RefNal, sps::SeqParameterSet};

    // Единица уже без стартового кода, поэтому она «полная».
    let nal = RefNal::new(sps, &[], true);
    let parsed = SeqParameterSet::from_bits(nal.rbsp_bits())
        .map_err(|err| H264Error::BadSps(format!("{err:?}")))?;
    let (width, height) = parsed
        .pixel_dimensions()
        .map_err(|err| H264Error::NoDimensions(format!("{err:?}")))?;

    Ok((
        u16::try_from(width).unwrap_or(u16::MAX),
        u16::try_from(height).unwrap_or(u16::MAX),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Настоящий SPS из сегмента kodik. Профиль High (0x64), уровень 4.1.
    const REAL_SPS: &[u8] = &[
        0x67, 0x64, 0x00, 0x29, 0xAC, 0xD9, 0x40, 0x50, 0x05, 0xBB, 0x01, 0x10, 0x00, 0x00, 0x3E,
        0x90, 0x00, 0x0B, 0xB8, 0x00, 0xF1, 0x83, 0x19, 0x60,
    ];

    /// Настоящий PPS из того же сегмента.
    const REAL_PPS: &[u8] = &[0x68, 0xEA, 0xE1, 0x72, 0xC8, 0xB0];

    #[test]
    fn splits_three_and_four_byte_start_codes() {
        // Первая единица за четырёхбайтным кодом, вторая за трёхбайтным.
        let stream = [0, 0, 0, 1, 0x09, 0xF0, 0, 0, 1, 0x67, 0xAA];
        let units = split_nal_units(&stream);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0], &[0x09, 0xF0]);
        assert_eq!(units[1], &[0x67, 0xAA]);
    }

    #[test]
    fn nal_type_reads_low_five_bits() {
        assert_eq!(nal_type(&[0x67]), Some(7), "0x67 — это SPS");
        assert_eq!(nal_type(&[0x65]), Some(5), "0x65 — опорный кадр");
        assert_eq!(nal_type(&[]), None);
    }

    #[test]
    fn real_sps_yields_the_declared_resolution() {
        // Ссылка была на 720p, но сегмент отдан в 1280×720 —
        // проверяем именно то, что записано в SPS.
        let (width, height) = frame_size(REAL_SPS).unwrap();
        println!("SPS сообщает {width}×{height}");
        assert_eq!((width, height), (1280, 720));
    }

    #[test]
    fn real_parameter_sets_describe_a_track() {
        let sets = ParameterSets {
            sps: Some(REAL_SPS.to_vec()),
            pps: Some(REAL_PPS.to_vec()),
        };
        let (width, height, sps, pps) = sets.track().expect("описание дорожки");
        assert_eq!((width, height), (1280, 720));
        assert_eq!(sps, REAL_SPS);
        assert_eq!(pps, REAL_PPS);
    }

    #[test]
    fn truncated_sps_is_reported_not_guessed() {
        // Обрезанный SPS не должен молча давать какой-нибудь размер.
        let err = frame_size(&[0x67, 0x64]).unwrap_err();
        assert!(
            matches!(err, H264Error::BadSps(_) | H264Error::NoDimensions(_)),
            "получено {err:?}"
        );
    }

    #[test]
    fn convert_moves_parameter_sets_aside_and_prefixes_lengths() {
        // Разделитель, SPS, PPS и опорный кадр — типичный набор перед IDR.
        let stream = [
            0, 0, 0, 1, 0x09, 0xF0, // AUD
            0, 0, 0, 1, 0x67, 0x42, 0x00, // SPS
            0, 0, 0, 1, 0x68, 0xCE, // PPS
            0, 0, 0, 1, 0x65, 0xAA, 0xBB, // IDR
        ];
        let mut sets = ParameterSets::default();
        let frame = convert(&stream, &mut sets);

        assert!(frame.is_keyframe);
        assert_eq!(sets.sps.as_deref(), Some(&[0x67, 0x42, 0x00][..]));
        assert_eq!(sets.pps.as_deref(), Some(&[0x68, 0xCE][..]));
        // В кадре остался только сам IDR, с префиксом длины.
        assert_eq!(frame.data, vec![0, 0, 0, 3, 0x65, 0xAA, 0xBB]);
    }

    #[test]
    fn track_description_needs_both_parameter_sets() {
        let only_sps = ParameterSets {
            sps: Some(REAL_SPS.to_vec()),
            pps: None,
        };
        assert!(matches!(only_sps.track(), Err(H264Error::NoPps)));
        assert!(matches!(
            ParameterSets::default().track(),
            Err(H264Error::NoSps)
        ));
    }
}
