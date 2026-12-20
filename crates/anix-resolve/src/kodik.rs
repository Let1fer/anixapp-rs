//! Kodik и его CDN.
//!
//! Порт логики из `anixapp/electron/kodik-direct.js`. Цепочка описана
//! в `docs/API.md`; коротко: из ссылки эмбеда достаются `type`/`id`/`hash`,
//! по ним запрашивается `ftor`, а в ответе лежат зашифрованные ссылки.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use serde::Deserialize;
use url::Url;

use crate::error::ResolveError;
use crate::http::{BROWSER_UA, fetch_text};
use crate::skip::{self, SkipMarks};
use crate::{Playable, Variant};

/// Origin плеера. Часть граней CDN отвечает только с этим `Referer`.
pub const PLAYER_ORIGIN: &str = "https://kodikplayer.com/";

/// `parseSkipButton("1:49-3:19,23:32-25:13", "anime")` на странице плеера.
static SKIP_BUTTON: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r#"parseSkipButton\(\s*"([^"]*)"\s*,\s*"[^"]*"\s*\)"#)
        .expect("константное выражение")
});

/// Достаёт метки пропуска со страницы плеера.
fn parse_skip(html: &str) -> Option<SkipMarks> {
    let raw = SKIP_BUTTON.captures(html)?.get(1)?.as_str().trim();
    skip::classify(&skip::parse_ranges(raw))
}

/// Типы страниц kodik, из пути которых читаются параметры.
const PAGE_KINDS: &[&str] = &["seria", "video", "movie", "anime"];

/// Сколько ждать страницу плеера ради меток пропуска: дольше ftor она
/// старт серии не держит, а без меток серия просто играет без кнопки.
const PAGE_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

/// Хосты, где `.mp4` на самом деле раздаётся как HLS.
const HLS_HOSTS: &[&str] = &[
    "solodcdn.com",
    "kodik-storage.com",
    "zerocdn.com",
    "kodik-cdn.com",
    "animedia.tv",
];

/// Параметры страницы плеера.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VideoInfo {
    kind: String,
    id: String,
    hash: String,
}

#[derive(Deserialize)]
struct FtorResponse {
    #[serde(default)]
    links: BTreeMap<String, Vec<Link>>,
}

#[derive(Deserialize)]
struct Link {
    #[serde(default)]
    src: String,
}

/// Разбирает `https://kodikplayer.com/seria/764194/<hash>/720p`.
fn parse_video_info(embed: &Url) -> Option<VideoInfo> {
    let segments: Vec<&str> = embed.path_segments()?.filter(|s| !s.is_empty()).collect();
    let position = segments.iter().position(|s| PAGE_KINDS.contains(s))?;
    let id = segments.get(position + 1)?;
    let hash = segments.get(position + 2)?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(VideoInfo {
        kind: segments[position].to_owned(),
        id: (*id).to_owned(),
        hash: (*hash).to_owned(),
    })
}

/// ROT18 по латинским буквам, затем base64.
///
/// Сдвиг ровно 18, а не 13: в `decryptKodikSrc` к коду символа прибавляется 18
/// с переносом внутри своего регистра.
fn decrypt_src(src: &str) -> Result<String, ResolveError> {
    let rotated: String = src
        .chars()
        .map(|c| match c {
            'a'..='z' => shift(c, b'z'),
            'A'..='Z' => shift(c, b'Z'),
            other => other,
        })
        .collect();

    let trimmed = rotated.trim_end_matches('=');
    let bytes = STANDARD_NO_PAD
        .decode(trimmed)
        .map_err(|err| ResolveError::Decrypt {
            reason: format!("base64: {err}"),
        })?;
    String::from_utf8(bytes).map_err(|err| ResolveError::Decrypt {
        reason: format!("не UTF-8: {err}"),
    })
}

fn shift(c: char, limit: u8) -> char {
    let shifted = c as u8 + 18;
    let result = if shifted <= limit {
        shifted
    } else {
        shifted - 26
    };
    result as char
}

/// Уже расшифрованная ссылка — трогать не надо.
fn is_plain(src: &str) -> bool {
    src.starts_with("http")
        || src.starts_with("//")
        || src.contains("kodik-storage")
        || src.contains("solodcdn")
}

/// Приводит `src` к абсолютному URL и, если нужно, к HLS-манифесту.
///
/// Progressive `.mp4` на этих CDN отдаёт 302 на грань, которая часто недоступна,
/// поэтому форсим HLS — как `preferPlayableKodikUrl` в `anixapp`.
fn normalize(src: &str) -> Option<Url> {
    let absolute = if let Some(rest) = src.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        src.to_owned()
    };
    let mut url = Url::parse(&absolute).ok()?;

    if url.path().contains(":hls:") {
        return Some(url);
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let on_hls_host = HLS_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")));
    if on_hls_host && url.path().ends_with(".mp4") {
        let path = format!("{}:hls:manifest.m3u8", url.path());
        url.set_path(&path);
    }
    Some(url)
}

/// Разматывает ссылку эмбеда kodik до прямых ссылок на видео.
pub async fn resolve(http: &reqwest::Client, embed: &str) -> Result<Playable, ResolveError> {
    let mut page = Url::parse(embed).map_err(|_| ResolveError::BadEmbed {
        url: embed.to_owned(),
    })?;
    // Параметры вроде `?translations=false` мешают ftor и не нужны.
    page.set_query(None);
    page.set_fragment(None);

    let info = parse_video_info(&page).ok_or_else(|| ResolveError::NoVideoInfo {
        url: page.to_string(),
    })?;

    let ftor = Url::parse_with_params(
        "https://kodikplayer.com/ftor",
        &[
            ("type", info.kind.as_str()),
            ("hash", info.hash.as_str()),
            ("id", info.id.as_str()),
        ],
    )
    .map_err(|_| ResolveError::BadEmbed {
        url: page.to_string(),
    })?;

    // Страница нужна только ради меток пропуска, поэтому тянем её параллельно
    // с ftor и не даём её неудаче сорвать воспроизведение. Раньше future
    // страницы стартовал только на своём `.await`, то есть после ftor, и
    // молчащая страница держала старт серии; теперь — `join!` и потолок.
    let page_html = async {
        match tokio::time::timeout(PAGE_WAIT, fetch_text(http, page.as_str(), PLAYER_ORIGIN)).await
        {
            Ok(result) => result.map_err(|err| err.to_string()),
            Err(_) => Err(format!("нет ответа за {} с", PAGE_WAIT.as_secs())),
        }
    };
    let ftor_text = async {
        let response = http
            .get(ftor.clone())
            .header(reqwest::header::REFERER, page.as_str())
            .header(reqwest::header::USER_AGENT, BROWSER_UA)
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|source| ResolveError::Network {
                url: ftor.to_string(),
                source,
            })?;

        let status = response.status();
        if !status.is_success() {
            return Err(ResolveError::Http {
                url: ftor.to_string(),
                status: status.as_u16(),
            });
        }
        response
            .text()
            .await
            .map_err(|source| ResolveError::Network {
                url: ftor.to_string(),
                source,
            })
    };
    let (page_html, text) = tokio::join!(page_html, ftor_text);
    let text = text?;
    let parsed: FtorResponse =
        serde_json::from_str(&text).map_err(|source| ResolveError::Malformed {
            url: ftor.to_string(),
            source,
        })?;

    let skip = match page_html {
        Ok(html) => parse_skip(&html),
        Err(err) => {
            tracing::debug!(%err, "страница плеера недоступна, метки пропуска не будет");
            None
        }
    };

    let mut variants = Vec::new();
    for (quality, links) in parsed.links {
        let Ok(quality) = quality.trim_end_matches('p').parse::<u32>() else {
            // Kodik кладёт в links и не-видео ключи; пропускаем молча.
            continue;
        };
        for link in links {
            if link.src.is_empty() {
                continue;
            }
            let src = if is_plain(&link.src) {
                link.src.clone()
            } else {
                match decrypt_src(&link.src) {
                    Ok(src) => src,
                    Err(err) => {
                        tracing::warn!(%err, quality, "не расшифровалась ссылка");
                        continue;
                    }
                }
            };
            if let Some(url) = normalize(&src) {
                variants.push(Variant { quality, url });
                break;
            }
        }
    }

    if variants.is_empty() {
        return Err(ResolveError::NoPlayableLinks {
            url: ftor.to_string(),
        });
    }
    variants.sort_by_key(|a| std::cmp::Reverse(a.quality));
    Ok(Playable { variants, skip })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn extracts_skip_button_from_page() {
        // Реальный фрагмент страницы серии.
        let html = r#"<script>videoInfo.parseSkipButton("22:47-25:00", "anime");</script>"#;
        let marks = parse_skip(html).expect("метки должны найтись");
        assert_eq!(marks.ending.unwrap().start, 1367.0);
    }

    #[test]
    fn page_without_skip_button_yields_nothing() {
        assert!(parse_skip("<html>нет меток</html>").is_none());
        assert!(parse_skip(r#"parseSkipButton("", "anime")"#).is_none());
    }

    #[test]
    fn parses_seria_url() {
        let info = parse_video_info(&url(
            "https://kodikplayer.com/seria/764194/3b95094dd9f40b03a4a5e2fb5bc14b12/720p",
        ))
        .unwrap();
        assert_eq!(info.kind, "seria");
        assert_eq!(info.id, "764194");
        assert_eq!(info.hash, "3b95094dd9f40b03a4a5e2fb5bc14b12");
    }

    #[test]
    fn rejects_pages_without_video_info() {
        for raw in [
            "https://kodikplayer.com/",
            "https://kodikplayer.com/seria/",
            "https://kodikplayer.com/seria/764194",
            // id должен быть числом, hash — hex.
            "https://kodikplayer.com/seria/abc/3b95094d/720p",
            "https://kodikplayer.com/seria/764194/zzzz/720p",
        ] {
            assert!(parse_video_info(&url(raw)).is_none(), "принято: {raw}");
        }
    }

    #[test]
    fn decrypts_rot18_base64() {
        // Обратная операция к шифру kodik: сдвигаем base64 на -18 и проверяем,
        // что расшифровка возвращает исходное.
        let plain = "//cloud.solodcdn.com/useruploads/x/720.mp4";
        let encoded = base64::engine::general_purpose::STANDARD.encode(plain);
        let encrypted: String = encoded
            .chars()
            .map(|c| match c {
                'a'..='z' => (((c as u8 - b'a') + 26 - 18) % 26 + b'a') as char,
                'A'..='Z' => (((c as u8 - b'A') + 26 - 18) % 26 + b'A') as char,
                other => other,
            })
            .collect();
        assert_eq!(decrypt_src(&encrypted).unwrap(), plain);
    }

    #[test]
    fn mp4_on_cdn_becomes_hls_manifest() {
        let url = normalize("//cloud.solodcdn.com/useruploads/abc/720.mp4").unwrap();
        assert_eq!(
            url.as_str(),
            "https://cloud.solodcdn.com/useruploads/abc/720.mp4:hls:manifest.m3u8"
        );
    }

    #[test]
    fn already_hls_is_untouched() {
        let raw = "https://cloud.solodcdn.com/a/720.mp4:hls:manifest.m3u8";
        assert_eq!(normalize(raw).unwrap().as_str(), raw);
    }

    #[test]
    fn mp4_outside_known_cdn_stays_progressive() {
        let raw = "https://example.com/video/720.mp4";
        assert_eq!(normalize(raw).unwrap().as_str(), raw);
    }

    #[test]
    fn plain_sources_are_recognised() {
        assert!(is_plain("https://cloud.solodcdn.com/x.mp4"));
        assert!(is_plain("//cloud.kodik-storage.com/x.mp4"));
        assert!(!is_plain("PLZmLTdjZS5xbG5rZWlxLmFxci9nc2Z1"));
    }
}
