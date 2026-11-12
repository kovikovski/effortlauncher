//! Единый тип ошибки для всего бэкенда.
//!
//! Команды Tauri возвращают `Result<T, AppError>`. Чтобы ошибка доехала до фронтенда,
//! она должна уметь превращаться в JSON — поэтому `Serialize` написан руками и отдаёт
//! просто текст ошибки. В JS она прилетает как отклонённый Promise со строкой.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("ошибка файловой системы: {0}")]
    Io(#[from] std::io::Error),

    #[error("битый JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Invalid(String),

    #[error("инстанс «{0}» не найден")]
    InstanceNotFound(String),

    #[error("версия «{0}» не найдена в списке Mojang")]
    VersionNotFound(String),

    #[error("сеть: {0}")]
    Network(String),

    #[error("не удалось скачать {url}: {reason}")]
    Download { url: String, reason: String },

    #[error("битый архив: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("не поддерживается: {0}")]
    Unsupported(String),

    #[error("{0}")]
    NotSignedIn(String),

    #[error("инстанс «{0}» уже запущен")]
    AlreadyRunning(String),

    #[error("не удалось запустить игру: {0}")]
    Launch(String),

    #[error(transparent)]
    Tauri(#[from] tauri::Error),
}

impl From<reqwest::Error> for AppError {
    fn from(err: reqwest::Error) -> Self {
        // У reqwest текст ошибки короткий («error sending request»), а причина спрятана
        // в цепочке source — разворачиваем её, иначе непонятно, что случилось.
        let mut text = err.to_string();
        let mut source = std::error::Error::source(&err);
        while let Some(cause) = source {
            text.push_str(": ");
            text.push_str(&cause.to_string());
            source = cause.source();
        }
        AppError::Network(text)
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
