//! Ошибки клиента.
//!
//! Anixart отвечает HTTP 200 почти всегда, а о проблеме сообщает полем `code`
//! в теле (`{"code":2,"release":null}`), поэтому `Api` — самый частый вариант,
//! а не `Http`.

/// Ошибка обращения к API. Всегда несёт путь запроса: без него в логах
/// невозможно понять, какой из сотни эндпоинтов упал.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("не удалось собрать URL для {path}: {source}")]
    Url {
        path: String,
        #[source]
        source: url::ParseError,
    },

    #[error("сетевая ошибка на {path}: {source}")]
    Network {
        path: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("{path} ответил HTTP {status}")]
    Http { path: String, status: u16 },

    #[error("{path} вернул пустое тело (HTTP {status})")]
    Empty { path: String, status: u16 },

    #[error("{path} вернул не то, что ожидалось: {source} (начало тела: {preview})")]
    Malformed {
        path: String,
        preview: String,
        #[source]
        source: serde_json::Error,
    },

    /// HTTP 200, но `code` в теле не нулевой. Значение кода зависит от эндпоинта.
    #[error("{path} вернул code={code}")]
    Api { path: String, code: i32 },
}

/// Код, которым API отвечает на запрос к чужим данным без токена.
///
/// Форма подсказывает HTTP-статус, но приезжает он в теле при HTTP 200 —
/// как и все остальные коды.
pub const CODE_UNAUTHORIZED: i32 = 401;

impl ApiError {
    /// Это отказ по отсутствию или негодности токена.
    ///
    /// Отличать важно: тут надо предложить вход, а не показывать «ошибка API».
    pub fn is_unauthorized(&self) -> bool {
        self.code() == Some(CODE_UNAUTHORIZED)
    }

    /// Путь запроса, на котором произошла ошибка.
    pub fn path(&self) -> &str {
        match self {
            Self::Url { path, .. }
            | Self::Network { path, .. }
            | Self::Http { path, .. }
            | Self::Empty { path, .. }
            | Self::Malformed { path, .. }
            | Self::Api { path, .. } => path,
        }
    }

    /// Код из тела ответа, если ошибка именно доменная.
    pub fn code(&self) -> Option<i32> {
        match self {
            Self::Api { code, .. } => Some(*code),
            _ => None,
        }
    }
}
