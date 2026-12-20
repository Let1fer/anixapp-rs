//! Демультиплексор MPEG-TS.
//!
//! Сегменты HLS у kodik — это классический транспортный поток: пакеты по
//! 188 байт, таблица PAT указывает на PMT, PMT перечисляет элементарные потоки.
//!
//! Написан свой, а не взята библиотека: `mpeg2ts` 0.6 считает ошибкой
//! продолжение PES без начала, а сегмент HLS ровно так и начинается, когда
//! склейка идёт не с первой серии. Плюс здесь нужен точный контроль над PES
//! нулевой длины, которым видео пользуется постоянно.

use std::collections::BTreeMap;

/// Размер пакета транспортного потока.
const PACKET: usize = 188;
/// Синхробайт в начале каждого пакета.
const SYNC: u8 = 0x47;
/// PID таблицы PAT.
const PID_PAT: u16 = 0x0000;
/// PID пакетов-заполнителей, их пропускаем.
const PID_NULL: u16 = 0x1FFF;

/// Тип элементарного потока, взятый из PMT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    /// H.264, `stream_type` 0x1B.
    H264,
    /// AAC в обёртке ADTS, `stream_type` 0x0F.
    Aac,
}

impl StreamKind {
    fn from_stream_type(value: u8) -> Option<Self> {
        match value {
            0x1B => Some(Self::H264),
            0x0F => Some(Self::Aac),
            _ => None,
        }
    }
}

/// Одна единица доступа: собранная полезная нагрузка PES.
#[derive(Debug, Clone)]
pub struct Access {
    pub kind: StreamKind,
    /// Время показа в тактах 90 кГц.
    pub pts: Option<u64>,
    /// Время декодирования; у звука совпадает с `pts`.
    pub dts: Option<u64>,
    pub data: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum DemuxError {
    #[error("поток не похож на MPEG-TS: нет синхробайта")]
    NotTransportStream,
    #[error("в потоке нет ни видео, ни звука")]
    NoStreams,
}

/// Незавершённая единица доступа.
struct Partial {
    kind: StreamKind,
    pts: Option<u64>,
    dts: Option<u64>,
    data: Vec<u8>,
}

/// Разбирает поток на единицы доступа.
#[derive(Default)]
pub struct Demuxer {
    /// PID, на котором лежит PMT. Берётся из PAT.
    pmt_pid: Option<u16>,
    /// Элементарные потоки: PID → тип.
    streams: BTreeMap<u16, StreamKind>,
    /// Накопленные PES по PID.
    partial: BTreeMap<u16, Partial>,
    /// Хвост, не собравшийся в целый пакет.
    tail: Vec<u8>,
}

impl Demuxer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Скармливает очередной кусок и забирает готовые единицы доступа.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Access>, DemuxError> {
        self.tail.extend_from_slice(bytes);
        let mut out = Vec::new();

        let mut offset = 0;
        while offset + PACKET <= self.tail.len() {
            let packet = &self.tail[offset..offset + PACKET];
            if packet[0] != SYNC {
                // Рассинхронизация: ищем следующий синхробайт, а не бросаем всё.
                match self.tail[offset + 1..].iter().position(|b| *b == SYNC) {
                    Some(shift) => {
                        offset += 1 + shift;
                        continue;
                    }
                    None => break,
                }
            }
            // Копия на стеке, а не `to_vec`: разбор берёт `&mut self`, а
            // пакетов в сегменте под четырнадцать тысяч — выделять память
            // на каждый незачем.
            let mut packet = [0u8; PACKET];
            packet.copy_from_slice(&self.tail[offset..offset + PACKET]);
            if let Some(access) = self.packet(&packet) {
                out.push(access);
            }
            offset += PACKET;
        }
        self.tail.drain(..offset);
        Ok(out)
    }

    /// Закрывает накопленные PES: последняя единица доступа в сегменте
    /// не имеет следующей, которая её бы вытолкнула.
    pub fn finish(&mut self) -> Vec<Access> {
        let pids: Vec<u16> = self.partial.keys().copied().collect();
        pids.into_iter().filter_map(|pid| self.flush(pid)).collect()
    }

    /// Нашлись ли элементарные потоки.
    pub fn has_streams(&self) -> bool {
        !self.streams.is_empty()
    }

    fn packet(&mut self, packet: &[u8]) -> Option<Access> {
        let pid = (u16::from(packet[1] & 0x1F) << 8) | u16::from(packet[2]);
        if pid == PID_NULL {
            return None;
        }
        let pusi = packet[1] & 0x40 != 0;
        let control = (packet[3] >> 4) & 0x03;
        if control & 0x01 == 0 {
            // Только поле адаптации, полезной нагрузки нет.
            return None;
        }

        let mut start = 4;
        if control & 0x02 != 0 {
            let length = usize::from(packet[4]);
            start += 1 + length;
            if start >= PACKET {
                return None;
            }
        }
        let payload = &packet[start..];

        if pid == PID_PAT {
            if pusi {
                self.parse_pat(payload);
            }
            return None;
        }
        if Some(pid) == self.pmt_pid {
            if pusi {
                self.parse_pmt(payload);
            }
            return None;
        }
        let kind = *self.streams.get(&pid)?;

        if pusi {
            // Начало новой единицы: предыдущая по этому PID закончилась.
            let finished = self.flush(pid);
            if let Some(started) = Self::start_pes(kind, payload) {
                self.partial.insert(pid, started);
            }
            return finished;
        }

        if let Some(partial) = self.partial.get_mut(&pid) {
            partial.data.extend_from_slice(payload);
        }
        // Продолжение без начала — обычное дело для середины потока, молчим.
        None
    }

    /// Начинает новую единицу доступа из заголовка PES.
    fn start_pes(kind: StreamKind, payload: &[u8]) -> Option<Partial> {
        // Стартовый префикс 00 00 01, затем stream_id.
        if payload.len() < 9 || payload[0..3] != [0x00, 0x00, 0x01] {
            return None;
        }
        let flags = payload[7];
        let header_len = usize::from(payload[8]);
        let body = 9 + header_len;
        if body > payload.len() {
            return None;
        }

        let (pts, dts) = match flags >> 6 {
            // PTS и DTS.
            0b11 if header_len >= 10 => (
                read_timestamp(&payload[9..14]),
                read_timestamp(&payload[14..19]),
            ),
            // Только PTS.
            0b10 if header_len >= 5 => (read_timestamp(&payload[9..14]), None),
            _ => (None, None),
        };

        Some(Partial {
            kind,
            pts,
            // У звука времени декодирования нет — оно совпадает с показом.
            dts: dts.or(pts),
            data: payload[body..].to_vec(),
        })
    }

    fn flush(&mut self, pid: u16) -> Option<Access> {
        let partial = self.partial.remove(&pid)?;
        if partial.data.is_empty() {
            return None;
        }
        Some(Access {
            kind: partial.kind,
            pts: partial.pts,
            dts: partial.dts,
            data: partial.data,
        })
    }

    fn parse_pat(&mut self, payload: &[u8]) {
        let Some(section) = section_body(payload) else {
            return;
        };
        // После общего заголовка секции (8 байт) идут пары «программа → PMT PID».
        // Битая секция короче заголовка — пропускаем, а не падаем на срезе.
        let Some(body) = section.get(8..section.len().saturating_sub(4)) else {
            return;
        };
        for entry in body.as_chunks::<4>().0 {
            let program = (u16::from(entry[0]) << 8) | u16::from(entry[1]);
            let pid = (u16::from(entry[2] & 0x1F) << 8) | u16::from(entry[3]);
            // Программа 0 — это NIT, не PMT.
            if program != 0 {
                self.pmt_pid = Some(pid);
                return;
            }
        }
    }

    fn parse_pmt(&mut self, payload: &[u8]) {
        let Some(section) = section_body(payload) else {
            return;
        };
        if section.len() < 12 {
            return;
        }
        let info_len = ((usize::from(section[10]) & 0x0F) << 8) | usize::from(section[11]);
        let mut offset = 12 + info_len;
        let end = section.len().saturating_sub(4);

        while offset + 5 <= end {
            let stream_type = section[offset];
            let pid = (u16::from(section[offset + 1] & 0x1F) << 8) | u16::from(section[offset + 2]);
            let es_info =
                ((usize::from(section[offset + 3]) & 0x0F) << 8) | usize::from(section[offset + 4]);
            if let Some(kind) = StreamKind::from_stream_type(stream_type) {
                self.streams.insert(pid, kind);
            }
            offset += 5 + es_info;
        }
    }
}

/// Отбрасывает `pointer_field` в начале секции PSI.
fn section_body(payload: &[u8]) -> Option<&[u8]> {
    let pointer = usize::from(*payload.first()?);
    payload.get(1 + pointer..)
}

/// Читает 33-битную метку времени из пяти байт.
fn read_timestamp(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < 5 {
        return None;
    }
    let value = (u64::from(bytes[0] & 0x0E) << 29)
        | (u64::from(bytes[1]) << 22)
        | (u64::from(bytes[2] & 0xFE) << 14)
        | (u64::from(bytes[3]) << 7)
        | (u64::from(bytes[4]) >> 1);
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_types_are_recognised() {
        assert_eq!(StreamKind::from_stream_type(0x1B), Some(StreamKind::H264));
        assert_eq!(StreamKind::from_stream_type(0x0F), Some(StreamKind::Aac));
        // Прочие типы нам не нужны и не должны попадать в потоки.
        assert_eq!(StreamKind::from_stream_type(0x03), None);
    }

    #[test]
    fn timestamp_is_assembled_from_33_bits() {
        // Одна секунда при частоте 90 кГц, разложенная по стандарту:
        // биты маркеров (младший бит первого, третьего и пятого байта) — единицы
        // и в значение не входят.
        let one_second = [0x21, 0x00, 0x05, 0xBF, 0x21];
        assert_eq!(read_timestamp(&one_second), Some(90_000));

        // Ноль со всеми маркерами.
        assert_eq!(read_timestamp(&[0x21, 0x00, 0x01, 0x00, 0x01]), Some(0));

        assert_eq!(read_timestamp(&[0x00]), None);
    }

    #[test]
    fn section_body_skips_pointer_field() {
        // Первый байт — сколько пропустить до начала секции.
        assert_eq!(section_body(&[0x02, 0xAA, 0xBB, 0xCC]), Some(&[0xCC][..]));
        assert_eq!(section_body(&[0x00, 0xCC]), Some(&[0xCC][..]));
        assert_eq!(section_body(&[]), None);
    }

    #[test]
    fn null_packets_are_skipped() {
        let mut demuxer = Demuxer::new();
        let mut packet = vec![0u8; PACKET];
        packet[0] = SYNC;
        packet[1] = 0x1F;
        packet[2] = 0xFF;
        packet[3] = 0x10;
        assert!(demuxer.push(&packet).unwrap().is_empty());
        assert!(!demuxer.has_streams());
    }

    #[test]
    fn desynchronised_bytes_do_not_stop_parsing() {
        // Мусор перед потоком встречается, когда склейка идёт не с начала.
        let mut demuxer = Demuxer::new();
        let mut stream = vec![0xAA, 0xBB, 0xCC];
        let mut packet = vec![0u8; PACKET];
        packet[0] = SYNC;
        packet[1] = 0x1F;
        packet[2] = 0xFF;
        packet[3] = 0x10;
        stream.extend_from_slice(&packet);
        assert!(demuxer.push(&stream).is_ok());
    }
}
