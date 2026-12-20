//! Резолверы прямых ссылок на видеохостинги.
//!
//! Порт логики из `anixapp/electron/lib/direct-video-link.js` и
//! `anixapp/electron/kodik-direct.js`.
//!
//! Отвечает за: kodik/aniqit, sibnet, vk, ok, rutube, studiomir, anilibria, collaps;
//! карту качеств, заголовки для скачивания, метки skip (опенинг/эндинг).
//!
//! Инвариант: возвращает только прямые медиа-ссылки, никогда HTML-эмбеды.
//!
//! Сейчас реализован kodik — на него приходится большинство источников Anixart.
//! Остальные хосты добавляются по мере надобности.

pub mod kodik;
pub mod libria;
pub mod skip;

mod error;
mod http;

use serde::Serialize;
use url::Url;

pub use error::ResolveError;
pub use http::BROWSER_UA;
pub use skip::{Range, SkipMarks};

/// Один вариант качества.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Variant {
    /// Высота кадра: 360, 480, 720, 1080.
    pub quality: u32,
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub url: Url,
}

/// Результат размотки — варианты от лучшего качества к худшему.
// Без Eq: метки пропуска хранят секунды в f64.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Playable {
    pub variants: Vec<Variant>,
    /// Что можно пропустить. `None` — источник меток не дал.
    #[serde(default)]
    pub skip: Option<SkipMarks>,
}

impl Playable {
    /// Лучшее доступное качество.
    ///
    /// Резолверы возвращают [`ResolveError::NoPlayableLinks`] вместо пустого
    /// списка, но поля структуры открыты, и собрать пустой `Playable` можно
    /// снаружи — поэтому `Option`, а не паника на индексе.
    pub fn best(&self) -> Option<&Variant> {
        self.variants.first()
    }

    /// Вариант не выше указанной высоты, иначе самый плохой из имеющихся.
    pub fn at_most(&self, quality: u32) -> Option<&Variant> {
        self.variants
            .iter()
            .find(|v| v.quality <= quality)
            .or_else(|| self.variants.last())
    }
}

/// Разматывает ссылку эмбеда до прямых ссылок, выбирая резолвер по хосту.
pub async fn resolve(http: &reqwest::Client, embed: &str) -> Result<Playable, ResolveError> {
    let url = Url::parse(embed).map_err(|_| ResolveError::BadEmbed {
        url: embed.to_owned(),
    })?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();

    if host.contains("kodik") || host.contains("aniqit") || host.contains("aniqart") {
        return kodik::resolve(http, embed).await;
    }
    if host.contains("libria") || host.contains("anilibria") || host.contains("aniliberty") {
        return libria::resolve(http, embed).await;
    }
    Err(ResolveError::BadEmbed {
        url: embed.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playable(qualities: &[u32]) -> Playable {
        Playable {
            skip: None,
            variants: qualities
                .iter()
                .map(|q| Variant {
                    quality: *q,
                    url: Url::parse(&format!("https://h/{q}.m3u8")).unwrap(),
                })
                .collect(),
        }
    }

    #[test]
    fn best_is_the_first_variant() {
        assert_eq!(playable(&[720, 480, 360]).best().unwrap().quality, 720);
    }

    #[test]
    fn at_most_picks_the_highest_that_fits() {
        let p = playable(&[1080, 720, 480, 360]);
        assert_eq!(p.at_most(720).unwrap().quality, 720);
        assert_eq!(p.at_most(700).unwrap().quality, 480);
        assert_eq!(p.at_most(2160).unwrap().quality, 1080);
    }

    #[test]
    fn at_most_falls_back_to_the_worst_available() {
        // Просят 240, а ниже 360 ничего нет — играть всё равно надо.
        assert_eq!(playable(&[1080, 360]).at_most(240).unwrap().quality, 360);
    }

    #[test]
    fn empty_playable_returns_none_instead_of_panicking() {
        let empty = Playable {
            variants: Vec::new(),
            skip: None,
        };
        assert!(empty.best().is_none());
        assert!(empty.at_most(720).is_none());
    }
}
