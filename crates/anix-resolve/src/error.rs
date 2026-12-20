//! Ошибки размотки.

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("не удалось разобрать ссылку эмбеда {url}")]
    BadEmbed { url: String },

    #[error("в ссылке {url} нет type/id/hash — это не страница серии kodik")]
    NoVideoInfo { url: String },

    #[error("сетевая ошибка при обращении к {url}: {source}")]
    Network {
        url: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("{url} ответил HTTP {status}")]
    Http { url: String, status: u16 },

    #[error("{url} вернул не то, что ожидалось: {source}")]
    Malformed {
        url: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("не удалось расшифровать ссылку на видео: {reason}")]
    Decrypt { reason: String },

    #[error("в ответе {url} нет ни одной пригодной ссылки")]
    NoPlayableLinks { url: String },
}
