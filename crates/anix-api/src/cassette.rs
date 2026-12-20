//! Сохранённые ответы API — «кассета» для самопроверки (ADR-016).
//!
//! Самопроверка ходит по живому API сотни раз за прогон, и это делает её и
//! медленной, и капризной: «профиль не нашёлся», «блок не приехал» — это
//! сеть, а не наш код. Кассета записывает ответ один раз и дальше отдаёт его
//! с диска: мгновенно и каждый раз одинаково.
//!
//! Живут ответы здесь, в одной точке [`crate::Client`], а не во фронте или
//! в мосте: через `Client::execute` проходит каждый запрос к API, и ни один
//! экран не может обойти кассету.
//!
//! Только для анонимных запросов. С токеном кассета не включается вовсе:
//! личный ответ нельзя ни записать на диск, ни подменить анонимным.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Что кассета делает с запросом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CassetteMode {
    /// Отдавать записанное. Чего нет — взять из сети и дописать.
    Replay,
    /// Всегда из сети, записанное перезаписать: так кассету обновляют.
    Record,
}

/// Хранилище записанных ответов: по файлу на запрос.
#[derive(Debug)]
pub struct Cassette {
    dir: PathBuf,
    mode: CassetteMode,
    hits: AtomicU64,
    misses: AtomicU64,
    /// Первые запросы, которых не нашлось, — чтобы видеть, что дописалось.
    missed: Mutex<Vec<String>>,
    /// Сколько раз за прогон уже бросали каждый «случайный» запрос.
    rolls: Mutex<std::collections::HashMap<String, u32>>,
}

/// Сколько отдано с диска и сколько пришлось взять из сети.
#[derive(Debug, Clone, Serialize)]
pub struct CassetteStats {
    pub mode: String,
    pub hits: u64,
    pub misses: u64,
    /// Первые промахи — ключи запросов.
    pub missed: Vec<String>,
}

/// Записанный ответ.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Tape {
    /// Ключ запроса целиком: имя файла — хеш, и при совпадении хешей
    /// сверяемся по нему. Заодно по нему кассету можно читать глазами.
    request: String,
    pub(crate) status: u16,
    pub(crate) body: String,
}

/// Сколько промахов помнить поимённо.
const MISSED_KEPT: usize = 20;

impl Cassette {
    pub fn new(dir: impl Into<PathBuf>, mode: CassetteMode) -> Self {
        Self {
            dir: dir.into(),
            mode,
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            missed: Mutex::new(Vec::new()),
            rolls: Mutex::new(std::collections::HashMap::new()),
        }
    }

    /// Ключ этого обращения. Обычный запрос — сам ключ. «Случайный» обязан
    /// отвечать на повтор по-новому, иначе «Ещё случайный» стоит на месте:
    /// второй бросок за прогон — это `… #2`, со своим записанным ответом.
    /// Номер ставится только им: `release/609` за прогон запрашивается
    /// десятки раз, и нумеровать его — значит раздуть кассету впустую.
    pub(crate) fn turn(&self, key: &str) -> String {
        if !key.contains("random") {
            return key.to_owned();
        }
        let Ok(mut rolls) = self.rolls.lock() else {
            return key.to_owned();
        };
        let count = rolls.entry(key.to_owned()).or_insert(0);
        *count += 1;
        if *count == 1 {
            key.to_owned()
        } else {
            format!("{key} #{count}")
        }
    }

    /// Разбирает значение вида `replay:/путь` или `record:/путь`.
    pub fn parse(value: &str) -> Option<Self> {
        let (mode, dir) = value.split_once(':')?;
        let mode = match mode {
            "replay" => CassetteMode::Replay,
            "record" => CassetteMode::Record,
            _ => return None,
        };
        (!dir.is_empty()).then(|| Self::new(dir, mode))
    }

    pub fn mode(&self) -> CassetteMode {
        self.mode
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn stats(&self) -> CassetteStats {
        CassetteStats {
            mode: match self.mode {
                CassetteMode::Replay => "replay",
                CassetteMode::Record => "record",
            }
            .to_owned(),
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            missed: self
                .missed
                .lock()
                .map(|list| list.clone())
                .unwrap_or_default(),
        }
    }

    /// Записанный ответ, если кассета его отдаёт.
    pub(crate) fn play(&self, key: &str) -> Option<Tape> {
        if self.mode == CassetteMode::Record {
            return None;
        }
        let tape = std::fs::read(self.path(key))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Tape>(&bytes).ok())
            .filter(|tape| tape.request == key);
        match &tape {
            Some(_) => {
                self.hits.fetch_add(1, Ordering::Relaxed);
            }
            None => {
                self.misses.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut list) = self.missed.lock()
                    && list.len() < MISSED_KEPT
                {
                    list.push(key.to_owned());
                }
                tracing::warn!(request = key, "кассета: ответа нет, беру из сети");
            }
        }
        tape
    }

    /// Записывает ответ. Ошибка записи запрос не роняет: кассета — удобство
    /// самопроверки, а не часть пути данных.
    pub(crate) fn store(&self, key: &str, status: u16, body: &str) {
        let tape = Tape {
            request: key.to_owned(),
            status,
            body: body.to_owned(),
        };
        let path = self.path(key);
        let written = std::fs::create_dir_all(&self.dir).and_then(|()| {
            let bytes = serde_json::to_vec(&tape).map_err(std::io::Error::other)?;
            // Через временный файл: два одинаковых запроса разом не должны
            // оставить половину ответа вместо целого.
            let temporary = path.with_extension(format!("tmp{}", std::process::id()));
            std::fs::write(&temporary, bytes)?;
            std::fs::rename(&temporary, &path)
        });
        if let Err(error) = written {
            tracing::warn!(request = key, %error, "кассета: ответ не записался");
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir
            .join(format!("{:016x}.json", fnv1a(key.as_bytes())))
    }
}

/// Ключ запроса: метод, путь, параметры по алфавиту и тело.
///
/// Параметры сортируются: порядок их добавления — деталь кода, а не смысл
/// запроса. Токена в ключе нет и быть не может — с токеном кассета не
/// включается (см. модуль).
pub(crate) fn key(method: &str, path: &str, query: &[(String, String)], body: &str) -> String {
    let mut pairs: Vec<String> = query
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    pairs.sort();
    let mut key = format!("{method} {}", path.trim_start_matches('/'));
    if !pairs.is_empty() {
        key.push('?');
        key.push_str(&pairs.join("&"));
    }
    if !body.is_empty() {
        key.push(' ');
        key.push_str(body);
    }
    key
}

/// FNV-1a: имя файла должно быть одним и тем же на любой машине и в любой
/// версии Rust, а `DefaultHasher` этого не обещает.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anix-cassette-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn key_ignores_parameter_order() {
        let a = key(
            "GET",
            "/filter/0",
            &[("b".into(), "2".into()), ("a".into(), "1".into())],
            "",
        );
        let b = key(
            "GET",
            "filter/0",
            &[("a".into(), "1".into()), ("b".into(), "2".into())],
            "",
        );
        assert_eq!(a, b);
        assert_eq!(a, "GET filter/0?a=1&b=2");
    }

    #[test]
    fn key_separates_bodies() {
        assert_ne!(
            key("POST", "filter/0", &[], r#"{"sort":0}"#),
            key("POST", "filter/0", &[], r#"{"sort":1}"#)
        );
    }

    #[test]
    fn replay_returns_what_was_recorded() {
        let dir = temp_dir("replay");
        let recorder = Cassette::new(&dir, CassetteMode::Record);
        let request = key("GET", "release/1", &[], "");
        assert!(recorder.play(&request).is_none(), "запись не читает старое");
        recorder.store(&request, 200, r#"{"code":0}"#);

        let player = Cassette::new(&dir, CassetteMode::Replay);
        let tape = player.play(&request).expect("ответ записан");
        assert_eq!((tape.status, tape.body.as_str()), (200, r#"{"code":0}"#));
        assert!(player.play(&key("GET", "release/2", &[], "")).is_none());
        let stats = player.stats();
        assert_eq!((stats.hits, stats.misses), (1, 1));
        assert_eq!(stats.missed, vec!["GET release/2".to_owned()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn random_requests_get_a_turn_number() {
        let cassette = Cassette::new(temp_dir("turns"), CassetteMode::Replay);
        assert_eq!(cassette.turn("GET release/random"), "GET release/random");
        assert_eq!(cassette.turn("GET release/random"), "GET release/random #2");
        // Обычный запрос остаётся собой, сколько его ни повторяй.
        assert_eq!(cassette.turn("GET release/609"), "GET release/609");
        assert_eq!(cassette.turn("GET release/609"), "GET release/609");
    }

    #[test]
    fn parse_reads_mode_and_dir() {
        let cassette = Cassette::parse("replay:/tmp/x").expect("разбирается");
        assert_eq!(cassette.mode(), CassetteMode::Replay);
        assert_eq!(cassette.dir(), Path::new("/tmp/x"));
        assert!(Cassette::parse("live:/tmp/x").is_none());
        assert!(Cassette::parse("replay:").is_none());
    }
}
