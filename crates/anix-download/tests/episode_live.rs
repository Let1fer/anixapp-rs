//! Скачивание настоящей серии целиком: критерий готовности фазы 5.
//!
//! Помечено `#[ignore]`: тянет из сети сотни мегабайт и зависит от живого CDN.
//!
//! Запуск: `cargo test -p anix-download --test episode_live -- --ignored --nocapture`

use anix_download::fetch::{self, Progress, Watcher};
use anix_proxy::Proxy;

/// «Сильнейший герой, обученный в тайном подземелье!», озвучка AniLibria, Kodik.
const RELEASE: i64 = 17052;

/// Печатает продвижение не чаще, чем на каждой десятой доле.
struct Reporter {
    last_tenth: usize,
}

impl Watcher for Reporter {
    fn progress(&mut self, progress: Progress) {
        let tenth = (progress.fraction() * 10.0) as usize;
        if tenth > self.last_tenth {
            self.last_tenth = tenth;
            eprintln!(
                "  {:>3}%  сегментов {}/{}, {:.1} МБ",
                (progress.fraction() * 100.0) as u32,
                progress.segments_done,
                progress.segments_total,
                progress.bytes as f64 / 1_048_576.0,
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "тянет сотни мегабайт из сети"]
async fn episode_downloads_and_plays_from_disk() {
    let api = anix_api::Client::new().unwrap();
    let http = reqwest::Client::new();
    let proxy = Proxy::start().await.unwrap();

    // Путь пользователя: озвучка → источник Kodik → первая серия → размотка.
    let voiceovers = api.voiceovers(RELEASE).await.expect("озвучки");
    let voiceover = voiceovers.first().expect("есть озвучка");
    let sources = api.sources(RELEASE, voiceover.id).await.expect("источники");
    let kodik = sources
        .iter()
        .find(|source| source.name.eq_ignore_ascii_case("kodik"))
        .expect("есть Kodik");
    let episodes = api
        .episodes(RELEASE, voiceover.id, kodik.id)
        .await
        .expect("серии");
    let embed = episodes[0].url.as_deref().expect("ссылка на серию");

    let playable = anix_resolve::resolve(&http, embed).await.expect("размотка");
    let variant = playable.best().expect("есть качество");
    eprintln!("качество {}p", variant.quality);

    // Через прокси: заголовки, зеркала и повторы — его забота.
    let manifest = url::Url::parse(&proxy.url_for(&variant.url)).unwrap();

    // Путь можно задать снаружи, чтобы посмотреть на результат глазами.
    let dir = tempfile::tempdir().unwrap();
    let output = match std::env::var("ANIX_DL_OUT") {
        Ok(path) => std::path::PathBuf::from(path),
        Err(_) => dir.path().join("серия 1.mp4"),
    };

    let started = std::time::Instant::now();
    fetch::episode(&http, &manifest, &output, &mut Reporter { last_tenth: 0 })
        .await
        .expect("серия скачивается");
    let elapsed = started.elapsed();

    let size = std::fs::metadata(&output).unwrap().len();
    eprintln!(
        "готово: {:.1} МБ за {:.0} с",
        size as f64 / 1_048_576.0,
        elapsed.as_secs_f64()
    );

    // Незаконченного файла не осталось.
    assert!(!fetch::partial_path(&output).exists(), "остался файл .part");

    // Результат читается как MP4 и содержит обе дорожки нужной длины.
    let file = std::fs::File::open(&output).unwrap();
    let mp4 =
        mp4::Mp4Reader::read_header(std::io::BufReader::new(file), size).expect("MP4 разбирается");

    let seconds = mp4.duration().as_secs_f64();
    eprintln!(
        "длительность {:.1} с, дорожек {}",
        seconds,
        mp4.tracks().len()
    );
    // Серия аниме — от пятнадцати минут до получаса.
    assert!(
        (900.0..2400.0).contains(&seconds),
        "подозрительная длительность: {seconds:.1} с"
    );
    assert_eq!(mp4.tracks().len(), 2, "нужны видео и звук");

    let video = mp4
        .tracks()
        .values()
        .find(|track| matches!(track.media_type(), Ok(mp4::MediaType::H264)))
        .expect("видеодорожка");
    assert_eq!((video.width(), video.height()), (1280, 720));
    assert!(video.sample_count() > 20_000, "мало кадров");

    // Длительность фильма не должна отставать от дорожки.
    let track_seconds = video.duration().as_secs_f64();
    assert!(
        (seconds - track_seconds).abs() < 1.0,
        "длительность фильма {seconds:.1} расходится с дорожкой {track_seconds:.1}"
    );
}

/// Наблюдатель, который обрывает загрузку после заданной доли.
struct StopsAt {
    fraction: f64,
    seen: usize,
}

impl Watcher for StopsAt {
    fn progress(&mut self, progress: Progress) {
        self.seen = progress.segments_done;
    }

    fn should_continue(&self) -> bool {
        // Считаем от общего числа сегментов; их около 245.
        self.seen < (245.0 * self.fraction) as usize
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "тянет сотни мегабайт из сети"]
async fn interrupted_download_continues_where_it_stopped() {
    let api = anix_api::Client::new().unwrap();
    let http = reqwest::Client::new();
    let proxy = Proxy::start().await.unwrap();

    let voiceovers = api.voiceovers(RELEASE).await.expect("озвучки");
    let voiceover = voiceovers.first().expect("есть озвучка");
    let sources = api.sources(RELEASE, voiceover.id).await.expect("источники");
    let kodik = sources
        .iter()
        .find(|source| source.name.eq_ignore_ascii_case("kodik"))
        .expect("есть Kodik");
    let episodes = api
        .episodes(RELEASE, voiceover.id, kodik.id)
        .await
        .expect("серии");
    let embed = episodes[0].url.as_deref().expect("ссылка");
    let playable = anix_resolve::resolve(&http, embed).await.expect("размотка");
    // Наименьшее качество: тест про продолжение, а не про объём.
    let variant = playable.variants.last().expect("есть качество");
    let manifest = url::Url::parse(&proxy.url_for(&variant.url)).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("серия.mp4");

    // Первый заход обрывается на четверти.
    let mut stopper = StopsAt {
        fraction: 0.25,
        seen: 0,
    };
    let err = fetch::episode(&http, &manifest, &output, &mut stopper)
        .await
        .expect_err("загрузка должна прерваться");
    eprintln!("прервано на {} сегментах: {err}", stopper.seen);
    assert!(stopper.seen > 10, "прервались слишком рано");
    assert!(!output.exists(), "готового файла быть не должно");

    // Состояние сохранено, промежуточные файлы на месте.
    let partial = fetch::partial_path(&output);
    for suffix in [".video", ".audio", ".state"] {
        let mut name = partial.as_os_str().to_os_string();
        name.push(suffix);
        assert!(
            std::path::Path::new(&name).exists(),
            "нет {}",
            std::path::Path::new(&name).display()
        );
    }
    let saved_video = std::fs::metadata(format!("{}.video", partial.display()))
        .unwrap()
        .len();

    // Второй заход должен продолжить, а не начать заново.
    let mut reporter = Reporter { last_tenth: 0 };
    fetch::episode(&http, &manifest, &output, &mut reporter)
        .await
        .expect("продолжение доходит до конца");

    let size = std::fs::metadata(&output).unwrap().len();
    eprintln!("итог: {:.1} МБ", size as f64 / 1_048_576.0);

    // Файл целиком: длительность как у полной серии.
    let file = std::fs::File::open(&output).unwrap();
    let mp4 = mp4::Mp4Reader::read_header(std::io::BufReader::new(file), size).unwrap();
    let seconds = mp4.duration().as_secs_f64();
    assert!(
        (900.0..2400.0).contains(&seconds),
        "серия неполная: {seconds:.1} с"
    );
    assert!(
        saved_video > 0,
        "первый заход должен был что-то записать, иначе продолжать нечего"
    );
    // Промежуточные файлы убраны.
    assert!(!partial.exists());
}
