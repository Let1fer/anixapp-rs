//! Замеры K1 и K3 из плана плеера (`docs/PLAYER.md`, § 9): что внутри потоков
//! kodik. Помечены `#[ignore]`: требуют сети.
//!
//! K1 — совпадают ли сегменты у разных качеств одной серии: число, длительности
//! `EXTINF` и метки времени (PTS) первого и среднего сегмента. Совпадают —
//! качество можно переключать мастер-плейлистом без разрыва; нет — только
//! сменой источника на той же секунде.
//!
//! K3 — есть ли в потоках альтернативные дорожки и субтитры (`EXT-X-MEDIA`,
//! WebVTT). От этого зависит условие «дорожки» в списке паритета (ADR-013).
//!
//! Запуск: `cargo test -p anix-resolve --test kodik_streams -- --ignored --nocapture`

use anix_api::Client;
use url::Url;

/// Те же релизы, что в соседнем сквозном тесте, плюс свежий онгоинг: у
/// старых и новых релизов kodik мог кодировать по-разному.
const RELEASES: [i64; 2] = [17052, 609];

/// Скачивает с повтором: грани CDN kodik обрываются на 302 к сбойному узлу
/// два-три раза из пяти (`docs/API.md`).
async fn fetch(client: &reqwest::Client, url: &Url, range: Option<&str>) -> Option<Vec<u8>> {
    for _ in 0..6 {
        let mut request = client
            .get(url.clone())
            .header(reqwest::header::REFERER, anix_resolve::kodik::PLAYER_ORIGIN)
            .header(reqwest::header::USER_AGENT, anix_resolve::BROWSER_UA);
        if let Some(range) = range {
            request = request.header(reqwest::header::RANGE, range);
        }
        if let Ok(response) = request.send().await
            && response.status().is_success()
            && let Ok(bytes) = response.bytes().await
        {
            return Some(bytes.to_vec());
        }
    }
    None
}

/// Медиаплейлист: длительности сегментов и их адреса. Мастер-плейлист
/// разворачиваем до первого варианта.
async fn media_playlist(client: &reqwest::Client, url: &Url) -> Option<(Url, String)> {
    let body = String::from_utf8(fetch(client, url, None).await?).ok()?;
    if body.contains("#EXT-X-STREAM-INF") {
        let inner = body
            .lines()
            .skip_while(|line| !line.starts_with("#EXT-X-STREAM-INF"))
            .nth(1)?;
        let next = url.join(inner.trim()).ok()?;
        let nested = String::from_utf8(fetch(client, &next, None).await?).ok()?;
        return Some((next, format!("{body}\n{nested}")));
    }
    Some((url.clone(), body))
}

/// PTS первого PES в начале TS-сегмента, в секундах. Только чтобы сравнить
/// качества между собой — точность до кадра не нужна.
fn first_pts(ts: &[u8]) -> Option<f64> {
    for packet in ts.as_chunks::<188>().0 {
        if packet[0] != 0x47 || packet[1] & 0x40 == 0 {
            continue;
        }
        let adaptation = (packet[3] >> 4) & 0x3;
        let mut at = 4;
        if adaptation & 0x2 != 0 {
            at += 1 + usize::from(packet[4]);
        }
        let pes = packet.get(at..)?;
        if pes.len() < 14 || pes[..3] != [0, 0, 1] || pes[7] & 0x80 == 0 {
            continue;
        }
        let p = &pes[9..14];
        let pts = (u64::from(p[0] >> 1 & 0x07) << 30)
            | (u64::from(p[1]) << 22)
            | (u64::from(p[2] >> 1) << 15)
            | (u64::from(p[3]) << 7)
            | u64::from(p[4] >> 1);
        return Some(pts as f64 / 90_000.0);
    }
    None
}

#[tokio::test]
#[ignore = "требует сети"]
async fn kodik_variants_alignment_and_tracks() {
    let api = Client::new().unwrap();
    let http = reqwest::Client::new();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap();

    for release in RELEASES {
        let voiceovers = api.voiceovers(release).await.expect("озвучки");
        let mut embed = None;
        for voiceover in &voiceovers {
            let sources = api.sources(release, voiceover.id).await.expect("источники");
            if let Some(kodik) = sources
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case("kodik"))
            {
                let episodes = api
                    .episodes(release, voiceover.id, kodik.id)
                    .await
                    .expect("серии");
                embed = episodes.first().and_then(|episode| episode.url.clone());
                break;
            }
        }
        let embed = embed.expect("у релиза есть Kodik");
        let playable = anix_resolve::resolve(&http, &embed)
            .await
            .expect("размотка");

        let mut reference: Option<(u32, Vec<String>, Vec<f64>)> = None;
        for variant in &playable.variants {
            let Some((base, playlist)) = media_playlist(&client, &variant.url).await else {
                eprintln!("{release} {}p: манифест не скачался", variant.quality);
                continue;
            };
            // K3: альтернативные дорожки и субтитры.
            let media: Vec<&str> = playlist
                .lines()
                .filter(|line| line.starts_with("#EXT-X-MEDIA:"))
                .collect();
            let vtt = playlist.contains(".vtt") || playlist.contains("SUBTITLES");
            let durations: Vec<String> = playlist
                .lines()
                .filter_map(|line| line.strip_prefix("#EXTINF:"))
                .map(|rest| rest.split(',').next().unwrap_or_default().to_owned())
                .collect();
            let segments: Vec<&str> = playlist
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect();
            let total: f64 = durations.iter().filter_map(|d| d.parse::<f64>().ok()).sum();

            // K1: метки времени первого и среднего сегмента.
            let mut pts = Vec::new();
            for index in [0, segments.len() / 2] {
                let Some(segment) = segments.get(index).and_then(|s| base.join(s).ok()) else {
                    continue;
                };
                let head = fetch(&client, &segment, Some("bytes=0-65535")).await;
                pts.push(head.as_deref().and_then(first_pts).unwrap_or(f64::NAN));
            }
            eprintln!(
                "{release} {}p: сегментов {}, {:.1} с, EXT-X-MEDIA {}, субтитры {vtt}, PTS {:?}",
                variant.quality,
                segments.len(),
                total,
                media.len(),
                pts
            );
            for line in &media {
                eprintln!("    {line:.140}");
            }

            match &reference {
                None => reference = Some((variant.quality, durations, pts)),
                Some((quality, base_durations, base_pts)) => {
                    let same_grid = *base_durations == durations;
                    let drift = base_pts
                        .iter()
                        .zip(&pts)
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0_f64, f64::max);
                    eprintln!(
                        "    против {quality}p: EXTINF {}, расхождение PTS {drift:.3} с",
                        if same_grid {
                            "совпадают"
                        } else {
                            "РАЗНЫЕ"
                        }
                    );
                }
            }
        }
    }
}

/// Замер K2: сколько живёт ссылка kodik.
///
/// Срока в самой ссылке нет — она подписана хешем в пути, — поэтому одна
/// ссылка проверяется по расписанию из `KODIK_CHECKS_MIN` (минуты через
/// запятую, по умолчанию `0`). У каждой проверки — настоящее время по
/// часам: во сне машины монотонные часы стоят, и «через 30 минут» без
/// отметки могло бы значить что угодно. Долгий замер запускать под
/// `caffeinate -i`.
#[tokio::test]
#[ignore = "требует сети"]
async fn kodik_link_lifetime() {
    let api = Client::new().unwrap();
    let http = reqwest::Client::new();
    let voiceovers = api.voiceovers(RELEASES[0]).await.expect("озвучки");
    let voiceover = voiceovers.first().expect("озвучка");
    let sources = api
        .sources(RELEASES[0], voiceover.id)
        .await
        .expect("источники");
    let kodik = sources
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("kodik"))
        .expect("Kodik");
    let episodes = api
        .episodes(RELEASES[0], voiceover.id, kodik.id)
        .await
        .expect("серии");
    let embed = episodes[0].url.clone().expect("ссылка");
    let playable = anix_resolve::resolve(&http, &embed)
        .await
        .expect("размотка");
    let best = playable.best().expect("качество").url.clone();
    eprintln!(
        "ссылка: {}{}",
        best.host_str().unwrap_or(""),
        &best.path()[..best.path().len().min(80)]
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap();
    let wall = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let born = wall();
    let checks: Vec<u64> = std::env::var("KODIK_CHECKS_MIN")
        .unwrap_or_else(|_| "0".into())
        .split(',')
        .filter_map(|value| value.trim().parse().ok())
        .collect();
    for minutes in checks {
        // Ждём по настоящим часам, короткими шагами: сон машины не должен
        // растягивать паузу незаметно.
        while wall() < born + minutes * 60 {
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        }
        let alive = fetch(&client, &best, None).await.is_some();
        // Манифест — ещё не всё: сегмент живёт по своей подписи.
        let segment = match fetch(&client, &best, None).await {
            Some(body) => String::from_utf8_lossy(&body)
                .lines()
                .find(|line| !line.is_empty() && !line.starts_with('#'))
                .and_then(|line| best.join(line).ok()),
            None => None,
        };
        let piece = match &segment {
            Some(url) => fetch(&client, url, Some("bytes=0-1023")).await.is_some(),
            None => false,
        };
        eprintln!(
            "через {} мин по часам: манифест {alive}, сегмент {piece}",
            (wall() - born) / 60
        );
    }
}
