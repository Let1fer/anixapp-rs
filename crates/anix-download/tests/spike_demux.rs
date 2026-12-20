//! Демукс настоящего сегмента kodik.
//!
//! Помечено `#[ignore]`: нужен файл сегмента, путь берётся из `ANIX_TS_SEGMENT`.
//! В репозиторий сегмент не кладём — это чужое видео.
//!
//! Запуск:
//! `ANIX_TS_SEGMENT=/путь/seg1.ts cargo test -p anix-download --test spike_demux -- --ignored --nocapture`

use anix_download::remux::ts::{Demuxer, StreamKind};

#[test]
#[ignore = "нужен файл сегмента"]
fn real_segment_splits_into_video_and_audio() {
    let Ok(path) = std::env::var("ANIX_TS_SEGMENT") else {
        eprintln!("ANIX_TS_SEGMENT не задан — пропускаем");
        return;
    };
    let bytes = std::fs::read(&path).expect("сегмент читается");

    let mut demuxer = Demuxer::new();
    let mut units = demuxer.push(&bytes).expect("демукс");
    units.extend(demuxer.finish());

    assert!(demuxer.has_streams(), "PMT не разобрался");

    let video: Vec<_> = units
        .iter()
        .filter(|u| u.kind == StreamKind::H264)
        .collect();
    let audio: Vec<_> = units.iter().filter(|u| u.kind == StreamKind::Aac).collect();

    println!(
        "видео: {} кадров, {} байт; звук: {} кадров, {} байт",
        video.len(),
        video.iter().map(|u| u.data.len()).sum::<usize>(),
        audio.len(),
        audio.iter().map(|u| u.data.len()).sum::<usize>(),
    );
    println!(
        "первый видеокадр: pts={:?} dts={:?}, начало {:02X?}",
        video[0].pts,
        video[0].dts,
        &video[0].data[..8.min(video[0].data.len())]
    );
    println!(
        "первый звуковой: pts={:?}, начало {:02X?}",
        audio[0].pts,
        &audio[0].data[..8.min(audio[0].data.len())]
    );

    assert!(!video.is_empty(), "видео не нашлось");
    assert!(!audio.is_empty(), "звук не нашёлся");
    // Сегмент шестисекундный: при 24 кадрах в секунду это около 144 кадров.
    assert!(
        video.len() > 100,
        "подозрительно мало кадров: {}",
        video.len()
    );
    assert!(video[0].pts.is_some(), "у видео нет меток времени");
}
