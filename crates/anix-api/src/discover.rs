//! Обзор и расписание: то, что наполняется само и всегда.
//!
//! Замеры 2026-09-06: `/discover/interesting` отдаёт 24 баннера,
//! `/discover/discussing` — 5 релизов, `/discover/watching/{page}` — 25.
//! Расписание (`/schedule`) — семь списков по дням недели, всегда непустых.
//!
//! Рекомендации (`/discover/recommendations`) требуют токена: без него
//! приезжает `code: 401`. Пустую полку показывать нечем, поэтому решение
//! «звать или нет» принимает вызывающий, а не этот модуль.

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::client::{Body, Client, Request};
use crate::collections::Collection;
use crate::comments::Comment;
use crate::error::ApiError;
use crate::jackson::Ref;
use crate::models::{Page, Release};

/// Баннер витрины: картинка, подпись и то, куда он ведёт.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interesting {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Готовая ссылка на баннер.
    #[serde(default)]
    pub image: Option<String>,
    /// Вид перехода. 1 — релиз; остальные значения в выдаче не встречались,
    /// и придумывать им поведение мы не станем.
    #[serde(default)]
    pub r#type: i32,
    /// Куда ведёт. При `type == 1` это идентификатор релиза, строкой.
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub is_hidden: bool,
}

impl Interesting {
    /// Идентификатор релиза, если баннер ведёт на релиз.
    pub fn release_id(&self) -> Option<i64> {
        if self.r#type != 1 {
            return None;
        }
        self.action.as_deref()?.parse().ok()
    }
}

/// Расписание по дням недели. Порядок полей — порядок показа.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Schedule {
    #[serde(default)]
    pub monday: Vec<Release>,
    #[serde(default)]
    pub tuesday: Vec<Release>,
    #[serde(default)]
    pub wednesday: Vec<Release>,
    #[serde(default)]
    pub thursday: Vec<Release>,
    #[serde(default)]
    pub friday: Vec<Release>,
    #[serde(default)]
    pub saturday: Vec<Release>,
    #[serde(default)]
    pub sunday: Vec<Release>,
}

impl Schedule {
    /// Дни в порядке недели вместе с их содержимым.
    pub fn days(&self) -> [(&'static str, &[Release]); 7] {
        [
            ("monday", &self.monday),
            ("tuesday", &self.tuesday),
            ("wednesday", &self.wednesday),
            ("thursday", &self.thursday),
            ("friday", &self.friday),
            ("saturday", &self.saturday),
            ("sunday", &self.sunday),
        ]
    }
}

/// Номер страницы, с которым оригинал просит рекомендации.
const RECOMMENDATIONS_PAGE: i64 = -1;

/// «Ещё ничего не показывали»: с этим значением оригинал 11 просит
/// `discover/hub` в первый раз (`DiscoverPresenter`, оба счётчика −1).
pub const HUB_FIRST_PAGE: i64 = -1;

/// «Обзор» одним ответом — `GET discover/hub` оригинала 11 (замер
/// 2026-12-19). Шесть блоков главной: баннеры, рекомендации, «Смотрят»,
/// «Обсуждают», коллекции недели, комментарии недели.
///
/// Состав блоков тот же, что у отдельных эндпоинтов: в тот же момент
/// `discussing`, `watching`, `collections` и `comments` совпали с
/// `discover/discussing`, `discover/watching/0`, `collection/all/-1` и
/// `discover/comments` запись в запись, баннеры — тем же набором в другом
/// порядке (сервер их тасует на каждый запрос).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Hub {
    /// Баннеры витрины, уже без скрытых.
    pub interesting: Vec<Interesting>,
    /// Личные рекомендации. Без токена список пуст, а не `401`.
    pub recommendations: Vec<Release>,
    /// Что показано из рекомендаций: это значение оригинал шлёт следующим
    /// `recommendations_previous_page`. Без токена −1.
    pub recommendations_page: i64,
    /// «Смотрят сейчас» — первая страница, 25 релизов.
    pub watching: Vec<Release>,
    /// «Обсуждают» — пять релизов.
    pub discussing: Vec<Release>,
    /// Коллекции недели — пять подборок.
    pub collections: Vec<Collection>,
    /// Что показано из коллекций — следующий `collections_previous_page`.
    pub collections_page: i64,
    /// Сколько страниц у коллекций недели. В замере — ноль, как и
    /// `total_page_count` у `collection/all/-1`.
    pub collections_page_count: i64,
    /// Комментарии недели — десять записей, релиз у каждой раскрыт.
    pub comments: Vec<Comment>,
}

/// Ответ `discover/hub` как он приходит.
///
/// Списки релизов читаются через [`Ref`]: `@id` Jackson считает на весь
/// документ (в замере — баннеры 1–16, «Смотрят» 17–41, «Обсуждают» 42–46,
/// коллекции 47–51, релизы комментариев с 52), и релиз, встретившийся
/// раньше, вправе приехать во втором блоке голым числом. В замере так
/// схлопывались только релизы внутри комментариев, но полагаться на это
/// нельзя: один схлопнутый релиз в «Обсуждают» уронил бы разбор всего
/// «Обзора».
#[derive(Deserialize)]
struct RawHub {
    #[serde(default, deserialize_with = "null_as_empty")]
    interesting: Vec<Interesting>,
    #[serde(default, deserialize_with = "null_as_empty")]
    recommendations: Vec<Ref<Release>>,
    #[serde(default = "first_page")]
    recommendations_page: i64,
    #[serde(default, deserialize_with = "null_as_empty")]
    watching: Vec<Ref<Release>>,
    #[serde(default, deserialize_with = "null_as_empty")]
    discussing: Vec<Ref<Release>>,
    #[serde(default, deserialize_with = "null_as_empty")]
    collections: Vec<Collection>,
    #[serde(default = "first_page")]
    collections_page: i64,
    #[serde(default)]
    collections_page_count: i64,
    #[serde(default, deserialize_with = "null_as_empty")]
    comments: Vec<Comment>,
}

fn first_page() -> i64 {
    HUB_FIRST_PAGE
}

/// `null` на месте списка — пустой список: оригинал читает блоки хаба с
/// `@JsonSetter(nulls = Nulls.AS_EMPTY)`.
fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

impl From<RawHub> for Hub {
    fn from(raw: RawHub) -> Self {
        // Таблица одна на весь документ, а блоки идут в том порядке, в
        // каком их пишет сервер: объект целиком всегда раньше ссылки на него.
        let mut seen: BTreeMap<u64, Release> = BTreeMap::new();
        let mut inline = |list: Vec<Ref<Release>>| -> Vec<Release> {
            list.into_iter()
                .filter_map(|entry| match entry {
                    Ref::Inline(release) => {
                        if release.json_id != 0 {
                            seen.insert(release.json_id, (*release).clone());
                        }
                        Some(*release)
                    }
                    // Ссылка в никуда — релиза нет, и карточку из неё не
                    // собрать: пропускаем запись, а не весь блок.
                    Ref::Backref(id) => seen.get(&id).cloned(),
                })
                .collect()
        };
        let recommendations = inline(raw.recommendations);
        let watching = inline(raw.watching);
        let discussing = inline(raw.discussing);

        let mut comments = raw.comments;
        for comment in &mut comments {
            match &mut comment.release {
                Some(Ref::Inline(release)) => {
                    if release.json_id != 0 {
                        seen.insert(release.json_id, (**release).clone());
                    }
                }
                Some(slot) => {
                    if let Some(found) = slot.backref().and_then(|id| seen.get(&id)) {
                        *slot = Ref::Inline(Box::new(found.clone()));
                    }
                }
                None => {}
            }
        }

        Self {
            // Скрытые баннеры отбираем здесь же, где и у `interesting()`.
            interesting: raw
                .interesting
                .into_iter()
                .filter(|banner| !banner.is_hidden)
                .collect(),
            recommendations,
            recommendations_page: raw.recommendations_page,
            watching,
            discussing,
            collections: raw.collections,
            collections_page: raw.collections_page,
            collections_page_count: raw.collections_page_count,
            comments,
        }
    }
}

impl Client {
    /// «Обзор» одним запросом — `GET discover/hub` (оригинал 11).
    ///
    /// Токена не требует: без него рекомендации приходят пустыми. Оба
    /// параметра — «что уже показывали», как у отдельных эндпоинтов;
    /// первый раз — [`HUB_FIRST_PAGE`], дальше — `recommendations_page` и
    /// `collections_page` прошлого ответа.
    pub async fn discover_hub(
        &self,
        recommendations_previous_page: i64,
        collections_previous_page: i64,
    ) -> Result<Hub, ApiError> {
        let raw: RawHub = self
            .call(
                Request::get("discover/hub")
                    .query(
                        "recommendations_previous_page",
                        recommendations_previous_page,
                    )
                    .query("collections_previous_page", collections_previous_page),
            )
            .await?;
        Ok(raw.into())
    }

    /// Баннеры витрины.
    pub async fn interesting(&self) -> Result<Vec<Interesting>, ApiError> {
        let page: Page<Interesting> = self
            .call_page(
                Request::post("discover/interesting", Body::Json(serde_json::json!({}))),
                0,
            )
            .await?;
        // Скрытые баннеры сервер всё равно присылает — отбираем здесь,
        // чтобы фронт не гадал, что значит `is_hidden`.
        Ok(page
            .content
            .into_iter()
            .filter(|banner| !banner.is_hidden)
            .collect())
    }

    /// Что сейчас обсуждают.
    pub async fn discussing(&self) -> Result<Vec<Release>, ApiError> {
        let page: Page<Release> = self
            .call_page(
                Request::post("discover/discussing", Body::Json(serde_json::json!({}))),
                0,
            )
            .await?;
        Ok(page.content)
    }

    /// Что сейчас смотрят.
    pub async fn watching_now(&self, page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("discover/watching/{page}"),
                Body::Json(serde_json::json!({})),
            ),
            page,
        )
        .await
    }

    /// Комментарии недели: десять записей, каждая со своего релиза.
    ///
    /// Токена не требует. Релиз схлопывается в обратную ссылку Jackson,
    /// когда два комментария пришли с одного тайтла, — раскрываем, иначе
    /// карточка осталась бы без релиза.
    pub async fn comments_week(&self) -> Result<Vec<Comment>, ApiError> {
        let mut page: Page<Comment> = self
            .call_page(
                Request::post("discover/comments", Body::Json(serde_json::json!({}))),
                0,
            )
            .await?;
        crate::comments::expand_releases(&mut page.content);
        Ok(page.content)
    }

    /// Личные рекомендации. **Требует токена**: без него `code: 401`.
    ///
    /// Просим их ровно так, как оригинал (`DiscoverPresenter`): номер
    /// страницы в пути — минус первый, а в `previous_page` уходит то, что
    /// уже показали, чтобы сервер не повторялся. Что значит минус первая и
    /// как отсюда получить вторую страницу, установить не удалось — без
    /// токена эндпоинт молчит, а токена у нас нет.
    pub async fn recommendations(&self, previous_page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("discover/recommendations/{RECOMMENDATIONS_PAGE}"),
                Body::Json(serde_json::json!({})),
            )
            .query("previous_page", previous_page),
            previous_page.max(0),
        )
        .await
    }

    /// Расписание выхода серий. Один запрос без параметров и без токена.
    pub async fn schedule(&self) -> Result<Schedule, ApiError> {
        self.call(Request::get("schedule")).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_points_at_a_release() {
        // Урезанный ответ `/discover/interesting`, замер 2026-09-06.
        let raw = r#"{
            "id": 8013043, "title": "Расхититель гробниц",
            "description": "Приключения", "image": "https://s3.anixmirai.com/banner/x",
            "type": 1, "action": "19951", "is_hidden": false
        }"#;
        let banner: Interesting = serde_json::from_str(raw).unwrap();
        assert_eq!(banner.release_id(), Some(19951));
    }

    #[test]
    fn unknown_banner_kind_leads_nowhere() {
        // Придумывать поведение неизвестному виду перехода нельзя: кнопка,
        // которая ведёт не туда, хуже кнопки, которой нет.
        let raw = r#"{"id": 1, "type": 7, "action": "19951"}"#;
        let banner: Interesting = serde_json::from_str(raw).unwrap();
        assert_eq!(banner.release_id(), None);
    }

    #[test]
    fn hub_resolves_backrefs_across_blocks() {
        // Форма ответа `discover/hub`, замер 2026-12-19, урезано. `@id`
        // сквозной на документ: второй комментарий ссылается на релиз
        // первого, третий — на релиз из «Смотрят», а в «Обсуждают» релиз
        // из «Смотрят» приехал числом.
        let raw = r#"{
            "code": 0,
            "interesting": [
                {"@id": 1, "id": 8013061, "title": "А", "type": 1, "action": "4", "is_hidden": false},
                {"@id": 2, "id": 8013055, "title": "Б", "type": 1, "action": "25", "is_hidden": true}
            ],
            "recommendations": [],
            "watching": [{"@id": 3, "id": 4}, {"@id": 4, "id": 25}],
            "discussing": [{"@id": 5, "id": 21055}, 4, 99],
            "collections": [{"@id": 6, "id": 366949, "title": "Подборка"}],
            "comments": [
                {"id": 1, "message": "раз", "release": {"@id": 7, "id": 20684}},
                {"id": 2, "message": "два", "release": 7},
                {"id": 3, "message": "три", "release": 3}
            ],
            "recommendations_page": -1,
            "collections_page": 0,
            "collections_page_count": 0
        }"#;
        let hub: Hub = serde_json::from_str::<RawHub>(raw).unwrap().into();

        assert_eq!(hub.interesting.len(), 1, "скрытый баннер отобран");
        assert_eq!(hub.interesting[0].release_id(), Some(4));
        assert!(hub.recommendations.is_empty());
        assert_eq!(hub.recommendations_page, -1);
        let ids = |list: &[Release]| list.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(&hub.watching), [4, 25]);
        // Ссылка 4 раскрыта релизом 25, ссылка в никуда (99) пропущена.
        assert_eq!(ids(&hub.discussing), [21055, 25]);
        assert_eq!(hub.collections.len(), 1);
        assert_eq!(hub.collections_page, 0);
        let releases: Vec<Option<i64>> = hub
            .comments
            .iter()
            .map(|c| c.release.as_ref().and_then(Ref::get).map(|r| r.id))
            .collect();
        assert_eq!(releases, [Some(20684), Some(20684), Some(4)]);
    }

    #[test]
    fn hub_survives_missing_and_null_blocks() {
        // Оригинал читает блоки с `Nulls.AS_EMPTY`, а счётчики страниц по
        // умолчанию у него −1.
        let raw = r#"{"code": 0, "interesting": null, "comments": null}"#;
        let hub: Hub = serde_json::from_str::<RawHub>(raw).unwrap().into();
        assert!(hub.interesting.is_empty() && hub.comments.is_empty());
        assert!(hub.watching.is_empty() && hub.collections.is_empty());
        assert_eq!(hub.recommendations_page, HUB_FIRST_PAGE);
        assert_eq!(hub.collections_page, HUB_FIRST_PAGE);
    }

    #[test]
    fn schedule_keeps_the_week_in_order() {
        let raw = r#"{"monday": [], "sunday": []}"#;
        let schedule: Schedule = serde_json::from_str(raw).unwrap();
        let days: Vec<&str> = schedule.days().iter().map(|(name, _)| *name).collect();
        assert_eq!(days.first(), Some(&"monday"));
        assert_eq!(days.last(), Some(&"sunday"));
    }
}
