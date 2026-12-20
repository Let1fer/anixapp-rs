//! Ошибки хранилища.

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("не удалось прочитать {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("не удалось записать {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("повреждён файл настроек {path}: {source}")]
    Malformed {
        path: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("не удалось сериализовать настройки: {source}")]
    Serialize {
        #[source]
        source: serde_json::Error,
    },

    #[error("хранилище секретов отказало для ключа {key}: {source}")]
    Secrets {
        key: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}
