//! Франшиза: блок над выдачей поиска и окно «текущая часть и соседи» на
//! странице релиза (`docs/ux/V11.md`, № 1 и № 14).
//!
//! Обе команды — не передатчики: одна собирает годы франшизы из её списка,
//! другая ищет в нём открытый релиз. Где релиз стоит в истории и какие части
//! показать рядом, решает ядро (ADR-002): превью из ответа релиза
//! (`related_releases`) — всегда первые три части франшизы, и у десятой части
//! «Наруто» среди них нет ни её самой, ни её соседей.

use std::ops::Range;
use std::sync::Arc;

use anix_api::{Client, Release};
use serde::Serialize;
use tauri::State;

use super::error::BridgeError;
use crate::state::App;

/// Сколько страниц франшизы просматриваем в поисках открытого релиза:
/// 12 × 25 = 300 частей. Длиннее франшиз в каталоге нет, а предел нужен,
/// чтобы сбой пагинации не превратился в бесконечный обход.
const MAX_PAGES: i64 = 12;

/// Размер страницы `related/{id}/{page}` (`docs/API.md`).
const PAGE_SIZE: i64 = 25;

/// Сколько строк в окне на странице релиза: текущая часть и две соседние.
const WINDOW: usize = 3;

/// Франшиза над выдачей поиска: имя, число релизов и постеры веера.
#[derive(Debug, Clone, Serialize)]
pub struct FranchiseHit {
    pub id: i64,
    pub name: String,
    pub count: i64,
    /// До трёх постеров первых частей — прямые ссылки, как `Release.image`:
    /// во фронте они идут через прокси картинок.
    pub images: Vec<String>,
}

/// Годы франшизы: первой и последней части. `None` — список не ответил
/// или годы в нём не заполнены.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FranchiseYears {
    pub first: Option<i32>,
    pub last: Option<i32>,
}

/// Франшиза, которую сервер относит к запросу, — или `null`.
///
/// Один запрос (`search/releases/0` с `API-Version: v2`), ровно столько же,
/// сколько стоит сама выдача: фронт ждёт их вместе, и строка франшизы
/// встаёт разом с выдачей. Годы — отдельной командой [`franchise_years`]:
/// им нужен список франшизы, а держать ради них строку незачем.
#[tauri::command]
pub async fn search_franchise(
    app: State<'_, Arc<App>>,
    query: String,
) -> Result<Option<FranchiseHit>, BridgeError> {
    let api = app.api().await;
    let Some(franchise) = api.search_franchise(query.trim()).await? else {
        return Ok(None);
    };
    // Франшиза из одного релиза — не франшиза: строка вела бы на сам релиз.
    if franchise.release_count < 2 {
        return Ok(None);
    }
    Ok(Some(FranchiseHit {
        id: franchise.id,
        name: franchise.name_ru.unwrap_or_default(),
        count: franchise.release_count,
        images: franchise.images.into_iter().take(WINDOW).collect(),
    }))
}

/// Годы первой и последней части франшизы из `count` релизов.
///
/// Сбой списка — не ошибка команды: строка франшизы остаётся без лет.
#[tauri::command]
pub async fn franchise_years(
    app: State<'_, Arc<App>>,
    franchise_id: i64,
    count: i64,
) -> Result<FranchiseYears, BridgeError> {
    let api = app.api().await;
    let (first, last) = years(&api, franchise_id, count).await;
    Ok(FranchiseYears { first, last })
}

/// Годы по первой и последней страницам списка.
async fn years(api: &Client, franchise_id: i64, count: i64) -> (Option<i32>, Option<i32>) {
    let last_page = (count - 1).max(0) / PAGE_SIZE;
    let mut pages = vec![0];
    if last_page > 0 {
        pages.push(last_page);
    }
    let mut found = Vec::new();
    for page in pages {
        match api.related(franchise_id, page).await {
            Ok(answer) => found.extend(answer.content.iter().filter_map(year_of)),
            Err(_) => return (None, None),
        }
    }
    year_span(&found)
}

/// Год релиза числом. В ответе это строка, и бывает пустой.
fn year_of(release: &Release) -> Option<i32> {
    release
        .year
        .as_deref()
        .and_then(|year| year.trim().parse::<i32>().ok())
        .filter(|year| *year > 1900)
}

/// Самый ранний и самый поздний год. Не «первый и последний по списку»:
/// порядок списка — порядок выхода, но спешлы в нём встречаются не на месте.
fn year_span(years: &[i32]) -> (Option<i32>, Option<i32>) {
    (years.iter().copied().min(), years.iter().copied().max())
}

/// Окно франшизы вокруг открытого релиза.
#[derive(Debug, Clone, Serialize)]
pub struct FranchiseWindow {
    /// До трёх частей по порядку выхода: текущая и соседи.
    pub releases: Vec<Release>,
    /// Место первой из них во франшизе, с нуля: больше нуля — выше есть
    /// части, и линия шкалы уходит вверх.
    pub start: usize,
    /// Сколько частей всего.
    pub total: i64,
    /// Нашёлся ли открытый релиз в списке. Нет — отдаём начало франшизы,
    /// и «Вы здесь» фронт не ставит.
    pub found: bool,
}

/// Текущая часть и её соседи по франшизе.
///
/// Идём по страницам списка, пока не найдём релиз и не наберём соседа после
/// него: «следующая часть» может лежать уже на другой странице.
#[tauri::command]
pub async fn franchise_window(
    app: State<'_, Arc<App>>,
    franchise_id: i64,
    release_id: i64,
) -> Result<FranchiseWindow, BridgeError> {
    let api = app.api().await;
    let mut list: Vec<Release> = Vec::new();
    let mut total = 0;
    for page in 0..MAX_PAGES {
        let answer = api.related(franchise_id, page).await?;
        total = total.max(answer.total_count);
        let has_more = answer.has_more && !answer.content.is_empty();
        list.extend(answer.content);
        let index = list.iter().position(|release| release.id == release_id);
        // Хватит, когда за найденным есть сосед (а у первой части — два).
        if !has_more || index.is_some_and(|index| list.len() >= (index + 2).max(WINDOW)) {
            break;
        }
    }
    let index = list.iter().position(|release| release.id == release_id);
    let range = window(list.len(), index.unwrap_or(0));
    let start = range.start;
    // `total_count` у этого списка честный, но страхуемся числом увиденного.
    let total = total.max(list.len() as i64);
    Ok(FranchiseWindow {
        releases: list.drain(range).collect(),
        start,
        total,
        found: index.is_some(),
    })
}

/// Какие строки показать: текущая и по одной с каждой стороны; у края окно
/// сдвигается внутрь, чтобы строк осталось три.
fn window(len: usize, index: usize) -> Range<usize> {
    let end = (index.saturating_sub(1) + WINDOW).min(len);
    end.saturating_sub(WINDOW)..end
}

#[cfg(test)]
mod tests {
    use super::{window, year_span};

    #[test]
    fn window_keeps_the_current_part_between_its_neighbours() {
        // Середина: предыдущая, текущая, следующая.
        assert_eq!(window(27, 9), 8..11);
        // Первая часть: она и две следующие.
        assert_eq!(window(27, 0), 0..3);
        // Вторая — окно ещё у начала.
        assert_eq!(window(27, 1), 0..3);
        // Последняя: две предыдущие и она.
        assert_eq!(window(27, 26), 24..27);
    }

    #[test]
    fn window_of_a_short_franchise_is_the_whole_franchise() {
        assert_eq!(window(2, 0), 0..2);
        assert_eq!(window(2, 1), 0..2);
        assert_eq!(window(3, 2), 0..3);
        assert_eq!(window(0, 0), 0..0);
    }

    #[test]
    fn years_span_the_earliest_and_the_latest() {
        // Спешл 2022 года стоит в списке «Наруто» раньше сериала 2017-го.
        assert_eq!(
            year_span(&[2002, 2003, 2022, 2017]),
            (Some(2002), Some(2022))
        );
        assert_eq!(year_span(&[2016]), (Some(2016), Some(2016)));
        assert_eq!(year_span(&[]), (None, None));
    }
}
