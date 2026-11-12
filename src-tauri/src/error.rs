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

    #[error("ошибка сети: {0}")]
    Http(#[from] reqwest::Error),

    #[error("файл {file} скачался повреждённым: SHA1 {actual}, а должен быть {expected}")]
    Sha1Mismatch {
        file: String,
        expected: String,
        actual: String,
    },

    /// Пользователь нажал «Отмена». Это не поломка — интерфейс ошибку не показывает.
    #[error("отменено")]
    Cancelled,

    #[error("версии Minecraft «{0}» нет в списке версий")]
    VersionNotFound(String),

    #[error("{0}")]
    Invalid(String),

    #[error("инстанс «{0}» не найден")]
    InstanceNotFound(String),

    #[error(transparent)]
    Tauri(#[from] tauri::Error),
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
