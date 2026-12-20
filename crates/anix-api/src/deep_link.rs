//! Ссылки вида `anixart://release?id=17052`.
//!
//! Схему регистрирует оригинальное приложение (`AndroidManifest.xml`,
//! `<data android:scheme="anixart"/>`), и по таким ссылкам на него ссылаются
//! из Telegram и с сайта. Формат разобран по
//! `anixapp/electron/lib/deep-link.js`.
//!
//! Веб-ссылки (`https://anixart.tv/...`) не поддерживаем: их не поддерживает
//! и `anixapp`, а формат у них другой.

use serde::Serialize;

/// Схема, которую регистрирует приложение.
pub const SCHEME: &str = "anixart";

/// Куда ведёт ссылка.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum DeepLink {
    Release(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    Profile(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    Collection(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    Channel(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    Article(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
}

impl DeepLink {
    /// Разбирает ссылку. `None` — не наша схема или мы её не понимаем.
    pub fn parse(raw: &str) -> Option<Self> {
        let url = url::Url::parse(raw).ok()?;
        if url.scheme() != SCHEME {
            return None;
        }

        // Тип лежит в хосте (`anixart://release?id=1`), но у ссылок без хоста
        // он оказывается первым сегментом пути — в `anixapp` учтены оба вида.
        let kind = match url.host_str() {
            Some(host) if !host.is_empty() => host.to_ascii_lowercase(),
            _ => url
                .path()
                .trim_start_matches('/')
                .split('/')
                .next()?
                .to_ascii_lowercase(),
        };

        let id: i64 = url
            .query_pairs()
            .find(|(key, _)| key == "id")?
            .1
            .parse()
            .ok()?;
        // Отрицательные и нулевые идентификаторы не существуют, а ошибку
        // по ним видно только в глубине запроса.
        if id <= 0 {
            return None;
        }

        Some(match kind.as_str() {
            "release" => Self::Release(id),
            "profile" => Self::Profile(id),
            "collection" => Self::Collection(id),
            "channel" => Self::Channel(id),
            "article" => Self::Article(id),
            _ => return None,
        })
    }

    /// Находит ссылку среди аргументов командной строки.
    ///
    /// На Windows и Linux система передаёт её именно так, а не отдельным событием.
    pub fn from_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        args.into_iter().find_map(Self::parse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_supported_kind() {
        assert_eq!(
            DeepLink::parse("anixart://release?id=17052"),
            Some(DeepLink::Release(17052))
        );
        assert_eq!(
            DeepLink::parse("anixart://profile?id=591334"),
            Some(DeepLink::Profile(591334))
        );
        assert_eq!(
            DeepLink::parse("anixart://collection?id=7"),
            Some(DeepLink::Collection(7))
        );
        assert_eq!(
            DeepLink::parse("anixart://channel?id=8"),
            Some(DeepLink::Channel(8))
        );
        assert_eq!(
            DeepLink::parse("anixart://article?id=9"),
            Some(DeepLink::Article(9))
        );
    }

    #[test]
    fn kind_may_come_from_the_path() {
        // Ссылки без двойного слэша разбираются в путь, а не в хост.
        assert_eq!(
            DeepLink::parse("anixart:release?id=42"),
            Some(DeepLink::Release(42))
        );
    }

    #[test]
    fn case_of_the_kind_does_not_matter() {
        assert_eq!(
            DeepLink::parse("anixart://Release?id=1"),
            Some(DeepLink::Release(1))
        );
    }

    #[test]
    fn rejects_foreign_and_malformed_links() {
        for raw in [
            "https://anixart.tv/release/1",
            "anixart://release",
            "anixart://release?id=",
            "anixart://release?id=не-число",
            "anixart://release?id=0",
            "anixart://release?id=-5",
            "anixart://unknown?id=1",
            "совсем не ссылка",
            "",
        ] {
            assert_eq!(DeepLink::parse(raw), None, "принято: {raw}");
        }
    }

    #[test]
    fn finds_the_link_among_command_line_arguments() {
        let args = ["/path/to/anixapp", "--flag", "anixart://release?id=17052"];
        assert_eq!(DeepLink::from_args(args), Some(DeepLink::Release(17052)));
        assert_eq!(DeepLink::from_args(["/path/to/anixapp"]), None);
    }

    #[test]
    fn serializes_for_the_front_as_kind_and_id() {
        let json = serde_json::to_value(DeepLink::Release(17052)).unwrap();
        assert_eq!(json["kind"], "release");
        assert_eq!(json["id"], 17052);
    }
}
