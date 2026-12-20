//! Фильтр каталога: `POST /filter/{page}`.
//!
//! На стороне API всё это числа. Наружу отдаём именованные варианты: магические
//! числа в контракте моста превращаются в ошибки, которые видно только глазами.

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::models::{Page, Release};

/// Порядок выдачи.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum FilterSort {
    /// По дате обновления — то, что в приложении называется «Последние».
    LastUpdate,
    Grade,
    Year,
    Popular,
}

impl FilterSort {
    /// Код измерения. Направление прибавляется отдельно: у API восемь
    /// значений, а не четыре — по возрастанию это то же число плюс четыре.
    fn code(self, ascending: bool) -> i32 {
        let dimension = match self {
            Self::LastUpdate => 0,
            Self::Grade => 1,
            Self::Year => 2,
            Self::Popular => 3,
        };
        dimension + if ascending { 4 } else { 0 }
    }
}

/// Как сопоставлять выбранные жанры.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum GenresMode {
    /// Со всеми выбранными.
    #[default]
    All,
    /// Хотя бы с одним.
    Any,
    /// Только без выбранных.
    Exclude,
}

impl GenresMode {
    fn code(self) -> i32 {
        match self {
            Self::All => 0,
            Self::Any => 1,
            Self::Exclude => 2,
        }
    }
}

/// Диапазон с необязательными краями: «от 26», «до 10», «от 13 до 25».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Range {
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub from: Option<i32>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub to: Option<i32>,
}

/// Состояние выхода.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum ReleaseStatus {
    Finished,
    /// Выходит прямо сейчас — «онгоинг».
    Airing,
    Announced,
}

impl ReleaseStatus {
    fn code(self) -> i32 {
        match self {
            Self::Finished => 1,
            Self::Airing => 2,
            Self::Announced => 3,
        }
    }
}

/// Вид произведения.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum ReleaseCategory {
    Series,
    Movie,
    Ova,
    Special,
}

impl ReleaseCategory {
    fn code(self) -> i32 {
        match self {
            Self::Series => 1,
            Self::Movie => 2,
            Self::Ova => 3,
            Self::Special => 6,
        }
    }
}

/// Условия отбора. Пустой фильтр — весь каталог в порядке по умолчанию.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct ReleaseFilter {
    #[serde(default)]
    pub sort: Option<FilterSort>,
    /// По возрастанию. Пара «измерение + направление» даёт восемь значений
    /// поля `sort`, которые API и принимает.
    #[serde(default)]
    pub ascending: bool,
    #[serde(default)]
    pub status: Option<ReleaseStatus>,
    #[serde(default)]
    pub category: Option<ReleaseCategory>,
    /// Страна передаётся русской строкой, а не идентификатором: «Япония».
    /// Это главная ловушка фильтра — см. `docs/API.md`.
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub studio: Option<String>,
    /// Первоисточник: «Манга», «Ранобэ» — строкой из справочника.
    #[serde(default)]
    pub source: Option<String>,
    /// Сезон: 1 зима … 4 осень. Ноль означает «не указан» и не отправляется.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub season: Option<i32>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub start_year: Option<i32>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub end_year: Option<i32>,
    /// Число серий.
    #[serde(default)]
    pub episodes: Range,
    /// Длительность серии в минутах.
    #[serde(default)]
    pub duration: Range,
    /// Точные строки из справочника: сервер сравнивает их посимвольно,
    /// и опечатка молча даёт пустую выдачу.
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub genres_mode: GenresMode,
    /// Возрастные рейтинги: 1 — 0+, … 5 — 18+.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number[]"))]
    pub age_ratings: Vec<i32>,
    /// Идентификаторы озвучек из `GET /type/all`.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number[]"))]
    pub types: Vec<i64>,
    /// Исключить то, что лежит в этих списках профиля (1..5).
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number[]"))]
    pub profile_list_exclusions: Vec<i32>,
}

impl ReleaseFilter {
    /// Тело запроса. Незаданные условия не отправляем: API трактует
    /// присутствующий ключ как «отобрать по нему».
    fn body(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        if let Some(sort) = self.sort {
            map.insert("sort".into(), sort.code(self.ascending).into());
        }
        if let Some(status) = self.status {
            map.insert("status_id".into(), status.code().into());
        }
        if let Some(category) = self.category {
            map.insert("category_id".into(), category.code().into());
        }
        for (key, value) in [
            ("country", self.country.as_deref()),
            ("studio", self.studio.as_deref()),
            ("source", self.source.as_deref()),
        ] {
            if let Some(value) = value.filter(|text| !text.is_empty()) {
                map.insert(key.into(), value.into());
            }
        }
        for (key, value) in [
            ("season", self.season.filter(|value| *value > 0)),
            ("start_year", self.start_year),
            ("end_year", self.end_year),
            ("episodes_from", self.episodes.from),
            ("episodes_to", self.episodes.to),
            ("episode_duration_from", self.duration.from),
            ("episode_duration_to", self.duration.to),
        ] {
            if let Some(value) = value {
                map.insert(key.into(), value.into());
            }
        }
        if !self.genres.is_empty() {
            map.insert("genres".into(), self.genres.clone().into());
            // Режим отправляем только вместе с жанрами: сам по себе он
            // ничего не отбирает.
            map.insert("genres_mode".into(), self.genres_mode.code().into());
        }
        for (key, values) in [
            ("age_ratings", self.age_ratings.clone()),
            (
                "profile_list_exclusions",
                self.profile_list_exclusions.clone(),
            ),
        ] {
            if !values.is_empty() {
                map.insert(key.into(), values.into());
            }
        }
        if !self.types.is_empty() {
            map.insert("types".into(), self.types.clone().into());
        }
        serde_json::Value::Object(map)
    }
}

impl Client {
    /// Каталог по условиям отбора. Страницы считаются с нуля.
    pub async fn filter_releases(
        &self,
        filter: &ReleaseFilter,
        page: i64,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(format!("filter/{page}"), Body::Json(filter.body())),
            page,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_filter_sends_empty_body() {
        assert_eq!(ReleaseFilter::default().body(), serde_json::json!({}));
    }

    #[test]
    fn conditions_map_to_api_codes() {
        let filter = ReleaseFilter {
            sort: Some(FilterSort::Popular),
            status: Some(ReleaseStatus::Airing),
            category: Some(ReleaseCategory::Movie),
            ..Default::default()
        };
        assert_eq!(
            filter.body(),
            serde_json::json!({ "sort": 3, "status_id": 2, "category_id": 2 })
        );
    }

    #[test]
    fn unset_conditions_are_omitted_not_zeroed() {
        // Ключ со значением 0 означал бы «сортировать по дате», а не «не важно».
        let filter = ReleaseFilter {
            status: Some(ReleaseStatus::Announced),
            ..Default::default()
        };
        let body = filter.body();
        assert_eq!(body, serde_json::json!({ "status_id": 3 }));
        assert!(body.get("sort").is_none());
    }

    #[test]
    fn full_filter_matches_the_measured_contract() {
        let filter = ReleaseFilter {
            sort: Some(FilterSort::Grade),
            ascending: true,
            status: Some(ReleaseStatus::Finished),
            category: Some(ReleaseCategory::Movie),
            country: Some("Япония".into()),
            studio: Some("MAPPA".into()),
            source: Some("Манга".into()),
            season: Some(2),
            start_year: Some(2020),
            end_year: Some(2026),
            episodes: Range {
                from: Some(13),
                to: Some(25),
            },
            duration: Range {
                from: None,
                to: Some(30),
            },
            genres: vec!["экшен".into(), "фэнтези".into()],
            genres_mode: GenresMode::Any,
            age_ratings: vec![4, 5],
            types: vec![7, 9],
            profile_list_exclusions: vec![3],
        };
        let body = filter.body();
        // Сортировка «по оценке, по возрастанию» — это 1 + 4.
        assert_eq!(body["sort"], 5);
        assert_eq!(body["status_id"], 1);
        assert_eq!(body["category_id"], 2);
        assert_eq!(body["country"], "Япония");
        assert_eq!(body["studio"], "MAPPA");
        assert_eq!(body["season"], 2);
        assert_eq!(body["episodes_from"], 13);
        assert_eq!(body["episode_duration_to"], 30);
        assert_eq!(body["genres"], serde_json::json!(["экшен", "фэнтези"]));
        assert_eq!(body["genres_mode"], 1);
        assert_eq!(body["age_ratings"], serde_json::json!([4, 5]));
        assert_eq!(body["types"], serde_json::json!([7, 9]));
        assert_eq!(body["profile_list_exclusions"], serde_json::json!([3]));
        // Нижней границы длительности не задавали — ключа быть не должно.
        assert!(body.get("episode_duration_from").is_none());
    }

    #[test]
    fn genres_mode_travels_only_with_genres() {
        let filter = ReleaseFilter {
            genres_mode: GenresMode::Exclude,
            ..Default::default()
        };
        assert!(
            filter.body().get("genres_mode").is_none(),
            "режим без жанров ничего не отбирает"
        );
    }

    #[test]
    fn named_variants_survive_json_round_trip() {
        // Так фильтр приезжает из фронта.
        let raw = r#"{"sort":"popular","status":"airing","category":null}"#;
        let filter: ReleaseFilter = serde_json::from_str(raw).unwrap();
        assert_eq!(filter.sort, Some(FilterSort::Popular));
        assert_eq!(filter.status, Some(ReleaseStatus::Airing));
        assert_eq!(filter.category, None);
    }
}
