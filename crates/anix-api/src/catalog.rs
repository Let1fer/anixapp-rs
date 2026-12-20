//! Каталог: вкладки и справочники в виде, пригодном для отправки во фронт.
//!
//! Логика каталога живёт здесь, а не в интерфейсе (ADR-002). Фронт получает
//! готовый список вкладок с условиями отбора и готовые справочники — он не
//! знает ни про «страна передаётся русской строкой», ни про то, что у OVA
//! `category_id` равен трём.

use serde::{Deserialize, Serialize};

use crate::dictionaries::{
    AGE_RATINGS, AUDIENCES, CATEGORIES, COUNTRIES, DURATION_BUCKETS, EPISODE_BUCKETS, GENRES,
    SEASONS, SORTS, SOURCES, STATUSES, STUDIOS, THEMES,
};
use crate::filter::{FilterSort, Range, ReleaseCategory, ReleaseFilter, ReleaseStatus};

/// Вкладка каталога: ярлык и условия, с которыми уходит `POST /filter`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogTab {
    pub id: String,
    pub label: String,
    /// Подзаголовок под ярлыком — из оригинального приложения.
    pub subtitle: String,
    pub filter: ReleaseFilter,
    /// Сохранённая пользователем вкладка: её можно переименовать и настроить,
    /// встроенные — нельзя.
    pub custom: bool,
}

impl CatalogTab {
    fn built_in(id: &str, label: &str, subtitle: &str, filter: ReleaseFilter) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            subtitle: subtitle.to_owned(),
            filter,
            custom: false,
        }
    }
}

/// Четыре встроенные вкладки: «Последнее» и три состояния выхода.
///
/// Сортировку вкладки не задают: она одна на весь каталог и приходит из
/// настроек. В оригинале все девять отсортированы по дате обновления, а
/// «Популярное» — отдельный экран.
///
/// **Вкладок по стране и по виду произведения здесь нет** (правка
/// 2026-09-13, замечание пользователя). «Аниме», «Дунхуа», «Фильмы» и
/// «OVA» — это `country` и `category`, то есть ровно два поля панели
/// фильтров, поднятые в полосу вкладок: одно и то же условие задавалось
/// двумя способами, и полоса на телефоне переставала помещаться. Полоса
/// теперь про **состояние выхода**, которого в фильтре одной кнопкой не
/// выбрать, а страна и вид остались там, где им место.
pub fn built_in_tabs() -> Vec<CatalogTab> {
    let status = |status: ReleaseStatus| ReleaseFilter {
        status: Some(status),
        ..Default::default()
    };

    vec![
        CatalogTab::built_in(
            "last",
            "Последнее",
            "Недавно добавленные и обновлённые",
            ReleaseFilter::default(),
        ),
        CatalogTab::built_in(
            "ongoing",
            "Онгоинги",
            "Сериалы, которые выходят сейчас",
            status(ReleaseStatus::Airing),
        ),
        CatalogTab::built_in(
            "announce",
            "Анонсы",
            "Будущие релизы и новинки",
            status(ReleaseStatus::Announced),
        ),
        CatalogTab::built_in(
            "finished",
            "Завершённые",
            "Полностью вышедшие",
            status(ReleaseStatus::Finished),
        ),
    ]
}

/// Вкладка по умолчанию, если в настройках ничего не выбрано.
pub const DEFAULT_TAB: &str = "last";

/// Верхняя граница числа серий у «Онгоингов» в «Популярном».
///
/// Не наша придумка: так отбирает сам оригинал (`TopTabState`: у вкладки
/// со `status_id = 2` выставляются `episodes_from = 1` и `episodes_to = 48`).
/// Смысл — убрать из «популярного сейчас» вечные сериалы на тысячу серий:
/// замер показал, что без этой пары первым приходит релиз 3019, а с ней
/// выдача начинается с сезонных онгоингов.
const POPULAR_ONGOING_EPISODES: Range = Range {
    from: Some(1),
    to: Some(48),
};

/// Вкладки экрана «Популярное» — четыре, в порядке оригинала.
///
/// Это не сортировка каталога, а отдельный экран (`fragment_top_tabs`,
/// заголовок `title_popular`): там свои четыре вкладки — Онгоинги,
/// Завершённые, Фильмы, OVA (`TopFragment`), и у каждой тот же
/// `POST /filter/{page}`, но всегда с `sort = 3` — «сначала популярные».
///
/// Условия живут здесь, а не во фронте: «у OVA `category_id` равен трём» и
/// «у онгоингов серии ограничены сверху» — знание про API (ADR-002).
pub fn popular_tabs() -> Vec<CatalogTab> {
    let popular =
        |status: Option<ReleaseStatus>, category: Option<ReleaseCategory>| ReleaseFilter {
            sort: Some(FilterSort::Popular),
            status,
            category,
            episodes: if status == Some(ReleaseStatus::Airing) {
                POPULAR_ONGOING_EPISODES
            } else {
                Range::default()
            },
            ..Default::default()
        };

    vec![
        CatalogTab::built_in(
            "popular-ongoing",
            "Онгоинги",
            "Самое популярное из выходящего",
            popular(Some(ReleaseStatus::Airing), None),
        ),
        CatalogTab::built_in(
            "popular-finished",
            "Завершённые",
            "Самое популярное из вышедшего",
            popular(Some(ReleaseStatus::Finished), None),
        ),
        CatalogTab::built_in(
            "popular-movies",
            "Фильмы",
            "Самые популярные полнометражные",
            popular(None, Some(ReleaseCategory::Movie)),
        ),
        CatalogTab::built_in(
            "popular-ova",
            "OVA",
            "Самые популярные спешлы и дополнительные эпизоды",
            popular(None, Some(ReleaseCategory::Ova)),
        ),
    ]
}

/// Значение с подписью: то, что во фронте становится пунктом списка.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub value: i32,
}

/// Диапазон с подписью: «От 13 до 25», «До 30 минут».
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bucket {
    pub label: String,
    pub from: Option<i32>,
    pub to: Option<i32>,
}

/// Справочники панели фильтров одним куском.
///
/// Одна команда вместо двенадцати: панель открывается целиком, и дробить
/// её загрузку не на что.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dictionaries {
    pub genres: Vec<String>,
    pub audiences: Vec<String>,
    pub themes: Vec<String>,
    pub studios: Vec<String>,
    pub countries: Vec<String>,
    pub sources: Vec<String>,
    /// Сезоны: индекс равен значению `season`, нулевой — «Неважно».
    pub seasons: Vec<String>,
    /// Возрастные рейтинги: индекс + 1 равен значению в `age_ratings`.
    pub age_ratings: Vec<String>,
    pub episodes: Vec<Bucket>,
    pub duration: Vec<Bucket>,
    pub sorts: Vec<Choice>,
    pub categories: Vec<Choice>,
    pub statuses: Vec<Choice>,
    /// Границы поля «год»: раньше 1917 в базе ничего нет, а верхняя —
    /// текущий год плюс два, потому что анонсы заходят вперёд.
    pub years: (i32, i32),
}

/// Текущий год по системным часам.
///
/// Считается вручную, чтобы не тянуть крейт дат ради одного числа: алгоритм
/// Хиннанта, обратный к «дням от эпохи». Ошибка в один день на границе года
/// ничего не меняет — год нужен только для верхней границы фильтра.
pub fn current_year() -> i32 {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    // Сдвиг эпохи на 1 марта 0000 года: так високосный день оказывается
    // последним в году и вычисление обходится без ветвлений.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    // Месяцы считались от марта: январь и февраль принадлежат следующему году.
    (year + i64::from(month >= 10)) as i32
}

/// Справочники из констант APK. Сети не требует.
pub fn dictionaries(current_year: i32) -> Dictionaries {
    let strings = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect();
    let choices = |values: &[(&str, i32)]| {
        values
            .iter()
            .map(|(label, value)| Choice {
                label: (*label).to_owned(),
                value: *value,
            })
            .collect()
    };
    let buckets = |values: &[(&str, Option<i32>, Option<i32>)]| {
        values
            .iter()
            .map(|(label, from, to)| Bucket {
                label: (*label).to_owned(),
                from: *from,
                to: *to,
            })
            .collect()
    };

    Dictionaries {
        genres: strings(&GENRES),
        audiences: strings(&AUDIENCES),
        themes: strings(&THEMES),
        studios: strings(&STUDIOS),
        countries: strings(&COUNTRIES),
        sources: strings(&SOURCES),
        seasons: strings(&SEASONS),
        age_ratings: strings(&AGE_RATINGS),
        episodes: buckets(&EPISODE_BUCKETS),
        duration: buckets(&DURATION_BUCKETS),
        sorts: choices(&SORTS),
        categories: choices(&CATEGORIES),
        statuses: choices(&STATUSES),
        years: (1917, current_year + 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_carry_the_conditions_from_the_original() {
        let tabs = built_in_tabs();
        assert_eq!(tabs.len(), 4);

        let last = tabs.iter().find(|tab| tab.id == "last").unwrap();
        assert_eq!(
            last.filter,
            ReleaseFilter::default(),
            "«Последнее» без условий"
        );

        let ongoing = tabs.iter().find(|tab| tab.id == "ongoing").unwrap();
        assert_eq!(ongoing.filter.status, Some(ReleaseStatus::Airing));
    }

    /// Полоса вкладок не повторяет панель фильтров.
    ///
    /// «Аниме», «Дунхуа», «Фильмы» и «OVA» задавали `country` и `category` —
    /// два поля, которые и так есть в фильтре одной кнопкой. Вернуть их
    /// значит вернуть два способа задать одно условие и полосу, которая на
    /// телефоне не помещается.
    #[test]
    fn tabs_do_not_duplicate_the_filter_panel() {
        for tab in built_in_tabs() {
            assert!(
                tab.filter.country.is_none(),
                "вкладка «{}» задаёт страну — это поле фильтра",
                tab.label
            );
            assert!(
                tab.filter.category.is_none(),
                "вкладка «{}» задаёт вид произведения — это поле фильтра",
                tab.label
            );
        }
    }

    #[test]
    fn default_tab_exists() {
        assert!(built_in_tabs().iter().any(|tab| tab.id == DEFAULT_TAB));
    }

    #[test]
    fn popular_tabs_are_always_sorted_by_popularity() {
        let tabs = popular_tabs();
        assert_eq!(tabs.len(), 4, "четыре вкладки, как в `TopFragment`");
        assert!(
            tabs.iter()
                .all(|tab| tab.filter.sort == Some(FilterSort::Popular) && !tab.filter.ascending),
            "«Популярное» — это `sort = 3` на всех вкладках"
        );

        let ongoing = tabs.iter().find(|tab| tab.id == "popular-ongoing").unwrap();
        assert_eq!(ongoing.filter.status, Some(ReleaseStatus::Airing));
        // Пара из оригинала: вечные сериалы на тысячу серий из «популярного
        // сейчас» выброшены.
        assert_eq!(ongoing.filter.episodes, POPULAR_ONGOING_EPISODES);

        let ova = tabs.iter().find(|tab| tab.id == "popular-ova").unwrap();
        assert_eq!(ova.filter.category, Some(ReleaseCategory::Ova));
        assert_eq!(
            ova.filter.episodes,
            Range::default(),
            "серии ограничены только у онгоингов"
        );
    }

    #[test]
    fn popular_tab_ids_do_not_clash_with_catalog() {
        // Идентификаторы вкладок попадают в ключи прокрутки и в настройки:
        // совпадение с каталогом молча увело бы одну вкладку на место другой.
        for tab in popular_tabs() {
            assert!(
                !built_in_tabs().iter().any(|other| other.id == tab.id),
                "идентификатор {} уже занят вкладкой каталога",
                tab.id
            );
        }
    }

    #[test]
    fn current_year_is_sane() {
        // Проверяем не конкретное число, а что расчёт не уехал на века:
        // алгоритм легко испортить перестановкой слагаемых.
        let year = current_year();
        assert!((2025..=2100).contains(&year), "год вышел {year}");
    }

    #[test]
    fn dictionaries_match_the_apk_counts() {
        let dictionaries = dictionaries(2026);
        assert_eq!(dictionaries.genres.len(), 17);
        assert_eq!(dictionaries.audiences.len(), 7);
        assert_eq!(dictionaries.themes.len(), 53);
        assert_eq!(dictionaries.studios.len(), 172);
        // Восемь значений сортировки, а не четыре: у каждого измерения
        // два направления.
        assert_eq!(dictionaries.sorts.len(), 8);
        assert_eq!(dictionaries.years, (1917, 2028));
    }
}
