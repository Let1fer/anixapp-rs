//! AniLibria.
//!
//! Ссылка эпизода — HTML-iframe вида
//! `https://anixart.libria.fun/public/iframe.php?id=8878&ep=1`.
//! Прямые ссылки лежат в странице в поле `"file"`, где качества перечислены
//! как `[360p]url,[720p]url,[1080p]url`.
//!
//! Порт `scrapeAnilibriaDirectFiles` и `parseLibriaFileField` из
//! `anixapp/electron/lib/direct-video-link.js`.

use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::error::ResolveError;
use crate::http::fetch_text;
use crate::{Playable, Variant};

/// `[720p]https://cache.libria.fun/...` — качество и ссылка.
static QUALITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[(\d+)p\]([^,\[]+)").expect("константное выражение"));

/// Поле `"file":"..."` в теле страницы. Значение JSON-экранировано.
static FILE_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""file"\s*:\s*"((?:\\.|[^"\\])*)""#).expect("константное выражение")
});

/// Разбирает значение поля `file` в набор вариантов.
fn parse_file_field(raw: &str) -> Vec<Variant> {
    // В HTML это JSON-строка, поэтому слэши экранированы.
    let cleaned = raw.replace("\\/", "/");

    let mut variants: Vec<Variant> = QUALITY
        .captures_iter(&cleaned)
        .filter_map(|caps| {
            let quality = caps.get(1)?.as_str().parse::<u32>().ok()?;
            let url = absolutize(caps.get(2)?.as_str().trim())?;
            Some(Variant { quality, url })
        })
        .collect();

    // Иногда вместо карты качеств лежит одна ссылка без разметки.
    if variants.is_empty()
        && !cleaned.starts_with('[')
        && let Some(url) = absolutize(cleaned.trim())
        && matches!(
            url.path().rsplit('.').next(),
            Some("mp4" | "mkv" | "webm" | "m3u8")
        )
    {
        // Качество неизвестно; 720 — то же допущение, что в anixapp.
        variants.push(Variant { quality: 720, url });
    }

    variants.sort_by_key(|a| std::cmp::Reverse(a.quality));
    variants.dedup_by(|a, b| a.quality == b.quality);
    variants
}

/// Протокол-относительные ссылки (`//host/path`) приводим к https.
fn absolutize(raw: &str) -> Option<Url> {
    if raw.is_empty() {
        return None;
    }
    let absolute = match raw.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => raw.to_owned(),
    };
    Url::parse(&absolute).ok()
}

/// Номер серии из запроса iframe (`?ep=3`).
fn episode_number(embed: &Url) -> Option<usize> {
    embed
        .query_pairs()
        .find(|(key, _)| key == "ep")?
        .1
        .parse()
        .ok()
}

/// Разматывает iframe AniLibria до прямых ссылок.
pub async fn resolve(http: &reqwest::Client, embed: &str) -> Result<Playable, ResolveError> {
    let url = Url::parse(embed).map_err(|_| ResolveError::BadEmbed {
        url: embed.to_owned(),
    })?;
    let referer = {
        let mut base = url.clone();
        base.set_query(None);
        base.to_string()
    };

    let html = fetch_text(http, embed, &referer).await?;
    let episode = episode_number(&url).unwrap_or(1);

    // На странице лежат блоки по всем сериям сразу — нужен наш.
    let files: Vec<&str> = FILE_FIELD
        .captures_iter(&html)
        .filter_map(|caps| caps.get(1).map(|m| m.as_str()))
        .collect();
    let raw = files
        // `ep=0` в адресе: `episode - 1` переполнялся (паника в отладке).
        .get(episode.saturating_sub(1))
        .or_else(|| files.first())
        .ok_or_else(|| ResolveError::NoPlayableLinks {
            url: embed.to_owned(),
        })?;

    let variants = parse_file_field(raw);
    if variants.is_empty() {
        return Err(ResolveError::NoPlayableLinks {
            url: embed.to_owned(),
        });
    }
    // Метки пропуска iframe AniLibria не отдаёт: они лежат в API релиза,
    // до которого резолвер не ходит.
    Ok(Playable {
        variants,
        skip: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quality_map() {
        let raw = r"[360p]\/\/cache.libria.fun\/a\/360.m3u8,[720p]\/\/cache.libria.fun\/a\/720.m3u8,[1080p]https:\/\/cache.libria.fun\/a\/1080.m3u8";
        let variants = parse_file_field(raw);
        assert_eq!(variants.len(), 3);
        assert_eq!(
            variants[0].quality, 1080,
            "должно быть отсортировано по убыванию"
        );
        assert_eq!(
            variants[2].url.as_str(),
            "https://cache.libria.fun/a/360.m3u8",
            "протокол-относительная ссылка должна стать https"
        );
    }

    #[test]
    fn parses_single_link_without_quality_markup() {
        let variants = parse_file_field(r"\/\/cache.libria.fun\/a\/video.mp4");
        assert_eq!(variants.len(), 1);
        assert_eq!(variants[0].quality, 720);
        assert_eq!(
            variants[0].url.as_str(),
            "https://cache.libria.fun/a/video.mp4"
        );
    }

    #[test]
    fn ignores_values_that_are_not_media() {
        assert!(parse_file_field("").is_empty());
        assert!(parse_file_field("не ссылка").is_empty());
        assert!(parse_file_field(r"\/\/example.com\/page.html").is_empty());
    }

    #[test]
    fn reads_episode_number_from_query() {
        let url = Url::parse("https://anixart.libria.fun/public/iframe.php?id=8878&ep=7").unwrap();
        assert_eq!(episode_number(&url), Some(7));

        let no_ep = Url::parse("https://anixart.libria.fun/public/iframe.php?id=8878").unwrap();
        assert_eq!(episode_number(&no_ep), None);
    }

    #[test]
    fn file_field_regex_survives_escaped_quotes() {
        let html = r#"{"s1":{"file":"[720p]\/\/h\/a.m3u8"},"other":"x\"y"}"#;
        let files: Vec<&str> = FILE_FIELD
            .captures_iter(html)
            .filter_map(|c| c.get(1).map(|m| m.as_str()))
            .collect();
        assert_eq!(files.len(), 1);
        assert!(files[0].contains("720p"));
    }
}
