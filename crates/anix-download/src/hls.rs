//! Разбор манифеста HLS.
//!
//! Нужна ровно одна вещь: список сегментов по порядку. Плейлисты Anixart
//! простые — `#EXTINF` и ссылка, без ключей шифрования и без разных дорожек.

use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum HlsError {
    #[error("это не плейлист HLS: нет строки #EXTM3U")]
    NotAPlaylist,
    #[error("в плейлисте нет сегментов")]
    Empty,
    #[error("ссылка на сегмент не разбирается: {0}")]
    BadSegmentUrl(String),
    #[error("это плейлист качеств, а не сегментов — нужен вложенный")]
    MasterPlaylist,
}

/// Один сегмент.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub url: Url,
    /// Длительность в секундах, как её объявил плейлист.
    pub duration: f64,
}

/// Разбирает плейлист. `base` — адрес самого плейлиста, относительно него
/// разрешаются ссылки сегментов.
pub fn parse(text: &str, base: &Url) -> Result<Vec<Segment>, HlsError> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if lines.next() != Some("#EXTM3U") {
        return Err(HlsError::NotAPlaylist);
    }

    let mut segments = Vec::new();
    let mut duration = 0.0;
    let mut saw_variants = false;

    for line in lines {
        if let Some(value) = line.strip_prefix("#EXTINF:") {
            // `#EXTINF:6.000,` — после запятой необязательное название.
            duration = value
                .split(',')
                .next()
                .and_then(|number| number.trim().parse().ok())
                .unwrap_or(0.0);
            continue;
        }
        if line.starts_with("#EXT-X-STREAM-INF") {
            saw_variants = true;
            continue;
        }
        if line.starts_with('#') {
            continue;
        }

        let url = base
            .join(line)
            .map_err(|_| HlsError::BadSegmentUrl(line.to_owned()))?;
        segments.push(Segment { url, duration });
        duration = 0.0;
    }

    if segments.is_empty() {
        return Err(if saw_variants {
            HlsError::MasterPlaylist
        } else {
            HlsError::Empty
        });
    }
    Ok(segments)
}

/// Суммарная длительность по объявлениям плейлиста.
pub fn total_duration(segments: &[Segment]) -> f64 {
    segments.iter().map(|segment| segment.duration).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://cdn.example/a/b/manifest.m3u8").unwrap()
    }

    /// Настоящий плейлист kodik, укороченный.
    const REAL: &str = "#EXTM3U\n\
        #EXT-X-TARGETDURATION:6\n\
        #EXT-X-ALLOW-CACHE:YES\n\
        #EXT-X-PLAYLIST-TYPE:VOD\n\
        #EXT-X-VERSION:3\n\
        #EXT-X-MEDIA-SEQUENCE:1\n\
        #EXTINF:6.000,\n\
        ./720.mp4:hls:seg-1-v1-a1.ts\n\
        #EXTINF:6.000,\n\
        ./720.mp4:hls:seg-2-v1-a1.ts\n\
        #EXTINF:3.500,\n\
        ./720.mp4:hls:seg-3-v1-a1.ts\n\
        #EXT-X-ENDLIST\n";

    #[test]
    fn real_playlist_yields_segments_in_order() {
        let segments = parse(REAL, &base()).unwrap();
        assert_eq!(segments.len(), 3);
        assert_eq!(
            segments[0].url.as_str(),
            "https://cdn.example/a/b/720.mp4:hls:seg-1-v1-a1.ts"
        );
        assert_eq!(segments[2].duration, 3.5, "последний сегмент короче");
        assert_eq!(total_duration(&segments), 15.5);
    }

    #[test]
    fn relative_links_resolve_against_the_playlist() {
        // Путь прокси зеркалит origin, поэтому относительные ссылки
        // остаются проксированными сами собой.
        let proxied = Url::parse("http://127.0.0.1:5/tok/https/cdn.example/a/m.m3u8").unwrap();
        let segments = parse(REAL, &proxied).unwrap();
        assert_eq!(
            segments[0].url.as_str(),
            "http://127.0.0.1:5/tok/https/cdn.example/a/720.mp4:hls:seg-1-v1-a1.ts"
        );
    }

    #[test]
    fn absolute_links_are_taken_as_is() {
        let text = "#EXTM3U\n#EXTINF:6,\nhttps://other.example/x.ts\n";
        let segments = parse(text, &base()).unwrap();
        assert_eq!(segments[0].url.as_str(), "https://other.example/x.ts");
    }

    #[test]
    fn foreign_text_is_rejected() {
        assert!(matches!(
            parse("<html>404</html>", &base()),
            Err(HlsError::NotAPlaylist)
        ));
    }

    #[test]
    fn playlist_of_qualities_is_told_apart_from_empty() {
        // У плейлиста качеств ссылки есть, но это вложенные плейлисты,
        // и сообщение должно быть понятным.
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000\n";
        assert!(matches!(
            parse(master, &base()),
            Err(HlsError::MasterPlaylist)
        ));

        let empty = "#EXTM3U\n#EXT-X-ENDLIST\n";
        assert!(matches!(parse(empty, &base()), Err(HlsError::Empty)));
    }

    #[test]
    fn segment_without_duration_is_still_taken() {
        // Длительность нужна только для оценки прогресса, без неё не падаем.
        let text = "#EXTM3U\nseg.ts\n";
        let segments = parse(text, &base()).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].duration, 0.0);
    }
}
