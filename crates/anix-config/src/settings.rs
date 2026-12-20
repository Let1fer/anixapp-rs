//! Настройки и список аккаунтов.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Аккаунт без токена. Токен лежит в [`crate::SecretStore`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub login: String,
    #[serde(default)]
    pub avatar: Option<String>,
}

/// Докуда досмотрена серия.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Секунда, на которой остановились.
    pub seconds: f64,
    /// Длительность серии, если плеер её знал. Нужна, чтобы отличить
    /// «досмотрено до конца» от «остановился на середине».
    #[serde(default)]
    pub duration: Option<f64>,
    /// Когда обновляли, в секундах эпохи. Задаёт порядок в списке «Продолжить».
    #[serde(default)]
    pub updated_at: i64,
    /// Озвучка, в которой смотрели. В ключе её нет, а чтобы открыть серию
    /// с нужного места, надо знать и её: иначе пришлось бы перебирать все
    /// озвучки релиза в поисках источника.
    #[serde(default)]
    pub voiceover_id: i64,
    /// Название и постер — денормализованная копия ради экрана «Продолжить».
    ///
    /// Иначе на каждую карточку пришлось бы ходить в API за релизом, и список
    /// не открывался бы без сети.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub image: Option<String>,
    /// Начало эндинга, если он стоит в конце серии. С ним серия считается
    /// досмотренной с начала эндинга, а не за 90 с до конца
    /// ([`crate::player::EndPolicy`]).
    #[serde(default)]
    pub ending_start: Option<f64>,
}

impl Progress {
    /// Пороги конца этой серии — те же, что у плеера.
    fn policy(&self) -> crate::player::EndPolicy {
        let duration = self.duration.unwrap_or(0.0);
        match self.ending_start {
            Some(start) => {
                crate::player::layout(
                    None,
                    Some(crate::player::Span {
                        start,
                        end: duration,
                    }),
                    duration,
                )
                .1
            }
            None => crate::player::EndPolicy::plain(duration),
        }
    }

    /// Досмотрено ли до конца — с запасом на титры или с начала эндинга.
    pub fn is_finished(&self) -> bool {
        self.policy().is_finished(self.seconds)
    }

    /// Стоит ли предлагать продолжить с этого места.
    ///
    /// Первые полминуты не запоминаем: возвращать зрителя на 12-ю секунду
    /// бессмысленно, а досмотренное надо начинать заново.
    pub fn is_resumable(&self) -> bool {
        self.policy().is_resumable(self.seconds)
    }
}

/// «Моя вкладка» каталога: сохранённый набор условий, ставший вкладкой.
///
/// Это ответ оригинального приложения на отсутствие рекомендаций — там же
/// подпись «Персонально настроенный раздел».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MyTab {
    pub name: String,
    /// Условия в том виде, в каком их понимает `anix-api::ReleaseFilter`.
    ///
    /// Сырым JSON намеренно: крейт настроек не знает про клиент API и знать
    /// не должен — иначе за настройками потянется весь HTTP.
    pub filter: serde_json::Value,
}

/// Состояние каталога, которое обязано пережить перезапуск.
///
/// Всё остальное (догруженные страницы, прокрутка, условия панели) живёт в
/// экране: экраны не размонтируются, а переживать перезапуск им незачем.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CatalogSettings {
    /// Идентификатор выбранной вкладки. Пустая строка — вкладка по умолчанию.
    pub tab: String,
    /// Порядок выдачи: значение поля `sort` (0…7), одно на весь каталог —
    /// как в оригинале.
    pub sort: i32,
    /// Открыта ли панель фильтров.
    pub filters_open: bool,
    pub my_tab: Option<MyTab>,
}

/// Состояние раздела «Списки», которое обязано пережить перезапуск.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListsSettings {
    /// Идентификатор вкладки. Пустая строка — вкладка по умолчанию.
    pub tab: String,
    /// Порядок: имя варианта `anix_api::BookmarkSort`, а не число.
    ///
    /// Строкой, потому что крейт настроек не знает про клиент API и знать
    /// не должен — иначе за настройками потянется весь HTTP.
    pub sort: String,
    /// Что делать с анонсами: имя варианта `anix_api::AnnounceFilter`.
    pub announce: String,
    /// Каким видом показывать выдачу: `grid` — сетка постеров, `list` —
    /// строки с описанием. Пустая строка — вид по умолчанию (сетка).
    ///
    /// Вид один на все семь вкладок: это привычка чтения, а не свойство
    /// списка, и переключать её на каждой вкладке заново незачем.
    pub view: String,
}

/// Содержимое файла настроек.
///
/// На всех полях `serde(default)`: файл, записанный старой версией приложения,
/// должен читаться новой, а не ронять запуск.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Базовый URL API. Меняется при переключении на зеркало.
    pub base_url: String,
    /// Идентификатор активного аккаунта из [`Self::accounts`].
    pub active_account: Option<i64>,
    pub accounts: Vec<Account>,
    /// Желаемая высота кадра; резолвер выберет ближайшее доступное.
    pub preferred_quality: u32,
    pub minimize_to_tray: bool,
    /// Масштаб интерфейса в процентах.
    pub ui_zoom: u32,
    /// Куда складывать скачанные серии. `None` — каталог по умолчанию,
    /// его выбирает приложение: путь зависит от системы.
    pub downloads_dir: Option<String>,
    /// Тема оформления: `auto`, `dark`, `light`, `amoled`.
    ///
    /// Строка, а не перечисление: пользовательские темы появятся позже,
    /// и их идентификаторы заранее не известны.
    pub theme: String,
    /// Каталог: вкладка, сортировка, «Моя вкладка».
    pub catalog: CatalogSettings,
    /// Списки: вкладка, сортировка, фильтр анонсов.
    pub lists: ListsSettings,
    /// Недавние поисковые запросы, свежие первыми.
    ///
    /// В API истории поиска нет — в оригинале она тоже локальная (Room).
    pub search_history: Vec<String>,
    /// Прогресс просмотра по ключу «релиз:источник:серия».
    ///
    /// Лежит здесь, а не в отдельном файле: карта небольшая, а запись атомарна.
    /// Если разрастётся до десятков тысяч серий — выносить.
    pub progress: BTreeMap<String, Progress>,
    /// Ключи закрытых подсказок.
    ///
    /// Подсказка объясняет предметную область («расписание — это дни выхода
    /// серий в Японии»), и прочитавшему её она больше не нужна. Список ключей,
    /// а не флаг на каждую: подсказки приходят и уходят вместе с экранами, а
    /// поле настроек, названное одной из них, переживёт её саму.
    ///
    /// Хранится с устройством, а не с аккаунтом: это свойство читателя, а не
    /// профиля, и в API такого поля нет.
    pub dismissed_hints: Vec<String>,
    /// Скорость, автопереход, автопропуск, движок.
    pub player: crate::player::PlayerSettings,
    /// С какой вкладки открываются каталог и списки при запуске (фаза G).
    pub start_tabs: StartTabs,
    /// Открывать релиз в той озвучке и том источнике, что выбраны в прошлый
    /// раз (фаза G). Выключено — всегда выбор ядра по умолчанию.
    pub remember_selection: bool,
    /// Выбор озвучки и источника по релизу: ключ — идентификатор релиза
    /// строкой (ключи JSON — строки).
    pub selections: BTreeMap<String, Selection>,
}

/// Вкладки при запуске. `None` — та, что была открыта последней.
///
/// Отдельно от `catalog` и `lists`: их перезаписывают целиком при каждом
/// переключении вкладки, и выбор человека стёрся бы.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartTabs {
    pub catalog: Option<String>,
    pub lists: Option<String>,
}

/// Выбранные озвучка и источник релиза.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    pub voiceover_id: i64,
    pub source_id: Option<i64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: anix_api_default_base_url(),
            active_account: None,
            accounts: Vec::new(),
            preferred_quality: 1080,
            minimize_to_tray: false,
            ui_zoom: 100,
            downloads_dir: None,
            theme: "auto".into(),
            catalog: CatalogSettings::default(),
            lists: ListsSettings::default(),
            search_history: Vec::new(),
            progress: BTreeMap::new(),
            dismissed_hints: Vec::new(),
            player: crate::player::PlayerSettings::default(),
            start_tabs: StartTabs::default(),
            remember_selection: true,
            selections: BTreeMap::new(),
        }
    }
}

/// Значение по умолчанию продублировано, а не взято из `anix-api`: тянуть весь
/// HTTP-клиент ради одной строки в крейт настроек не стоит.
fn anix_api_default_base_url() -> String {
    "https://api-s.anixsekai.com".to_owned()
}

/// Ключ прогресса. Серия однозначно определяется тройкой: у разных источников
/// нумерация расходится, а у разных озвучек — разные источники.
pub fn progress_key(release_id: i64, source_id: i64, position: i32) -> String {
    format!("{release_id}:{source_id}:{position}")
}

/// Разбирает ключ обратно в тройку.
pub fn parse_progress_key(key: &str) -> Option<(i64, i64, i32)> {
    let mut parts = key.split(':');
    let release = parts.next()?.parse().ok()?;
    let source = parts.next()?.parse().ok()?;
    let position = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((release, source, position))
}

/// Отметка на серии в списке: докуда досмотрена.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct EpisodeMark {
    pub position: i32,
    /// Доля просмотренного, 0–100. Ноль, если длительность неизвестна.
    pub percent: u8,
    pub finished: bool,
    /// Сколько минут осталось до конца, с округлением вверх: «осталось
    /// 11 мин» в строке серии. Ноль — серия досмотрена или длительность
    /// неизвестна; тогда фронт говорит долей.
    #[serde(default)]
    pub minutes_left: u32,
}

impl EpisodeMark {
    pub fn new(position: i32, progress: &Progress) -> Self {
        let percent = match progress.duration {
            Some(duration) if duration > 0.0 => {
                ((progress.seconds / duration) * 100.0).clamp(0.0, 100.0) as u8
            }
            _ => 0,
        };
        let finished = progress.is_finished();
        let minutes_left = match progress.duration {
            Some(duration) if duration > 0.0 && !finished => {
                ((duration - progress.seconds).max(0.0) / 60.0).ceil() as u32
            }
            _ => 0,
        };
        Self {
            position,
            percent,
            finished,
            minutes_left,
        }
    }
}

/// Незаконченная серия для экрана «Продолжить».
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "generated/")
)]
pub struct Unfinished {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub release_id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub voiceover_id: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub source_id: i64,
    /// Номер серии внутри источника.
    pub position: i32,
    pub seconds: f64,
    pub duration: Option<f64>,
    pub title: String,
    pub image: Option<String>,
}

impl Settings {
    /// Активный аккаунт, если он есть в списке.
    pub fn active(&self) -> Option<&Account> {
        let id = self.active_account?;
        self.accounts.iter().find(|a| a.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::{EpisodeMark, Progress};

    fn at(seconds: f64, duration: Option<f64>) -> Progress {
        Progress {
            seconds,
            duration,
            updated_at: 0,
            voiceover_id: 0,
            title: String::new(),
            image: None,
            ending_start: None,
        }
    }

    #[test]
    fn minutes_left_round_up_and_vanish_at_the_end() {
        // 24 минуты, смотрели 13 мин 10 с: осталось 10 мин 50 с — «11 мин».
        let mark = EpisodeMark::new(1, &at(790.0, Some(1440.0)));
        assert_eq!(mark.minutes_left, 11);
        assert!(!mark.finished);
        // Досмотренной оставаться нечему.
        assert_eq!(
            EpisodeMark::new(1, &at(1435.0, Some(1440.0))).minutes_left,
            0
        );
        // Длительность неизвестна — и считать не из чего.
        assert_eq!(EpisodeMark::new(1, &at(600.0, None)).minutes_left, 0);
    }
}
