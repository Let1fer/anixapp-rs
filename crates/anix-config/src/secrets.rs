//! Хранилище секретов.
//!
//! Токены не должны лежать рядом с настройками: в `anixapp` они пишутся в открытый
//! `auth.json` (`electron/lib/accounts-store.js:86`), и повторять это не хочется.
//!
//! Хранилище — файл в приватном каталоге приложения, правами `0600`. Трейт
//! остаётся: подменять хранилище надо и тестам, и режиму «не запоминать вход».
//!
//! Системной связки ключей здесь больше нет (ADR-014). Она защищала токен
//! от чужих процессов под тем же пользователем, но на macOS спрашивала
//! разрешение заново после каждой пересборки и вешала окно до ответа.
//! Цена размена записана в ADR.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::ConfigError;

/// Куда складывать секреты.
pub trait SecretStore: Send + Sync + std::fmt::Debug {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError>;
    fn set(&self, key: &str, value: &str) -> Result<(), ConfigError>;
    fn delete(&self, key: &str) -> Result<(), ConfigError>;
}

/// Хранилище в памяти. Для тестов и для режима «не запоминать вход».
#[derive(Debug, Default)]
pub struct MemoryStore {
    entries: std::sync::Mutex<BTreeMap<String, String>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Содержимое под блокировкой.
    ///
    /// Отравленный мьютекс не повод падать: данные под ним — обычная карта,
    /// паника в чужом потоке не могла оставить её в противоречивом состоянии.
    fn entries(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError> {
        Ok(self.entries().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), ConfigError> {
        self.entries().insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), ConfigError> {
        self.entries().remove(key);
        Ok(())
    }
}

/// Файл в приватном каталоге приложения.
///
/// Формат — тот же JSON, что у настроек, но отдельным файлом: настройки
/// читает кто угодно (и мы сами их логируем), а секреты — нет.
///
/// Права `0600` выставляются при каждой записи, а не только при создании:
/// файл мог приехать из бэкапа или быть создан прежней версией.
#[derive(Debug)]
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn read(&self) -> Result<BTreeMap<String, String>, ConfigError> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => serde_json::from_str(&text).map_err(|source| ConfigError::Secrets {
                key: self.path.display().to_string(),
                source: Box::new(source),
            }),
            // Файла нет — это не ошибка, а первый запуск.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(source) => Err(ConfigError::Secrets {
                key: self.path.display().to_string(),
                source: Box::new(source),
            }),
        }
    }

    /// Чтение для записи: битый файл (обрыв питания, убитый процесс на
    /// Android) откладывается в `*.json.broken`, и запись начинается с
    /// пустого. Иначе `set` и `delete` падали бы на `read()` и ни войти
    /// заново, ни выйти было бы нельзя, пока файл не удалят руками.
    fn read_for_write(&self) -> Result<BTreeMap<String, String>, ConfigError> {
        match self.read() {
            Err(ConfigError::Secrets { source, .. }) if source.is::<serde_json::Error>() => {
                let aside = self.path.with_extension("json.broken");
                tracing::warn!(
                    "секреты не разобрались, файл отложен в {}: {source}",
                    aside.display()
                );
                std::fs::rename(&self.path, &aside).map_err(|source| ConfigError::Secrets {
                    key: self.path.display().to_string(),
                    source: Box::new(source),
                })?;
                Ok(BTreeMap::new())
            }
            other => other,
        }
    }

    fn write(&self, entries: &BTreeMap<String, String>) -> Result<(), ConfigError> {
        let fail = |source: Box<dyn std::error::Error + Send + Sync>| ConfigError::Secrets {
            key: self.path.display().to_string(),
            source,
        };
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| fail(Box::new(source)))?;
        }
        let json = serde_json::to_string(entries).map_err(|source| fail(Box::new(source)))?;

        // Через временный файл: оборванная запись не должна оставить
        // обрезанный JSON вместо токенов.
        // Создаётся сразу с `0600` — без окна, когда токен читаем всем, — и
        // сбрасывается на диск до `rename`: без `fsync` после обрыва питания
        // на месте файла оставался пустой (так было с настройками,
        // 2026-11-03).
        let temporary = self.path.with_extension("json.tmp");
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&temporary)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            Ok(())
        };
        write().map_err(|source| fail(Box::new(source)))?;
        // Файл мог остаться от прежней версии с другими правами.
        restrict(&temporary).map_err(|source| fail(Box::new(source)))?;
        std::fs::rename(&temporary, &self.path).map_err(|source| fail(Box::new(source)))
    }
}

/// Закрывает файл от всех, кроме владельца.
///
/// На Windows режимов нет: там доступ ограничивает ACL профиля, и менять
/// его руками — отдельная история с большей ценой, чем выигрыш.
#[cfg(unix)]
fn restrict(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

impl SecretStore for FileStore {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError> {
        Ok(self.read()?.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), ConfigError> {
        let mut entries = self.read_for_write()?;
        entries.insert(key.to_owned(), value.to_owned());
        self.write(&entries)
    }

    fn delete(&self, key: &str) -> Result<(), ConfigError> {
        let mut entries = self.read_for_write()?;
        if entries.remove(key).is_none() {
            return Ok(());
        }
        self.write(&entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_store_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::new(dir.path().join("secrets.json"));

        // Пустое хранилище — не ошибка, а первый запуск.
        assert_eq!(store.get("токен").unwrap(), None);

        store.set("токен", "секрет").unwrap();
        assert_eq!(store.get("токен").unwrap().as_deref(), Some("секрет"));

        store.set("токен", "другой").unwrap();
        assert_eq!(store.get("токен").unwrap().as_deref(), Some("другой"));

        store.delete("токен").unwrap();
        assert_eq!(store.get("токен").unwrap(), None);
        // Удаление несуществующего тоже проходит: это идемпотентная операция.
        store.delete("токен").unwrap();
    }

    #[test]
    fn corrupted_file_does_not_block_sign_in() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.json");
        // Так выглядит файл после обрыва питания без fsync.
        std::fs::write(&path, "").unwrap();
        let store = FileStore::new(&path);
        assert!(
            store.get("токен").is_err(),
            "чтение честно сообщает о поломке"
        );
        store.set("токен", "новый").unwrap();
        assert_eq!(store.get("токен").unwrap().as_deref(), Some("новый"));
        assert!(
            dir.path().join("secrets.json.broken").exists(),
            "битый файл отложен"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn file_store_keeps_others() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::new(dir.path().join("secrets.json"));
        store.set("первый", "a").unwrap();
        store.set("второй", "b").unwrap();
        store.delete("первый").unwrap();
        assert_eq!(store.get("второй").unwrap().as_deref(), Some("b"));
    }

    #[cfg(unix)]
    #[test]
    fn file_store_is_closed_from_others() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.json");
        let store = FileStore::new(&path);
        store.set("токен", "секрет").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "права {:o}", mode & 0o777);
    }

    #[test]
    fn file_store_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::new(dir.path().join("secrets.json"));
        store.set("токен", "секрет").unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "осталось {leftovers:?}");
    }

    #[test]
    fn memory_store_round_trips() {
        let store = MemoryStore::new();
        assert_eq!(store.get("a").unwrap(), None);
        store.set("a", "секрет").unwrap();
        assert_eq!(store.get("a").unwrap().as_deref(), Some("секрет"));
        store.delete("a").unwrap();
        assert_eq!(store.get("a").unwrap(), None);
    }

    #[test]
    fn deleting_absent_key_is_not_an_error() {
        assert!(MemoryStore::new().delete("нет такого").is_ok());
    }
}
