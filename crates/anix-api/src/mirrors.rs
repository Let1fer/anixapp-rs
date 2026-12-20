//! Список базовых URL API.
//!
//! Anixart раздаёт его отдельным файлом на GitHub Pages, чтобы переключать клиентов
//! между зеркалами без обновления приложения.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::ApiError;

/// Где лежит список зеркал.
pub const MIRRORS_URL: &str = "https://anixhelper.github.io/pages/urls.json";

/// Одно зеркало.
#[derive(Debug, Clone, Deserialize)]
pub struct Mirror {
    pub api_url: String,
    #[serde(default)]
    pub should_use_mirror_urls: bool,
}

/// Зеркала по ключу: `default`, `ru`, `ua`.
pub type Mirrors = BTreeMap<String, Mirror>;

/// Скачивает список зеркал.
///
/// Отдельная функция, а не метод клиента: файл лежит вне API и не зависит от
/// базового URL, который мы как раз и выбираем.
pub async fn fetch() -> Result<Mirrors, ApiError> {
    let response = reqwest::get(MIRRORS_URL)
        .await
        .map_err(|source| ApiError::Network {
            path: MIRRORS_URL.into(),
            source,
        })?;
    let status = response.status();
    let text = response.text().await.map_err(|source| ApiError::Network {
        path: MIRRORS_URL.into(),
        source,
    })?;
    if !status.is_success() {
        return Err(ApiError::Http {
            path: MIRRORS_URL.into(),
            status: status.as_u16(),
        });
    }
    serde_json::from_str(&text).map_err(|source| ApiError::Malformed {
        path: MIRRORS_URL.into(),
        preview: text.chars().take(200).collect(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_shape() {
        let raw = r#"{
          "default": { "api_url": "https://api-s.anixsekai.com/", "should_use_mirror_urls": false },
          "ru": { "api_url": "https://api.anixsekai.com/", "should_use_mirror_urls": false },
          "ua": { "api_url": "https://api-s.anixsekai.com/", "should_use_mirror_urls": true }
        }"#;
        let mirrors: Mirrors = serde_json::from_str(raw).unwrap();
        assert_eq!(mirrors.len(), 3);
        assert_eq!(mirrors["ru"].api_url, "https://api.anixsekai.com/");
        assert!(mirrors["ua"].should_use_mirror_urls);
    }
}
