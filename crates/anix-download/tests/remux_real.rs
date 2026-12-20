//! Сборка MP4 из настоящего сегмента kodik.
//!
//! Помечено `#[ignore]`: нужен файл сегмента, путь берётся из `ANIX_TS_SEGMENT`.
//! Результат кладётся рядом, в `ANIX_REMUX_OUT`, чтобы его можно было открыть
//! глазами и проверить системными средствами.
//!
//! Запуск:
//! `ANIX_TS_SEGMENT=… ANIX_REMUX_OUT=… cargo test -p anix-download --test remux_real -- --ignored --nocapture`

use anix_download::remux::Remuxer;

#[test]
#[ignore = "нужен файл сегмента"]
fn segment_becomes_a_playable_mp4() {
    let Ok(input) = std::env::var("ANIX_TS_SEGMENT") else {
        eprintln!("ANIX_TS_SEGMENT не задан — пропускаем");
        return;
    };
    let output = std::env::var("ANIX_REMUX_OUT").unwrap_or_else(|_| "/tmp/anix-remux.mp4".into());
    let output = std::path::PathBuf::from(output);

    let bytes = std::fs::read(&input).expect("сегмент читается");

    // Сколько единиц доступа реально в сегменте — чтобы видеть, не теряются ли они.
    {
        use anix_download::remux::ts::{Demuxer, StreamKind};
        let mut demuxer = Demuxer::new();
        let mut units = demuxer.push(&bytes).unwrap();
        units.extend(demuxer.finish());
        let video: Vec<_> = units
            .iter()
            .filter(|u| u.kind == StreamKind::H264)
            .collect();
        let with_dts = video.iter().filter(|u| u.dts.is_some()).count();
        let first = video.first().and_then(|u| u.dts).unwrap_or(0);
        let last = video.last().and_then(|u| u.dts).unwrap_or(0);
        eprintln!(
            "видео: {} единиц, из них с DTS {}; DTS от {} до {} = {} тактов = {:.3} с",
            video.len(),
            with_dts,
            first,
            last,
            last - first,
            (last - first) as f64 / 90_000.0
        );
    }
    let mut remuxer = Remuxer::new(&output).expect("сборщик создаётся");
    remuxer.push(&bytes).expect("сегмент разбирается");
    remuxer.finish(&output).expect("MP4 собирается");

    let size = std::fs::metadata(&output)
        .expect("результат на месте")
        .len();
    eprintln!("{} → {} байт", output.display(), size);

    // Результат не должен быть сильно меньше исходника: перекодирования нет,
    // уходят только обёртки Annex-B и ADTS.
    let source = bytes.len() as u64;
    assert!(
        size > source * 9 / 10,
        "MP4 подозрительно мал: {size} против {source} в сегменте"
    );

    // Структура: MP4 начинается с `ftyp`, а дорожки описаны в `moov`.
    let head = std::fs::read(&output).expect("MP4 читается");
    assert_eq!(&head[4..8], b"ftyp", "нет заголовка ftyp");
    assert!(
        head.windows(4).any(|w| w == b"moov"),
        "нет описания дорожек moov"
    );
    assert!(
        head.windows(4).any(|w| w == b"avc1"),
        "нет видеодорожки avc1"
    );
    assert!(
        head.windows(4).any(|w| w == b"mp4a"),
        "нет звуковой дорожки mp4a"
    );

    // Читаем результат своим же разбором: сколько отсчётов и какая длительность.
    {
        let file = std::fs::File::open(&output).unwrap();
        let size = file.metadata().unwrap().len();
        let mp4 = mp4::Mp4Reader::read_header(std::io::BufReader::new(file), size)
            .expect("MP4 разбирается обратно");
        for (id, track) in mp4.tracks() {
            eprintln!(
                "дорожка {id}: {:?}, отсчётов {}, длительность {:.3} с",
                track.media_type().ok(),
                track.sample_count(),
                track.duration().as_secs_f64()
            );
        }
        eprintln!("всего: {:.3} с", mp4.duration().as_secs_f64());

        let video = mp4
            .tracks()
            .values()
            .find(|t| matches!(t.media_type(), Ok(mp4::MediaType::H264)))
            .expect("видеодорожка");
        assert_eq!(video.sample_count(), 144, "отсчёты не должны теряться");

        // Длительность фильма не должна отставать от дорожки. При шкале фильма
        // 1000 пересчёт усекал каждый отсчёт, и на серии это накапливалось
        // в двадцать секунд занижения.
        let track_seconds = video.duration().as_secs_f64();
        let movie_seconds = mp4.duration().as_secs_f64();
        assert!(
            (movie_seconds - track_seconds).abs() < 0.05,
            "длительность фильма {movie_seconds:.3} с расходится с дорожкой {track_seconds:.3} с"
        );
    }

    // Промежуточные файлы убраны.
    for suffix in ["video", "audio"] {
        let leftover = std::path::PathBuf::from(format!("{}.{suffix}", output.display()));
        assert!(!leftover.exists(), "остался {}", leftover.display());
    }
}
