//! Единый тип ошибки для всего бэкенда.
//!
//! Команды Tauri возвращают `Result<T, AppError>`. В JS ошибка прилетает как отклонённый
//! Promise с объектом `{ kind, message, ...данные }`:
//! - `kind` — код ошибки, по нему интерфейс берёт перевод на выбранный язык;
//! - данные (`name`, `version`, `url`, `detail`) подставляются в перевод;
//! - `message` — готовый русский текст на случай, если перевода для кода нет.
//!
//! `detail` — техническая подробность (текст ошибки ОС, сети, архива). Её не переводим:
//! она нужна, чтобы понять, что сломалось, а не чтобы красиво читаться.

use serde::ser::SerializeMap;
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

    #[error("{text}", text = crate::auth::NOT_SIGNED_IN)]
    NotSignedIn,

    #[error("версия {version} нужна инстансу «{name}» — сначала поменяй ему версию или удали его")]
    VersionInUse { version: String, name: String },

    #[error("не получилось убрать в корзину: {0}")]
    Trash(String),

    #[error("инстанс «{0}» уже запущен")]
    AlreadyRunning(String),

    #[error("не удалось запустить игру: {0}")]
    Launch(String),

    #[error("это не картинка: подойдут PNG, JPEG, WebP и GIF")]
    NotAnImage,

    #[error("картинка больше {max_mb} МБ")]
    ImageTooLarge { max_mb: u32 },

    /// У мода нет файла под версию игры и ядро сборки.
    #[error("у мода нет версии для Minecraft {version} на {loader}")]
    ModUnavailable { version: String, loader: String },

    /// Автор мода на CurseForge запретил скачивание из сторонних лаунчеров.
    #[error("автор мода запретил скачивать его из лаунчеров — скачай на сайте: {url}")]
    ModDownloadBlocked { url: String },

    /// CurseForge не пустил ключ к этому разделу API (403) — например, к поиску.
    #[error("CurseForge не дал доступ: у ключа API нет прав на этот запрос")]
    CurseForgeForbidden,

    /// Лаунчер собран без ключа CurseForge — этот источник недоступен.
    #[error("CurseForge недоступен: лаунчер собран без ключа API")]
    CurseForgeKeyMissing,

    /// В папке сборки нет такого мода (ресурспака, шейдера) — ни включённым, ни выключенным.
    #[error("«{0}» больше нет в папке сборки")]
    ContentMissing(String),

    /// Включить или выключить нельзя: на этом месте уже лежит файл с тем же именем.
    #[error("«{0}» лежит в сборке дважды — включённым и выключенным; убери лишний файл руками")]
    ContentClash(String),

    #[error("это не код комнаты: в нём 16 букв и цифр")]
    RoomCode,

    #[error("это твоя же комната — код нужен друзьям")]
    RoomOwn,

    #[error("мир друга сейчас закрыт")]
    RoomClosed,

    #[error("плеер: {0}")]
    Media(String),

    // Вход через Ely.by есть только в отладочной сборке; в релизе этих ошибок не бывает.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    #[error("Minecraft 1.12.2 и старше на Linux не запускается без программы xrandr — установи её")]
    NeedsXrandr,

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("Ely.by: неверный логин или пароль")]
    ElyCredentials,

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("Ely.by: на аккаунте включена двухфакторная защита — нужен код из приложения")]
    ElyTwoFactor,

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("Ely.by: вход устарел — войди заново на странице «аккаунт»")]
    ElySession,

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("хранилище паролей системы: {0}")]
    Keyring(String),

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("в хранилище паролей системы нет связки ключей по умолчанию — её нужно создать")]
    KeyringMissing,

    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    #[error("хранилище паролей системы заперто, а окно с паролем от связки ключей закрыли")]
    KeyringLocked,

    #[error(transparent)]
    Tauri(#[from] tauri::Error),
}

impl AppError {
    /// Код ошибки для интерфейса. Те же строки — ключи переводов в `src/i18n.ts`.
    fn kind(&self) -> &'static str {
        match self {
            AppError::Io(_) => "io",
            AppError::Json(_) => "json",
            AppError::Invalid(_) => "invalid",
            AppError::InstanceNotFound(_) => "instanceNotFound",
            AppError::VersionNotFound(_) => "versionNotFound",
            AppError::Network(_) => "network",
            AppError::Download { .. } => "download",
            AppError::Zip(_) => "zip",
            AppError::Unsupported(_) => "unsupported",
            AppError::NotSignedIn => "notSignedIn",
            AppError::AlreadyRunning(_) => "alreadyRunning",
            AppError::VersionInUse { .. } => "versionInUse",
            AppError::Trash(_) => "trash",
            AppError::Launch(_) => "launch",
            AppError::NotAnImage => "notAnImage",
            AppError::ImageTooLarge { .. } => "imageTooLarge",
            AppError::ModUnavailable { .. } => "modUnavailable",
            AppError::ModDownloadBlocked { .. } => "modDownloadBlocked",
            AppError::CurseForgeKeyMissing => "curseForgeKeyMissing",
            AppError::CurseForgeForbidden => "curseForgeForbidden",
            AppError::ContentMissing(_) => "contentMissing",
            AppError::ContentClash(_) => "contentClash",
            AppError::RoomCode => "roomCode",
            AppError::RoomOwn => "roomOwn",
            AppError::RoomClosed => "roomClosed",
            AppError::Media(_) => "media",
            AppError::NeedsXrandr => "needsXrandr",
            AppError::ElyCredentials => "elyCredentials",
            AppError::ElyTwoFactor => "elyTwoFactor",
            AppError::ElySession => "elySession",
            AppError::Keyring(_) => "keyring",
            AppError::KeyringMissing => "keyringMissing",
            AppError::KeyringLocked => "keyringLocked",
            AppError::Tauri(_) => "tauri",
        }
    }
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
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("kind", self.kind())?;
        match self {
            AppError::InstanceNotFound(name)
            | AppError::AlreadyRunning(name)
            | AppError::ContentMissing(name)
            | AppError::ContentClash(name) => map.serialize_entry("name", name)?,
            AppError::VersionNotFound(version) => map.serialize_entry("version", version)?,
            AppError::VersionInUse { version, name } => {
                map.serialize_entry("version", version)?;
                map.serialize_entry("name", name)?;
            }
            AppError::Download { url, reason } => {
                map.serialize_entry("url", url)?;
                map.serialize_entry("detail", reason)?;
            }
            AppError::Invalid(text)
            | AppError::Network(text)
            | AppError::Unsupported(text)
            | AppError::Launch(text)
            | AppError::Trash(text)
            | AppError::Media(text)
            | AppError::Keyring(text) => map.serialize_entry("detail", text)?,
            AppError::Io(err) => map.serialize_entry("detail", &err.to_string())?,
            AppError::Json(err) => map.serialize_entry("detail", &err.to_string())?,
            AppError::Zip(err) => map.serialize_entry("detail", &err.to_string())?,
            AppError::Tauri(err) => map.serialize_entry("detail", &err.to_string())?,
            // В отладочной сборке интерфейс подскажет, как запустить игру без входа.
            AppError::NotSignedIn => map.serialize_entry("devBuild", &cfg!(debug_assertions))?,
            AppError::ImageTooLarge { max_mb } => map.serialize_entry("maxMb", max_mb)?,
            AppError::ModUnavailable { version, loader } => {
                map.serialize_entry("version", version)?;
                map.serialize_entry("loader", loader)?;
            }
            AppError::ModDownloadBlocked { url } => map.serialize_entry("url", url)?,
            AppError::NotAnImage
            | AppError::RoomCode
            | AppError::RoomOwn
            | AppError::RoomClosed
            | AppError::NeedsXrandr
            | AppError::ElyCredentials
            | AppError::ElyTwoFactor
            | AppError::ElySession
            | AppError::KeyringMissing
            | AppError::KeyringLocked
            | AppError::CurseForgeKeyMissing
            | AppError::CurseForgeForbidden => {}
        }
        map.serialize_entry("message", &self.to_string())?;
        map.end()
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    fn json(err: AppError) -> serde_json::Value {
        serde_json::to_value(err).unwrap()
    }

    #[test]
    fn errors_reach_the_frontend_as_code_and_data() {
        let running = json(AppError::AlreadyRunning("Мир".to_string()));
        assert_eq!(running["kind"], "alreadyRunning");
        assert_eq!(running["name"], "Мир");
        assert_eq!(running["message"], "инстанс «Мир» уже запущен");

        let download = json(AppError::Download {
            url: "https://example.invalid/a.jar".to_string(),
            reason: "404".to_string(),
        });
        assert_eq!(download["kind"], "download");
        assert_eq!(download["url"], "https://example.invalid/a.jar");
        assert_eq!(download["detail"], "404");

        let io = json(std::io::Error::other("диск сгорел").into());
        assert_eq!(io["kind"], "io");
        assert_eq!(io["detail"], "диск сгорел");

        let signed_out = json(AppError::NotSignedIn);
        assert_eq!(signed_out["devBuild"], cfg!(debug_assertions));
    }
}
