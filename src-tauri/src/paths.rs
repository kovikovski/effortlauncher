//! Где лаунчер хранит свои данные.
//!
//! Пути нигде не пишутся руками: корень отдаёт Tauri (Linux — `~/.local/share/<identifier>`,
//! Windows — `%APPDATA%\<identifier>`), дальше всё собирается через `join`.
//!
//! ```text
//! <data>/
//!   settings.json                  настройки самого лаунчера: язык, раскладка, оформление
//!   backgrounds/                   своя картинка на фоне (копия, а не ссылка на оригинал)
//!   instances/<id>/instance.json   настройки инстанса
//!   instances/<id>/minecraft/      папка игры: миры, моды, options.txt
//!   instances/<id>/natives/        распакованные нативные библиотеки (старые версии)
//!   meta/                          список версий и описания версий от Mojang
//!   versions/<версия>/<версия>.jar client.jar
//!   libraries/                     библиотеки, общие для всех инстансов
//!   assets/                        звуки, языки, текстуры — тоже общие
//!   java/<component>/              Java от Mojang под конкретные версии игры
//! ```

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, Result};

#[derive(Debug, Clone)]
pub struct Dirs {
    root: PathBuf,
}

impl Dirs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Папка данных лаунчера целиком (для `{ROOT}` в установщиках ядер).
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    pub fn backgrounds(&self) -> PathBuf {
        self.root.join("backgrounds")
    }

    pub fn meta(&self) -> PathBuf {
        self.root.join("meta")
    }

    pub fn version_json(&self, version: &str) -> Result<PathBuf> {
        let version = safe_name(version)?;
        Ok(self.meta().join("versions").join(format!("{version}.json")))
    }

    /// Скачанные версии игры: по папке на версию.
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn client_jar(&self, version: &str) -> Result<PathBuf> {
        let version = safe_name(version)?;
        Ok(self.versions().join(version).join(format!("{version}.jar")))
    }

    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn java(&self) -> PathBuf {
        self.root.join("java")
    }
}

/// Имя из сети или от пользователя, которое станет одной папкой или файлом.
/// Пропускает только простое имя: без разделителей, без `..`, без абсолютных путей.
pub fn safe_name(name: &str) -> Result<&str> {
    let mut components = Path::new(name).components();
    let is_plain =
        matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
    // Обратный слэш на Linux — обычный символ имени, а на Windows — разделитель.
    // Запрещаем везде, чтобы поведение было одинаковым.
    if is_plain && !name.contains(['/', '\\']) {
        Ok(name)
    } else {
        Err(AppError::Invalid(format!("недопустимое имя: {name:?}")))
    }
}

/// Относительный путь из сети (`com/mojang/x/1.0/x-1.0.jar`), который будет приклеен
/// к нашей папке. Не даёт вылезти наружу через `..` или абсолютный путь.
pub fn safe_relative(path: &str) -> Result<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.split('/') {
        result.push(safe_name(part)?);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_accepts_only_plain_names() {
        for good in ["1.21.4", "24w14a", "мир", "java-runtime-gamma", "a b"] {
            assert_eq!(safe_name(good).unwrap(), good);
        }
        for bad in ["", ".", "..", "a/b", "a\\b", "/abs", "../x", "x/.."] {
            assert!(safe_name(bad).is_err(), "{bad:?} должно быть отклонено");
        }
    }

    #[test]
    fn safe_relative_keeps_paths_inside() {
        assert_eq!(
            safe_relative("com/mojang/brigadier/1.0/brigadier-1.0.jar").unwrap(),
            Path::new("com")
                .join("mojang")
                .join("brigadier")
                .join("1.0")
                .join("brigadier-1.0.jar")
        );
        for bad in [
            "../etc/passwd",
            "a/../../b",
            "/etc/passwd",
            "a//b",
            "",
            "a/b/",
        ] {
            assert!(safe_relative(bad).is_err(), "{bad:?} должно быть отклонено");
        }
    }

    #[test]
    fn version_paths_reject_tricky_ids() {
        let dirs = Dirs::new("data");
        assert!(dirs.client_jar("../../evil").is_err());
        assert!(dirs.version_json("a/b").is_err());
        assert_eq!(
            dirs.client_jar("1.21.4").unwrap(),
            Path::new("data")
                .join("versions")
                .join("1.21.4")
                .join("1.21.4.jar")
        );
    }
}
