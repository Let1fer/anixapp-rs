//! Модели ответов.
//!
//! Поля выведены из реальных ответов API, а не из типов `anixapi` (ADR-001).
//! Смоделирована рабочая часть, а не всё подряд: в `release` их 76, и большинство —
//! счётчики голосов и цвета плашек, до которых дело дойдёт вместе с экранами.
//! Неизвестные поля serde игнорирует, поэтому модель можно расширять по мере надобности.

use serde::{Deserialize, Serialize};

use crate::bookmarks::BookmarkList;
use crate::jackson::{JsonId, Ref};

/// Словарная пара `{id, name}` — категория, статус и подобное.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Named {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
}

/// Релиз (тайтл).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Release {
    /// Порядковый номер объекта в документе — на него ссылаются повторные
    /// вхождения (см. [`crate::jackson`]). Наружу не отдаётся: за пределами
    /// своего документа он не значит ничего.
    #[serde(rename = "@id", default, skip_serializing)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub json_id: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    #[serde(default)]
    pub title_ru: Option<String>,
    #[serde(default)]
    pub title_original: Option<String>,
    #[serde(default)]
    pub title_alt: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Готовый URL постера. Поле `poster` рядом — только идентификатор.
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub year: Option<String>,
    #[serde(default)]
    pub genres: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub studio: Option<String>,
    #[serde(default)]
    pub category: Option<Named>,
    #[serde(default)]
    pub status: Option<Named>,
    /// Средняя оценка, 0..5.
    #[serde(default)]
    pub grade: f64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_count: i64,
    /// Сколько голосов пришлось на каждую оценку, от единицы к пятёрке.
    /// Из них строится распределение под средней оценкой.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_1_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_2_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_3_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_4_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub vote_5_count: i64,
    /// Своя оценка, 1..5. `None` — не оценивал либо нет входа.
    #[serde(default)]
    pub your_vote: Option<u8>,
    /// У скольких людей релиз лежит в каждом из списков. Из них строится
    /// блок «В списках у людей» на экране релиза.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub watching_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub plan_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub completed_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub hold_on_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub dropped_count: i64,
    #[serde(default)]
    pub episodes_released: Option<i32>,
    #[serde(default)]
    pub episodes_total: Option<i32>,
    /// Длительность серии в минутах.
    #[serde(default)]
    pub duration: Option<i32>,
    #[serde(default)]
    pub is_adult: bool,
    /// Звезда «в избранном». Отдельная сущность API, а не шестой список:
    /// у релиза может быть и список, и звезда одновременно.
    #[serde(default)]
    pub is_favorite: bool,
    /// Флаги запрета. **Держим в структуре, но не используем** (2026-09-06).
    ///
    /// Замеры показали, что данные они не ограничивают: релиз с
    /// `is_tpp_disabled` отдаёт те же озвучки и те же ссылки, что без него,
    /// а само значение зависит от маршрута запроса — через VPN гаснет.
    /// `is_play_disabled` встречается только у анонсов, `is_view_blocked` не
    /// встретился ни разу. Поэтому экран строится на самих данных: пришли
    /// озвучки и серии — показываем, не пришли — объясняем пустоту.
    /// Подробности замеров — в `docs/API.md`.
    #[serde(default)]
    pub is_view_blocked: bool,
    #[serde(default)]
    pub is_play_disabled: bool,
    /// Возрастное ограничение подписью: `0+`, `6+`, `12+`, `16+`, `18+`.
    ///
    /// В ответе это число 1..5, ноль — «не указано». Наружу отдаём подпись,
    /// как и со списком профиля: сопоставление кодов — знание об API, а не
    /// дело фронта (ADR-002).
    #[serde(default, deserialize_with = "age_rating")]
    pub age_rating: Option<String>,
    /// Сезон выхода: `Зима`, `Весна`, `Лето`, `Осень`. `None` — не указан.
    #[serde(default, deserialize_with = "season")]
    pub season: Option<String>,
    /// День недели, в который выходят новые серии, ключом как у
    /// [`crate::Schedule`] (`monday`…`sunday`).
    ///
    /// В ответе это число 1..7, и заполнено оно только у выходящих: у вышедших
    /// и анонсов приезжает ноль. Оригинал показывает этот факт лишь при статусе
    /// «Выходит» — мы отдаём `None` во всех остальных случаях, чтобы фронту
    /// не пришлось повторять это правило.
    #[serde(default, deserialize_with = "broadcast_day")]
    pub broadcast: Option<String>,
    /// Автор первоисточника.
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub director: Option<String>,
    /// Первоисточник: «манга», «ранобэ», «оригинал». Строка, а не код:
    /// в фильтре он числовой, а в релизе приезжает уже подписью.
    #[serde(default)]
    pub source: Option<String>,
    /// Период показа человеческой строкой: «c 03.10.2002 по 08.02.2007».
    /// Часто пустой — тогда `None`.
    #[serde(default, deserialize_with = "non_empty")]
    pub release_date: Option<String>,
    /// Дата первого эфира, секунды эпохи. Ноль — не заполнено, а не 1970 год.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub aired_on_date: i64,
    /// Плашка-заметка над фактами: сообщение администрации об этом релизе
    /// («Данный материал лицензирован на территории вашей страны»).
    ///
    /// Цвета плашки (`note_*_color_*`) не берём: у нас свои токены,
    /// а чужие шестнадцатеричные строки в тему не лягут.
    #[serde(default, deserialize_with = "non_empty")]
    pub note: Option<String>,
    /// Сколько человек добавили релиз в избранное.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub favorites_count: i64,
    /// Сколько у релиза комментариев.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub comment_count: i64,
    /// Комментариев за сутки — по нему «Обзор» отбирает «Обсуждаемое
    /// сегодня», и оригинал показывает «N комментариев за день». Замер
    /// живого `/discover/discussing`: `comment_count` там ноль, а это
    /// поле — 138. Приходит только в этой выдаче.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub comment_per_day_count: Option<i64>,
    /// В скольких коллекциях лежит релиз.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub collection_count: i64,
    /// Когда и в какой озвучке вышла последняя серия.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub episode_last_update: Option<EpisodeUpdate>,
    /// Франшиза, к которой принадлежит релиз. Её идентификатор — ключ к
    /// полному списку связанных ([`Client::related`](crate::Client::related)),
    /// и он **не равен** идентификатору релиза.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub related: Option<Franchise>,
    /// Сколько всего релизов во франшизе.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub related_count: i64,
    /// Превью франшизы: три релиза. Полный список — отдельным запросом.
    ///
    /// Обратные ссылки Jackson здесь возможны: у записей есть `@id`. Пока не
    /// встречались (замер 2026-09-12 на пяти релизах — номера всегда разные),
    /// но полагаться на это нельзя, поэтому тип тот же, что у витрины
    /// профиля: нераскрытая ссылка уходит наружу как `null`.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub related_releases: Vec<crate::jackson::Ref<Release>>,
    /// «Рекомендуем также» — до 25 релизов, похожих на этот.
    ///
    /// Отдельного эндпоинта под это нет: сервер кладёт список прямо в ответ
    /// релиза. Искали в dex (`ReleaseApi` знает только `release`, `random`,
    /// `randomCollection`, `randomFavorite`, `randomProfileList`, `vote`,
    /// `deleteVote`) и в живых ответах — подробности в `docs/API.md`.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub recommended_releases: Vec<crate::jackson::Ref<Release>>,
    /// Своя оценка и когда она поставлена.
    ///
    /// `your_vote` приезжает у `/release/{id}`, а `my_vote` — в выдаче
    /// «Оценки релизов» (`/profile/vote/release/voted/...`). Это одно и то же
    /// число в двух разных полях, поэтому читаем оба и склеиваем
    /// [`Release::own_vote`].
    #[serde(default)]
    pub my_vote: Option<u8>,
    /// Секунды эпохи. Ноль — не оценивал.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub voted_at: i64,
    /// В каком списке профиля лежит релиз. `None` — ни в одном либо нет входа.
    ///
    /// В ответе это число; наружу отдаём именованный вариант, как и везде.
    #[serde(default, deserialize_with = "list_status")]
    pub profile_list_status: Option<BookmarkList>,
    /// Кадры из релиза.
    ///
    /// В ответе это идентификаторы (`uBcW601qM2Fw3d3C8Mu9`), а наружу уходят
    /// готовые ссылки: знание о том, где лежит CDN, — дело ядра, не фронта.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        serialize_with = "screenshots_as_urls"
    )]
    pub screenshots: Vec<String>,
}

/// Подпись по коду-индексу: 1 — первый элемент массива, 0 — «не указано».
fn labelled<'de, D>(deserializer: D, labels: &[&'static str]) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let code: Option<i32> = Option::deserialize(deserializer)?;
    let index = usize::try_from(code.unwrap_or(0) - 1).ok();
    Ok(index
        .and_then(|index| labels.get(index))
        .map(|label| (*label).to_owned()))
}

/// Возрастное ограничение: код 1..5 в подпись.
fn age_rating<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    labelled(deserializer, &crate::dictionaries::AGE_RATINGS)
}

/// Сезон: код 1..4 в подпись. Нулевой элемент словаря — «Неважно», подпись
/// фильтра, и релизу она не годится, поэтому пропускаем его.
fn season<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    labelled(deserializer, &crate::dictionaries::SEASONS[1..])
}

/// Дни недели ключами — теми же, что у [`crate::Schedule`].
const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// День выхода: код 1..7 в ключ дня.
fn broadcast_day<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    labelled(deserializer, &WEEKDAYS)
}

/// Качество видео подписью: 1080p, 1440p, 2160p. Ноль — бейджа нет.
///
/// Коды сняты с `QualityBadge` в dex: 1 — FHD, 2 — QHD, 3 — 4K. Поле есть
/// у озвучки, у источника и у серии, и значит везде одно и то же.
fn quality<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    labelled(deserializer, &["1080p", "1440p", "2160p"])
}

/// Кто мы друг другу — с нашей стороны.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Это наш профиль.
    Me,
    None,
    Friend,
    /// Мы отправили заявку.
    Outgoing,
    /// Заявку отправили нам.
    Incoming,
}

/// Отношение по `friend_status` и номерам профилей. Код 0 и 1 — это
/// «заявка от меньшего номера к большему» и наоборот, а не «от нас» и «к
/// нам» (`ProfileFriendsState.Companion` оригинала): кто кого позвал,
/// зависит от того, чей номер меньше.
pub fn relation(me: i64, other: i64, friend_status: Option<i32>) -> Relation {
    if me == other {
        return Relation::Me;
    }
    let me_first = me < other;
    match friend_status {
        Some(2) => Relation::Friend,
        Some(0) if me_first => Relation::Outgoing,
        Some(1) if !me_first => Relation::Outgoing,
        Some(0) | Some(1) => Relation::Incoming,
        _ => Relation::None,
    }
}

/// `null` вместо списка — это пустой список.
///
/// `#[serde(default)]` такого не умеет: он спасает только от отсутствующего
/// поля, а присутствующий `null` всё равно падает с «invalid type: null,
/// expected a sequence». Anixart кладёт `null` в списки у профилей, которые
/// приезжают проекцией — например у автора коллекции: `preferred_genres`,
/// `roles`, `watch_dynamics` там именно `null`, а не `[]`.
fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

/// Пустая строка — это «не заполнено», а не значение: так приезжают
/// `release_date` и `note` у большинства релизов.
fn non_empty<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Option<String> = Option::deserialize(deserializer)?;
    Ok(raw.filter(|value| !value.trim().is_empty()))
}

/// Разбирает `profile_list_status`: число 1–5 либо `null`/`0`.
fn list_status<'de, D>(deserializer: D) -> Result<Option<BookmarkList>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let code: Option<i32> = Option::deserialize(deserializer)?;
    Ok(code.and_then(BookmarkList::from_code))
}

/// Где лежат кадры. Постеры приезжают в поле `image` уже ссылками, а кадры — нет.
const SCREENSHOT_BASE: &str = "https://s.anixmirai.com/screenshots";

fn screenshots_as_urls<S>(ids: &[String], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    use serde::ser::SerializeSeq;
    let mut seq = serializer.serialize_seq(Some(ids.len()))?;
    for id in ids {
        // Встречаются и готовые ссылки — их не трогаем.
        if id.starts_with("http") {
            seq.serialize_element(id)?;
        } else {
            seq.serialize_element(&format!("{SCREENSHOT_BASE}/{id}.jpg"))?;
        }
    }
    seq.end()
}

/// Франшиза — то, что связывает релизы в одну историю.
///
/// В API называется `Related`; у нас — франшиза, чтобы не путать с полем
/// `related_releases` и с эндпоинтом того же имени.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Franchise {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    /// Служебное имя (`naruto`). Для показа берётся `name_ru`.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    pub name_ru: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    pub description: Option<String>,
    /// Готовая ссылка на обложку франшизы.
    #[serde(default, deserialize_with = "non_empty")]
    pub image: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub release_count: i64,
    /// Постеры первых частей — веер в выдаче поиска. Приходят только в
    /// `related` ответа `search/releases` с `API-Version: v2` (три ссылки);
    /// у франшизы внутри релиза поля нет, и список пуст.
    #[serde(default, deserialize_with = "null_as_empty")]
    pub images: Vec<String>,
}

impl Franchise {
    /// Есть ли о чём говорить: у релизов без франшизы поле всё равно приходит,
    /// но заполнено строкой `"null"` и нулями.
    pub fn is_real(&self) -> bool {
        self.id > 0 && self.name_ru.as_deref().is_some_and(|name| name != "null")
    }
}

/// Последняя вышедшая серия: когда, какая и в чьей озвучке.
///
/// Из неё же выводится бейдж «новинка» на озвучке и источнике: отдельного
/// признака у них нет — оригинал подсвечивает ту озвучку, чей идентификатор
/// совпал с `last_episode_type_update_id` (замер по dex, `TypeModel`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct EpisodeUpdate {
    /// Секунды эпохи.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_episode_update_date: i64,
    /// «148 серия».
    #[serde(default)]
    pub last_episode_update_name: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_episode_source_update_id: i64,
    #[serde(default)]
    pub last_episode_source_update_name: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_episode_type_update_id: i64,
    /// Имя озвучки. В ответе поле называется `lastEpisodeTypeUpdateName` —
    /// единственное в camelCase среди соседей в snake_case; это не опечатка
    /// у нас, а `@JsonProperty` в самом бэкенде. Именно `alias`, а не
    /// `rename`: переименование действует и на сериализацию, и до фронта
    /// поле доезжало в camelCase, где его никто не ждал.
    #[serde(default, alias = "lastEpisodeTypeUpdateName")]
    pub last_episode_type_update_name: Option<String>,
}

impl Release {
    /// Своя оценка, откуда бы она ни приехала: `/release/{id}` кладёт её
    /// в `your_vote`, а выдача «Оценки релизов» — в `my_vote`.
    pub fn own_vote(&self) -> Option<u8> {
        self.your_vote.or(self.my_vote).filter(|vote| *vote > 0)
    }

    /// Заголовок для показа: русский, иначе оригинальный, иначе `#id`.
    pub fn display_title(&self) -> String {
        self.title_ru
            .as_deref()
            .or(self.title_original.as_deref())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("#{}", self.id))
    }
}

/// Озвучка (в API — `type`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Voiceover {
    /// Порядковый номер объекта в документе — на него ссылаются повторные вхождения.
    /// Это не идентификатор сущности, см. [`crate::jackson`].
    #[serde(rename = "@id", default)]
    pub json_id: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// Субтитры, а не озвучка.
    #[serde(default)]
    pub is_sub: bool,
    #[serde(default)]
    pub episodes_count: i32,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub view_count: i64,
    #[serde(default)]
    pub pinned: bool,
    /// Максимальное качество этой озвучки: `1080p`, `1440p`, `2160p`.
    /// `None` — обычное, бейджа нет.
    #[serde(default, deserialize_with = "quality")]
    pub quality: Option<String>,
    /// «Над релизом работали»: имена в одной строке, как их записал Anixart.
    /// Приезжает только в ответе источников, у списка озвучек пусто.
    #[serde(default, deserialize_with = "non_empty")]
    pub workers: Option<String>,
}

/// Источник видео для озвучки: Kodik, Libria и прочие.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Source {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub episodes_count: i32,
    /// Максимальное качество источника подписью.
    #[serde(default, deserialize_with = "quality")]
    pub quality: Option<String>,
    /// Озвучка, к которой относится источник.
    ///
    /// В ответе это поле схлопывается в обратную ссылку начиная со второго
    /// источника; [`crate::Client::sources`] раскрывает её перед возвратом.
    #[serde(default, rename = "type")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Voiceover>"))]
    pub voiceover: Option<Ref<Voiceover>>,
}

impl JsonId for Release {
    fn json_id(&self) -> u64 {
        self.json_id
    }
}

impl JsonId for Voiceover {
    fn json_id(&self) -> u64 {
        self.json_id
    }
}

/// Серия.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Episode {
    // API отдаёт эти два поля в camelCase, все остальные — в snake_case.
    // Наружу выравниваем: контракт моста должен быть однородным, иначе фронт
    // спотыкается на исключениях.
    #[serde(rename(deserialize = "releaseId", serialize = "release_id"))]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub release_id: i64,
    #[serde(rename(deserialize = "sourceId", serialize = "source_id"))]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub source_id: i64,
    pub position: i32,
    #[serde(default)]
    pub name: Option<String>,
    /// Ссылка на страницу плеера видеохоста — эмбед, а не прямое видео.
    /// Размотка до прямой ссылки — задача `anix-resolve`.
    ///
    /// Чистится при разборе: в базе Anixart часть ссылок сохранена вместе
    /// с обрывком iframe-тега, см. [`clean_embed_url`].
    #[serde(default, deserialize_with = "clean_embed_url")]
    pub url: Option<String>,
    /// Серия-филлер: в первоисточнике её нет. Оригинал помечает такие бейджем.
    #[serde(default)]
    pub is_filler: bool,
    /// Качество этой серии подписью.
    #[serde(default, deserialize_with = "quality")]
    pub quality: Option<String>,
    /// Отмечена ли серия просмотренной на сервере — у вошедшего (поле
    /// `is_watched` оригинала, `Episode.java`). Так видны отметки из
    /// официального приложения и с других устройств.
    #[serde(default)]
    pub is_watched: bool,
    // Поле `release` намеренно не смоделировано: оно дублирует релиз, который
    // вызывающий уже знает, и приезжает целиком только у первой серии из списка.
}

/// Отрезает у ссылки хвост HTML-тега.
///
/// Часть записей в базе Anixart сохранена вместе с разметкой:
/// `https://video.sibnet.ru/shell.php?videoid=2889045" frameborder="0" scrolling="no`.
/// Такое приезжает в поле `url` как есть, и любой разбор URL на нём падает.
/// `anixapp` этот случай не обрабатывает вовсе.
///
/// Режем по первому символу, которого в URL быть не может.
fn clean_embed_url<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: Option<String> = Option::deserialize(deserializer)?;
    Ok(raw.and_then(|value| {
        let cut = value
            .find(['"', '\'', '<', '>', ' ', '\t', '\n'])
            .unwrap_or(value.len());
        let cleaned = value[..cut].trim();
        (!cleaned.is_empty()).then(|| cleaned.to_owned())
    }))
}

/// Значок профиля.
///
/// Во всех просмотренных выдачах пуст, поэтому поля описаны по dex
/// (`profile/Badge`): картинка там названа `image_url`, хотя в плоских
/// проекциях то же самое зовётся `badge_url`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Badge {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    /// Готовая ссылка на картинку значка.
    #[serde(default)]
    pub image_url: Option<String>,
    /// 0 — картинка, 1 — анимация (`Badge.TYPE_STATIC`/`TYPE_ANIMATION`).
    #[serde(default)]
    pub r#type: i32,
}

/// Роль профиля — чип под именем со своим цветом.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Role {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// Цвет шестнадцатеричной строкой, как его задал сервер.
    #[serde(default)]
    pub color: Option<String>,
}

/// Вкус: жанр, аудитория или тематика с долей в процентах.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Taste {
    #[serde(default)]
    pub name: String,
    /// Доля в процентах. Суммы до ста не дают: это доли от всех просмотров,
    /// а у релиза жанров несколько.
    #[serde(default)]
    pub percentage: i32,
}

/// День динамики просмотра: сколько серий закрыто.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct WatchDay {
    /// Число месяца — так его отдаёт сервер. Полную дату даёт `timestamp`.
    #[serde(default)]
    pub day: i32,
    #[serde(default)]
    pub count: i32,
    /// Секунды эпохи.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub timestamp: i64,
}

/// Друг — проекция профиля на тринадцать полей, как и автор комментария.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Friend {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub badge_name: Option<String>,
    #[serde(default)]
    pub badge_url: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub friend_count: i64,
    #[serde(default)]
    pub is_online: bool,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,
}

/// Профиль пользователя.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Profile {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: i64,
    pub login: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub privilege_level: i32,
    #[serde(default)]
    pub is_banned: bool,
    #[serde(default)]
    pub is_verified: bool,
    #[serde(default)]
    pub is_sponsor: bool,

    // Дальше — то, что нужно экрану профиля. В живом ответе 91 поле (замер
    // 2026-09-06, `/profile/100`); настройки уведомлений, оформление профиля
    // и привязки соцсетей сюда не берём: их не показывает ни один экран,
    // а модель — это обещание поддержки.
    /// Подпись под именем, которую пишет сам пользователь.
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub is_online: bool,
    /// Секунды эпохи. Ноль означает «не заполнено», а не 1970 год.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub register_date: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_activity_time: i64,

    /// Счётчики списков.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub watching_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub plan_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub completed_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub hold_on_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub dropped_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub favorite_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub collection_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub comment_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub friend_count: i64,

    /// Просмотрено серий и минут. Считается по «Просмотрено» и обновляется
    /// раз в часы — так заявлено в самом приложении.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub watched_episode_count: i64,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub watched_time: i64,
    /// Оценка профиля: сумма голосов за его комментарии и коллекции.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub rating_score: i64,

    /// Что владелец скрыл сам. Это его выбор, а не запрет сервера, и
    /// интерфейс обязан его уважать: пустых блоков вместо цифр не рисуем.
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub is_stats_hidden: bool,
    #[serde(default)]
    pub is_counts_hidden: bool,
    #[serde(default)]
    pub is_social_hidden: bool,

    #[serde(default)]
    pub vk_page: Option<String>,
    #[serde(default)]
    pub tg_page: Option<String>,
    #[serde(default)]
    pub inst_page: Option<String>,
    #[serde(default)]
    pub tt_page: Option<String>,
    #[serde(default)]
    pub discord_page: Option<String>,

    /// Значок над именем. Кроме объекта, те же сведения дублируются
    /// плоскими полями `badge_name`/`badge_url` в проекциях профиля —
    /// см. [`crate::CommentAuthor`].
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub badge: Option<Badge>,
    /// Роли — чипы под именем: «Модератор», «Редактор».
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub roles: Vec<Role>,
    /// Вкусы: любимые жанры, аудитории и тематики с долями в процентах.
    /// Считает их сервер по спискам и оценкам.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub preferred_genres: Vec<Taste>,
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub preferred_audiences: Vec<Taste>,
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub preferred_themes: Vec<Taste>,
    /// Динамика просмотра: сколько серий в какой день.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub watch_dynamics: Vec<WatchDay>,
    /// Друзья превью — те трое, чьи аватары оригинал показывает веером.
    /// Полный список — [`Client::profile_friends`](crate::Client::profile_friends).
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub friends_preview: Vec<Friend>,
    /// Оценки превью. Обратных ссылок здесь не бывает: `@id` у записей нет.
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub votes: Vec<Release>,
    /// Код дружбы как есть: 2 — друзья, 0 и 1 — заявка, направление
    /// которой зависит от номеров ([`relation`]). `None` — никто, либо нет
    /// входа. Фронту — готовое [`crate::ProfileView::relation`].
    #[serde(default)]
    pub friend_status: Option<i32>,
    /// Мы добавили его в чёрный список.
    #[serde(default)]
    pub is_blocked: bool,
    /// Он добавил нас в чёрный список.
    #[serde(default)]
    pub is_me_blocked: bool,
    /// Не принимает заявки в друзья.
    #[serde(default)]
    pub is_friend_requests_disallowed: bool,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub video_count: i64,
    /// Фон профиля — то, что в оригинале выглядит обложкой.
    ///
    /// Отдельного `cover`/`avatar_cover` в ответе **нет** (замер 2026-09-12,
    /// 91 поле): обложка собирается из настроек темы, и картинка — вот эта.
    #[serde(default, deserialize_with = "non_empty")]
    pub theme_background_url: Option<String>,
    #[serde(default)]
    pub theme_enabled: bool,
    /// Витрина «что смотрел последним».
    ///
    /// Обратные ссылки Jackson здесь не раскрываем: схлопнуться может только
    /// релиз, уже показанный в этом же списке, и второй раз он витрине не
    /// нужен. Наружу такая запись уходит как `null` — см. [`crate::jackson`].
    #[serde(
        default,
        deserialize_with = "null_as_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub history: Vec<crate::jackson::Ref<Release>>,
}

impl Profile {
    /// Сколько записей во всех списках вместе. Ноль, если счётчики скрыты.
    pub fn total_in_lists(&self) -> i64 {
        if self.is_counts_hidden {
            return 0;
        }
        self.watching_count
            + self.plan_count
            + self.completed_count
            + self.hold_on_count
            + self.dropped_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(raw: &str) -> Page<i64> {
        serde_json::from_str(raw).unwrap()
    }

    #[test]
    fn totals_decide_the_end_when_api_fills_them() {
        let list = r#"{"content":[1],"total_page_count":3,"current_page":0}"#;
        assert!(page(list).with_requested_page(1).has_more);
        assert!(!page(list).with_requested_page(2).has_more);
    }

    #[test]
    fn requested_page_wins_over_the_answer() {
        // `/filter` всегда отвечает `current_page: 0`, а фронт по этому полю
        // считает следующую страницу — вернуть ноль значит зациклить загрузку.
        let raw = r#"{"content":[1,2],"total_count":2,"total_page_count":0,"current_page":0}"#;
        assert_eq!(page(raw).with_requested_page(4).current_page, 4);
    }

    #[test]
    fn list_without_totals_ends_on_empty_page() {
        // Итогов нет: единственный признак конца — пустая выдача.
        let full = r#"{"content":[1,2],"total_count":2,"total_page_count":0,"current_page":0}"#;
        assert!(
            page(full).with_requested_page(7).has_more,
            "полная страница без итогов не может быть последней"
        );
        let empty = r#"{"content":[],"total_count":0,"total_page_count":0,"current_page":0}"#;
        assert!(!page(empty).with_requested_page(8).has_more);
    }

    fn episode(url_json: &str) -> Episode {
        let raw = format!(r#"{{"releaseId":1,"sourceId":2,"position":1,"url":{url_json}}}"#);
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn clean_url_passes_through() {
        let e = episode(r#""https://kodikplayer.com/seria/1/abc/720p""#);
        assert_eq!(
            e.url.as_deref(),
            Some("https://kodikplayer.com/seria/1/abc/720p")
        );
    }

    #[test]
    fn iframe_leftovers_are_cut_off() {
        // Реальная запись из базы Anixart для источника Sibnet.
        let e = episode(
            r#""https://video.sibnet.ru/shell.php?videoid=2889045\" frameborder=\"0\" scrolling=\"no""#,
        );
        assert_eq!(
            e.url.as_deref(),
            Some("https://video.sibnet.ru/shell.php?videoid=2889045")
        );
    }

    #[test]
    fn empty_and_null_urls_become_none() {
        assert_eq!(episode("null").url, None);
        assert_eq!(episode(r#""""#).url, None);
        assert_eq!(episode(r#""   ""#).url, None);
    }

    #[test]
    fn list_status_becomes_a_named_variant() {
        let in_plans: Release =
            serde_json::from_str(r#"{"id":1,"profile_list_status":2}"#).unwrap();
        assert_eq!(in_plans.profile_list_status, Some(BookmarkList::Planned));

        // Анонимный запрос отдаёт null, а «ни в одном списке» — иногда 0.
        for raw in [r#"{"id":1,"profile_list_status":null}"#, r#"{"id":1}"#] {
            let release: Release = serde_json::from_str(raw).unwrap();
            assert_eq!(release.profile_list_status, None);
        }
    }

    #[test]
    fn screenshot_ids_become_urls_on_the_way_out() {
        let release: Release =
            serde_json::from_str(r#"{"id":1,"screenshots":["uBcW601qM2Fw3d3C8Mu9"]}"#).unwrap();
        // Внутри — идентификатор, как его отдал API.
        assert_eq!(release.screenshots[0], "uBcW601qM2Fw3d3C8Mu9");

        let json = serde_json::to_value(&release).unwrap();
        assert_eq!(
            json["screenshots"][0],
            "https://s.anixmirai.com/screenshots/uBcW601qM2Fw3d3C8Mu9.jpg"
        );
    }

    #[test]
    fn ready_made_screenshot_urls_are_left_alone() {
        let raw = r#"{"id":1,"screenshots":["https://example.com/a.jpg"]}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        let json = serde_json::to_value(&release).unwrap();
        assert_eq!(json["screenshots"][0], "https://example.com/a.jpg");
    }

    #[test]
    fn age_rating_and_season_become_labels() {
        // Урезанный ответ `/release/20247`, замер 2026-09-12.
        let raw = r#"{"id":20247,"age_rating":4,"season":1,"broadcast":0}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.age_rating.as_deref(), Some("16+"));
        assert_eq!(release.season.as_deref(), Some("Зима"));
        // Ноль — «не указано», а не первый элемент словаря.
        assert_eq!(release.broadcast, None);
    }

    #[test]
    fn unknown_codes_do_not_invent_labels() {
        for raw in [
            r#"{"id":1,"age_rating":0,"season":0}"#,
            r#"{"id":1,"age_rating":99,"season":99}"#,
            r#"{"id":1,"age_rating":null,"season":null}"#,
            r#"{"id":1}"#,
        ] {
            let release: Release = serde_json::from_str(raw).unwrap();
            assert_eq!(release.age_rating, None, "{raw}");
            assert_eq!(release.season, None, "{raw}");
        }
    }

    #[test]
    fn broadcast_uses_the_same_day_keys_as_the_schedule() {
        // «Покемон (2023)», замер 2026-09-12: выходит по пятницам.
        let raw = r#"{"id":19282,"broadcast":5,"status":{"id":2,"name":"Выходит"}}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.broadcast.as_deref(), Some("friday"));

        let schedule: crate::discover::Schedule = serde_json::from_str(r#"{"friday":[]}"#).unwrap();
        let keys: Vec<&str> = schedule.days().iter().map(|(name, _)| *name).collect();
        assert!(
            keys.contains(&release.broadcast.as_deref().unwrap()),
            "ключ дня обязан совпадать с расписанием: {keys:?}"
        );
    }

    #[test]
    fn empty_strings_are_not_values() {
        // `release_date` пуст у большинства релизов, `note` — почти у всех.
        let raw = r#"{"id":1,"release_date":"","note":"   "}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.release_date, None);
        assert_eq!(release.note, None);
    }

    #[test]
    fn episode_last_update_survives_the_camel_case_field() {
        // Реальный ответ `/release/19282`: пять полей в snake_case и одно
        // в camelCase — так его назвал сам бэкенд.
        let raw = r#"{"id":19282,"episode_last_update":{
            "last_episode_update_date":1789233242,
            "last_episode_update_name":"148 серия",
            "last_episode_source_update_id":281,
            "last_episode_source_update_name":"Kodik",
            "last_episode_type_update_id":252,
            "lastEpisodeTypeUpdateName":"Субтитры | Pokefans Community"}}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        let update = release.episode_last_update.expect("последняя серия");
        assert_eq!(
            update.last_episode_update_name.as_deref(),
            Some("148 серия")
        );
        assert_eq!(
            update.last_episode_type_update_name.as_deref(),
            Some("Субтитры | Pokefans Community")
        );
        assert_eq!(update.last_episode_type_update_id, 252);
    }

    #[test]
    fn own_vote_reads_both_fields() {
        let mine: Release = serde_json::from_str(r#"{"id":1,"my_vote":5}"#).unwrap();
        assert_eq!(mine.own_vote(), Some(5));
        let yours: Release = serde_json::from_str(r#"{"id":1,"your_vote":3}"#).unwrap();
        assert_eq!(yours.own_vote(), Some(3));
        // Ноль в `my_vote` значит «не оценивал», а не «оценка 0».
        let none: Release = serde_json::from_str(r#"{"id":1,"my_vote":0}"#).unwrap();
        assert_eq!(none.own_vote(), None);
    }

    #[test]
    fn quality_codes_become_labels_everywhere() {
        // Ответ `/episode/{id}` и `/episode/{id}/{type}`, замер 2026-09-12.
        let voiceover: Voiceover =
            serde_json::from_str(r#"{"id":2,"name":"AniLibria","quality":1}"#).unwrap();
        assert_eq!(voiceover.quality.as_deref(), Some("1080p"));

        let source: Source =
            serde_json::from_str(r#"{"id":7,"name":"Kodik","quality":3}"#).unwrap();
        assert_eq!(source.quality.as_deref(), Some("2160p"));

        // Ноль — «обычное качество», а не 1080p.
        let plain: Source =
            serde_json::from_str(r#"{"id":218,"name":"Libria","quality":0}"#).unwrap();
        assert_eq!(plain.quality, None);
    }

    #[test]
    fn episode_carries_filler_and_quality() {
        let raw = r#"{"releaseId":1,"sourceId":7,"position":26,
                      "is_filler":true,"quality":1,"url":null}"#;
        let episode: Episode = serde_json::from_str(raw).unwrap();
        assert!(episode.is_filler);
        assert_eq!(episode.quality.as_deref(), Some("1080p"));
    }

    #[test]
    fn franchise_of_a_search_carries_posters() {
        // Поле `related` поиска с `API-Version: v2` (замер 2026-12-19,
        // «наруто»): имя латиницей пустое, зато есть число релизов и три
        // постера первых частей.
        let raw = r#"{"id":267,"name":"","name_ru":"Наруто","description":"…",
                      "image":"https://s.anixmirai.com/related/x.jpg",
                      "images":["https://s.anixmirai.com/posters/a.jpg",
                                "https://s.anixmirai.com/posters/b.jpg",
                                "https://s.anixmirai.com/posters/c.jpg"],
                      "release_count":27}"#;
        let franchise: Franchise = serde_json::from_str(raw).unwrap();
        assert!(franchise.is_real());
        assert_eq!(franchise.release_count, 27);
        assert_eq!(franchise.images.len(), 3);

        // У франшизы внутри релиза поля нет, а `null` — не ошибка.
        let bare: Franchise =
            serde_json::from_str(r#"{"id":267,"name_ru":"Наруто","images":null}"#).unwrap();
        assert!(bare.images.is_empty());
    }

    #[test]
    fn franchise_without_a_franchise_is_recognised() {
        // Реальный ответ `/release/20247`: франшизы нет, но объект приезжает —
        // с именем «null» строкой и нулевым счётчиком.
        let raw = r#"{"id":20247,"related":{"id":1,"name":"null","name_ru":"null",
                      "description":null,"image":"","release_count":0},"related_count":0}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        let franchise = release.related.expect("объект приезжает всегда");
        assert!(!franchise.is_real(), "«null» строкой — это не франшиза");

        // «Наруто»: франшиза настоящая, и её id не равен id релиза.
        let raw = r#"{"id":609,"related":{"id":267,"name":"naruto","name_ru":"Наруто",
                      "description":"…","image":"https://s.anixmirai.com/related/x.jpg",
                      "release_count":0},"related_count":27}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        let franchise = release.related.expect("франшиза");
        assert!(franchise.is_real());
        assert_eq!(franchise.id, 267);
        assert_ne!(franchise.id, release.id, "ключ к /related — id франшизы");
        assert_eq!(release.related_count, 27);
    }

    #[test]
    fn recommendations_ride_along_with_the_release() {
        // Урезанный ответ `/release/609`: рекомендации — поле, а не запрос.
        let raw = r#"{"id":609,
            "recommended_releases":[{"@id":6,"id":1913,"title_ru":"Боруто"},
                                    {"@id":7,"id":9919,"title_ru":"Ю-Ю Хакусё"}]}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.recommended_releases.len(), 2);
        assert_eq!(
            release.recommended_releases[0]
                .get()
                .map(Release::display_title)
                .as_deref(),
            Some("Боруто")
        );
    }

    #[test]
    fn a_collapsed_recommendation_does_not_break_the_release() {
        // Номера `@id` у рекомендаций свои, но схлопнуться запись может:
        // это общая схема Jackson. Ломаться на этом нельзя.
        let raw = r#"{"id":609,"recommended_releases":[{"@id":6,"id":1913},6]}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.recommended_releases.len(), 2);
        assert_eq!(release.recommended_releases[1].backref(), Some(6));
        // Наружу нераскрытая ссылка уходит как `null` — фронт её отсеет.
        let json = serde_json::to_value(&release).unwrap();
        assert!(json["recommended_releases"][1].is_null());
    }

    #[test]
    fn tastes_and_dynamics_parse_from_the_live_shape() {
        // Урезанный ответ `/profile/887339`, замер 2026-09-12.
        let raw = r#"{"id":887339,"login":"Liebe",
            "preferred_genres":[{"name":"экшен","percentage":12}],
            "preferred_audiences":[{"name":"сёнен","percentage":17}],
            "preferred_themes":[{"name":"школа","percentage":6}],
            "watch_dynamics":[{"id":32503699,"day":2,"count":0,"timestamp":1780347960},
                              {"id":31962737,"day":25,"count":1,"timestamp":1784927160}],
            "friends_preview":[{"id":1287829,"login":"r1texx","avatar":null,
                                "friend_count":23,"friend_status":2,"is_online":false,
                                "is_verified":false,"is_sponsor":false,"badge_url":null}],
            "friend_status":null,"badge":null,"roles":[],
            "theme_enabled":true,"theme_background_url":null}"#;
        let profile: Profile = serde_json::from_str(raw).unwrap();
        assert_eq!(profile.preferred_genres[0].name, "экшен");
        assert_eq!(profile.preferred_audiences[0].percentage, 17);
        assert_eq!(profile.watch_dynamics.len(), 2);
        assert_eq!(profile.watch_dynamics[1].count, 1);
        assert_eq!(profile.friends_preview[0].login, "r1texx");
        assert!(profile.badge.is_none());
        // Обложки у профиля нет: фон темы — это всё, что есть.
        assert_eq!(profile.theme_background_url, None);
        assert!(profile.theme_enabled);
    }

    #[test]
    fn friend_status_direction_depends_on_who_is_first() {
        // Я 10, он 20: я «первый». 0 — от первого ко второму — моя заявка.
        assert_eq!(relation(10, 20, Some(0)), Relation::Outgoing);
        assert_eq!(relation(10, 20, Some(1)), Relation::Incoming);
        // Я 20, он 10: всё наоборот.
        assert_eq!(relation(20, 10, Some(0)), Relation::Incoming);
        assert_eq!(relation(20, 10, Some(1)), Relation::Outgoing);
        assert_eq!(relation(10, 20, Some(2)), Relation::Friend);
        assert_eq!(relation(10, 20, None), Relation::None);
        assert_eq!(relation(10, 10, None), Relation::Me);
        let parsed: Profile =
            serde_json::from_str(r#"{"id":1,"login":"x","friend_status":1}"#).unwrap();
        assert_eq!(parsed.friend_status, Some(1));
    }

    #[test]
    fn null_instead_of_a_list_is_an_empty_list() {
        // Так приезжает автор коллекции: проекция профиля, где списки
        // заполнены не пустыми массивами, а `null`. `#[serde(default)]`
        // такого не переживает — падает на «invalid type: null».
        let raw = r#"{"id":79114,"login":"shedbu","preferred_genres":null,
                      "preferred_audiences":null,"preferred_themes":null,
                      "roles":null,"watch_dynamics":null,"friends_preview":null,
                      "votes":null,"history":null}"#;
        let profile: Profile = serde_json::from_str(raw).unwrap();
        assert!(profile.preferred_genres.is_empty());
        assert!(profile.roles.is_empty());
        assert!(profile.watch_dynamics.is_empty());
        assert!(profile.friends_preview.is_empty());
        assert!(profile.votes.is_empty());
        assert!(profile.history.is_empty());

        let raw = r#"{"id":1,"screenshots":null,"related_releases":null,
                      "recommended_releases":null}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert!(release.screenshots.is_empty());
        assert!(release.related_releases.is_empty());
        assert!(release.recommended_releases.is_empty());
    }

    #[test]
    fn display_title_falls_back() {
        let raw = r#"{"id":7,"title_ru":null,"title_original":"Ore dake"}"#;
        let release: Release = serde_json::from_str(raw).unwrap();
        assert_eq!(release.display_title(), "Ore dake");

        let bare: Release = serde_json::from_str(r#"{"id":7}"#).unwrap();
        assert_eq!(bare.display_title(), "#7");
    }
}

/// Страница выдачи.
///
/// Заголовок `API-Version: v2` меняет форму ответа поиска на `{releases, related}`
/// без пагинации, поэтому поиск ходит без него — см. `docs/API.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "RawPage<T>")]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Page<T> {
    pub content: Vec<T>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total_page_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub current_page: i64,
    /// Есть ли следующая страница.
    ///
    /// Выводится ядром, а не фронтом: это свойство API. Точное значение
    /// ставит [`Client::call_page`](crate::Client::call_page) — только он
    /// знает, какую страницу спросили.
    pub has_more: bool,
}

impl<T> Page<T> {
    /// Пустая страница без продолжения.
    ///
    /// Нужна там, где запроса не было вовсе: например, своих коллекций без
    /// входа. Это не ошибка и не пустой ответ сервера, а «спрашивать нечего».
    pub fn empty() -> Self {
        Self {
            content: Vec::new(),
            total_count: 0,
            total_page_count: 0,
            current_page: 0,
            has_more: false,
        }
    }
}

/// Страница как её отдаёт API: без выведенного `has_more`.
#[derive(Deserialize)]
struct RawPage<T> {
    #[serde(default = "Vec::new")]
    content: Vec<T>,
    #[serde(default)]
    total_count: i64,
    #[serde(default)]
    total_page_count: i64,
    #[serde(default)]
    current_page: i64,
}

impl<T> From<RawPage<T>> for Page<T> {
    fn from(raw: RawPage<T>) -> Self {
        Self {
            content: raw.content,
            total_count: raw.total_count,
            total_page_count: raw.total_page_count,
            current_page: raw.current_page,
            // Номер запрошенной страницы здесь неизвестен, поэтому берём
            // осторожное приближение: пустая выдача — точно конец.
            has_more: false,
        }
        .with_requested_page(raw.current_page)
    }
}

impl<T> Page<T> {
    /// Приводит пагинацию к запрошенной странице.
    ///
    /// Ответам верить нельзя: `/filter` отдаёт `current_page: 0` на любую
    /// страницу и не заполняет итоги — `total_page_count` там всегда 0,
    /// а `total_count` равен размеру страницы (см. `docs/API.md`). Значит
    /// номер страницы — тот, который спросили, а конец такой выдачи виден
    /// только по пустому ответу.
    #[must_use]
    pub(crate) fn with_requested_page(mut self, page: i64) -> Self {
        self.current_page = page;
        self.has_more = !self.content.is_empty()
            && (self.total_page_count <= 0 || page + 1 < self.total_page_count);
        self
    }
}
