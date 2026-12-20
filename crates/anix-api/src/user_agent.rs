//! Сборка User-Agent.
//!
//! Формат снят из dex APK v10.0 (`docs/API.md`):
//! `%s/%s-%s (Android %s; SDK %d; %s; %s %s; %s; %dx%d)`.
//!
//! Мы не Android, но API — это API андроид-приложения, поэтому представляемся им.
//! Значения по умолчанию соответствуют APK на руках; насколько сервер строг к ним,
//! неизвестно — проверялся только корректный вариант.

use std::fmt;

/// Составляющие User-Agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserAgent {
    pub app: String,
    pub version: String,
    pub build: String,
    pub android: String,
    pub sdk: u32,
    pub abi: String,
    pub manufacturer: String,
    pub model: String,
    pub locale: String,
    pub screen_width: u32,
    pub screen_height: u32,
}

impl Default for UserAgent {
    /// Соответствует `anixart_v10-0.apk`: versionName 10.0, build 26090418.
    fn default() -> Self {
        Self {
            app: "AnixartApp".into(),
            version: "10.0".into(),
            build: "26090418".into(),
            android: "14".into(),
            sdk: 34,
            abi: "arm64-v8a".into(),
            manufacturer: "Google".into(),
            model: "Pixel 7".into(),
            locale: "ru".into(),
            screen_width: 1080,
            screen_height: 2400,
        }
    }
}

impl fmt::Display for UserAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}/{}-{} (Android {}; SDK {}; {}; {} {}; {}; {}x{})",
            self.app,
            self.version,
            self.build,
            self.android,
            self.sdk,
            self.abi,
            self.manufacturer,
            self.model,
            self.locale,
            self.screen_width,
            self.screen_height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_apk_v10_format() {
        assert_eq!(
            UserAgent::default().to_string(),
            "AnixartApp/10.0-26090418 (Android 14; SDK 34; arm64-v8a; Google Pixel 7; ru; 1080x2400)"
        );
    }

    #[test]
    fn has_two_more_fields_than_v9() {
        // В v9 было пять полей в скобках, в v10 добавились локаль и разрешение.
        let ua = UserAgent::default().to_string();
        let inside = ua.split_once('(').unwrap().1.trim_end_matches(')');
        assert_eq!(inside.split("; ").count(), 6);
    }
}
