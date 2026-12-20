//! Эндпоинты.
//!
//! Покрыта цепочка «релиз → озвучки → источники → серии» — та, что доводит
//! до ссылки на видеохост. Остальные 280 эндпоинтов добавляются по мере
//! появления экранов, которым они нужны.

use serde::{Deserialize, Serialize};

use crate::client::{Body, Client, Request};
use crate::error::ApiError;
use crate::jackson;
use crate::models::{Episode, Franchise, Page, Release, Source, Voiceover};

#[derive(Deserialize)]
struct ReleaseResponse {
    release: Option<Release>,
}

#[derive(Deserialize)]
struct VoiceoversResponse {
    #[serde(default)]
    types: Vec<Voiceover>,
}

#[derive(Deserialize)]
struct SourcesResponse {
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Deserialize)]
struct EpisodesResponse {
    #[serde(default)]
    episodes: Vec<Episode>,
}

#[derive(Deserialize)]
struct WatchedResponse {
    #[serde(default)]
    sources: Vec<WatchedSource>,
}

/// Просмотренные серии одного источника — запись ответа `episode/watched`.
///
/// Форма — по dex оригинала 11 (`EpisodeWatchedResponse.WatchedSource`):
/// релиз, источник и номера серий, отмеченных просмотренными. Источник, у
/// которого отметок нет, в ответ не попадает — оригинал читает отсутствие
/// как «ничего не просмотрено» (`WatchSync`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchedSource {
    pub release_id: i64,
    pub source_id: i64,
    #[serde(default)]
    pub positions: Vec<i32>,
}

/// Сколько релизов оригинал кладёт в один запрос `episode/watched`
/// (`WatchSync`: список режется пачками по 50).
const WATCHED_BATCH: usize = 50;

fn watched_batches(release_ids: &[i64]) -> Vec<String> {
    // Повторы незачем слать, а порядок сохраняем: от него зависит ключ
    // запроса в кассете.
    let mut unique: Vec<i64> = Vec::with_capacity(release_ids.len());
    for id in release_ids {
        if !unique.contains(id) {
            unique.push(*id);
        }
    }
    unique
        .chunks(WATCHED_BATCH)
        .map(|chunk| {
            chunk
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect()
}

/// `code`, которым API отвечает на несуществующий релиз.
const CODE_NOT_FOUND: i32 = 2;

/// По какому полю искать. Это **поле**, а не область: выдача всегда состоит
/// из релизов, меняется лишь то, с чем сверяется запрос.
///
/// Значения сняты с живого API (замер 2026-09-10): «MAPPA» находится только
/// при `Studio`, «Наруто» — только при `Title`, «Хадзимэ Исаяма» — только при
/// `Author`. Пятого значения нет: `searchBy: 4` отвечает пустой страницей.
/// Оригинальное приложение v10 селектор не показывает и всегда шлёт `Title`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub enum SearchBy {
    #[default]
    Title,
    Studio,
    Director,
    Author,
}

impl SearchBy {
    fn code(self) -> i32 {
        match self {
            Self::Title => 0,
            Self::Studio => 1,
            Self::Director => 2,
            Self::Author => 3,
        }
    }
}

impl Client {
    /// Релиз по идентификатору. `Ok(None)` — релиза нет, а не ошибка.
    pub async fn release(&self, id: i64) -> Result<Option<Release>, ApiError> {
        match self
            .call::<ReleaseResponse>(Request::get(format!("release/{id}")))
            .await
        {
            Ok(response) => Ok(response.release),
            Err(err) if err.code() == Some(CODE_NOT_FOUND) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Случайный релиз.
    pub async fn random_release(&self) -> Result<Option<Release>, ApiError> {
        let response: ReleaseResponse = self.call(Request::get("release/random")).await?;
        Ok(response.release)
    }

    /// Справочник озвучек — единственный, который отдаёт сеть.
    ///
    /// Остальные (жанры, студии, страны) эндпоинтов не имеют и лежат
    /// константами в [`crate::dictionaries`].
    pub async fn voiceover_types(&self) -> Result<Vec<Voiceover>, ApiError> {
        #[derive(serde::Deserialize)]
        struct Response {
            #[serde(default = "Vec::new")]
            types: Vec<Voiceover>,
        }
        let response: Response = self.call(Request::get("type/all")).await?;
        Ok(response.types)
    }

    /// Озвучки релиза.
    pub async fn voiceovers(&self, release_id: i64) -> Result<Vec<Voiceover>, ApiError> {
        let response: VoiceoversResponse = self
            .call(Request::get(format!("episode/{release_id}")))
            .await?;
        Ok(response.types)
    }

    /// Источники видео для озвучки.
    pub async fn sources(
        &self,
        release_id: i64,
        voiceover_id: i64,
    ) -> Result<Vec<Source>, ApiError> {
        let mut response: SourcesResponse = self
            .call(Request::get(format!("episode/{release_id}/{voiceover_id}")))
            .await?;
        // Второй и последующие источники ссылаются на озвучку номером, а не объектом.
        jackson::expand_backrefs(&mut response.sources, |source| &mut source.voiceover);
        Ok(response.sources)
    }

    /// Поиск релизов. Страницы считаются с нуля.
    ///
    /// Ходит без `API-Version: v2`: с ним ответ теряет пагинацию.
    pub async fn search_releases(
        &self,
        query: &str,
        by: SearchBy,
        page: i64,
    ) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::post(
                format!("search/releases/{page}"),
                Body::Json(serde_json::json!({
                    "query": query,
                    "searchBy": by.code(),
                })),
            ),
            page,
        )
        .await
    }

    /// Франшиза, которую сервер сам относит к запросу, — блок над выдачей
    /// поиска у оригинала (`ReleaseSearchResponse.related`, `item_search_related`).
    ///
    /// Тот же `search/releases/0`, но с `API-Version: v2`: с заголовком ответ
    /// меняет форму на `{releases, related}` и теряет пагинацию, поэтому саму
    /// выдачу по-прежнему берёт [`Client::search_releases`], а отсюда нужен
    /// только `related` — имя, число релизов и три постера (`images`).
    /// Сверено по dex 11 и живым запросом 2026-12-19: по «наруто» приходит
    /// `id: 267`, `release_count: 27`. Нет франшизы — `related: null`.
    pub async fn search_franchise(&self, query: &str) -> Result<Option<Franchise>, ApiError> {
        #[derive(Deserialize)]
        struct Response {
            #[serde(default)]
            related: Option<Franchise>,
        }
        let response: Response = self
            .call(
                Request::post(
                    "search/releases/0",
                    Body::Json(serde_json::json!({
                        "query": query,
                        "searchBy": SearchBy::Title.code(),
                    })),
                )
                .api_v2(),
            )
            .await?;
        Ok(response.related.filter(Franchise::is_real))
    }

    /// Ставит оценку релизу: 1..5. Повторный вызов заменяет прежнюю.
    ///
    /// Требует токена. Значение вне диапазона API не проверяет, поэтому
    /// проверяем сами: чужая единица в базе — не то, что чинится обратно.
    pub async fn vote_release(&self, release_id: i64, vote: u8) -> Result<(), ApiError> {
        let vote = vote.clamp(1, 5);
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "release/vote/add/{release_id}/{vote}"
            )))
            .await?;
        Ok(())
    }

    /// Снимает свою оценку с релиза.
    pub async fn delete_release_vote(&self, release_id: i64) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!("release/vote/delete/{release_id}")))
            .await?;
        Ok(())
    }

    /// Релизы одной франшизы. `franchise_id` — это `release.related.id`,
    /// а **не** идентификатор релиза: у обоих одно пространство номеров, и
    /// подстановка не того даёт чужую, но правдоподобную выдачу.
    ///
    /// Ходит с `API-Version: v2`: без заголовка сервер отдаёт те же 76 полей,
    /// но с пустым `description` (замер 2026-09-12), а описание — половина
    /// карточки связанного релиза.
    pub async fn related(&self, franchise_id: i64, page: i64) -> Result<Page<Release>, ApiError> {
        self.call_page(
            Request::get(format!("related/{franchise_id}/{page}")).api_v2(),
            page,
        )
        .await
    }

    /// Отмечает просмотренной одну серию (`position`) или все серии
    /// источника (`None`) — `POST episode/watch/…` оригинала. Нужен вход.
    pub async fn watch_episodes(
        &self,
        release_id: i64,
        source_id: i64,
        position: Option<i32>,
    ) -> Result<(), ApiError> {
        let path = match position {
            Some(position) => format!("episode/watch/{release_id}/{source_id}/{position}"),
            None => format!("episode/watch/{release_id}/{source_id}"),
        };
        let _: serde_json::Value = self
            .call(Request::post(path, Body::Form(Vec::new())))
            .await?;
        Ok(())
    }

    /// Снимает отметку с одной серии или со всех — `POST episode/unwatch/…`.
    pub async fn unwatch_episodes(
        &self,
        release_id: i64,
        source_id: i64,
        position: Option<i32>,
    ) -> Result<(), ApiError> {
        let path = match position {
            Some(position) => format!("episode/unwatch/{release_id}/{source_id}/{position}"),
            None => format!("episode/unwatch/{release_id}/{source_id}"),
        };
        let _: serde_json::Value = self
            .call(Request::post(path, Body::Form(Vec::new())))
            .await?;
        Ok(())
    }

    /// Отметки просмотра сразу по нескольким релизам —
    /// `GET episode/watched?release_ids=1,2,3` оригинала 11.
    ///
    /// **Требует токена**: анонимно приезжает `code: 401` (замер
    /// 2026-12-19). Отвечает по источникам: у релиза столько записей,
    /// в скольких источниках у человека есть отметки. Запросы режутся
    /// пачками по 50 релизов, как в оригинале; пустой список в сеть не идёт.
    pub async fn watched_episodes(
        &self,
        release_ids: &[i64],
    ) -> Result<Vec<WatchedSource>, ApiError> {
        let mut found = Vec::new();
        for batch in watched_batches(release_ids) {
            let response: WatchedResponse = self
                .call(Request::get("episode/watched").query("release_ids", batch))
                .await?;
            found.extend(response.sources);
        }
        Ok(found)
    }

    /// Серии для пары «озвучка + источник».
    pub async fn episodes(
        &self,
        release_id: i64,
        voiceover_id: i64,
        source_id: i64,
    ) -> Result<Vec<Episode>, ApiError> {
        let response: EpisodesResponse = self
            .call(Request::get(format!(
                "episode/{release_id}/{voiceover_id}/{source_id}"
            )))
            .await?;
        Ok(response.episodes)
    }

    /// Серия начата: запись в историю и отметка «просмотрено» — как делает
    /// оригинал при старте серии (`SwiftPlayerPresenter`, `onEpisode`:
    /// `history/add`, затем `episode/watch`). Отметка при старте, а не в
    /// конце — решение пользователя (`docs/PLAYER.md`, вопрос 1): иначе она
    /// разойдётся с мобильным приложением на том же аккаунте.
    ///
    /// Нужен токен: без него API отвечает отказом.
    pub async fn record_episode_start(
        &self,
        release_id: i64,
        source_id: i64,
        position: i32,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .call(Request::get(format!(
                "history/add/{release_id}/{source_id}/{position}"
            )))
            .await?;
        let _: serde_json::Value = self
            .call(Request::post(
                format!("episode/watch/{release_id}/{source_id}/{position}"),
                Body::Form(Vec::new()),
            ))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod watched_tests {
    use super::*;

    #[test]
    fn watched_answer_lists_positions_per_source() {
        // Форма по dex оригинала 11 (`EpisodeWatchedResponse`): живого ответа
        // нет — эндпоинт требует входа. У релиза 17052 отметки в двух
        // источниках, у источника без `positions` список пуст.
        let raw = r#"{
            "code": 0,
            "sources": [
                {"release_id": 17052, "source_id": 7, "positions": [1, 2, 3]},
                {"release_id": 17052, "source_id": 12, "positions": [1]},
                {"release_id": 609, "source_id": 3}
            ]
        }"#;
        let answer: WatchedResponse = serde_json::from_str(raw).unwrap();
        assert_eq!(answer.sources.len(), 3);
        assert_eq!(
            answer.sources[0],
            WatchedSource {
                release_id: 17052,
                source_id: 7,
                positions: vec![1, 2, 3]
            }
        );
        assert!(answer.sources[2].positions.is_empty());

        // Отметок нет вовсе — списка в ответе может не быть.
        let empty: WatchedResponse = serde_json::from_str(r#"{"code": 0}"#).unwrap();
        assert!(empty.sources.is_empty());
    }

    #[test]
    fn watched_request_goes_in_batches_of_fifty() {
        assert!(
            watched_batches(&[]).is_empty(),
            "пустой список в сеть не идёт"
        );
        assert_eq!(watched_batches(&[4, 25, 4, 379]), ["4,25,379"]);

        let many: Vec<i64> = (1..=120).collect();
        let batches = watched_batches(&many);
        assert_eq!(batches.len(), 3);
        assert_eq!(batches[0].split(',').count(), 50);
        assert_eq!(batches[2].split(',').count(), 20);
        assert!(batches[1].starts_with("51,") && batches[1].ends_with(",100"));
    }
}
