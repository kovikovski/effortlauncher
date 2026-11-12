//! Настройки самого лаунчера: язык, раскладка главного окна, анимация при запуске.
//!
//! Лежат в `<data>/settings.json`. Файла нет или он испорчен — берутся значения по умолчанию:
//! из-за битых настроек лаунчер не должен переставать открываться.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Как в системе: решает интерфейс по языку WebView.
    #[default]
    Auto,
    Ru,
    En,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Сетка карточек инстансов.
    #[default]
    Cards,
    /// Список слева, выбранный инстанс справа.
    List,
}

/// `default` на всей структуре: поле, которого нет в файле (его записала старая версия
/// лаунчера), получает значение по умолчанию, а не ломает чтение.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub layout: Layout,
    pub startup_animation: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            layout: Layout::Cards,
            startup_animation: true,
        }
    }
}

pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let current = read(&path).unwrap_or_else(|err| {
            eprintln!(
                "настройки {} не читаются, беру по умолчанию: {err}",
                path.display()
            );
            Settings::default()
        });
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.lock().clone()
    }

    pub fn save(&self, settings: Settings) -> Result<Settings> {
        // Замок держим и на время записи: два сохранения подряд не перемешаются в файле.
        let mut current = self.lock();
        write_atomically(&self.path, &serde_json::to_vec_pretty(&settings)?)?;
        *current = settings.clone();
        Ok(settings)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Settings> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn read(path: &Path) -> Result<Settings> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        // Первый запуск: файла ещё нет.
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(err.into()),
    }
}

/// Пишет во временный файл рядом и переименовывает. Если лаунчер упадёт посреди записи,
/// останется старый целый файл, а не половина нового.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let store = SettingsStore::load(tmp.path().join("settings.json"));
        assert_eq!(store.get(), Settings::default());
    }

    #[test]
    fn saved_settings_survive_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nested").join("settings.json");
        let wanted = Settings {
            language: Language::En,
            layout: Layout::List,
            startup_animation: false,
        };

        SettingsStore::load(&path).save(wanted.clone()).unwrap();

        assert_eq!(SettingsStore::load(&path).get(), wanted);
        assert!(!tmp.path().join("nested").join("settings.json.tmp").exists());
    }

    #[test]
    fn broken_file_does_not_stop_the_launcher() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        fs::write(&path, "{ это не json").unwrap();
        assert_eq!(SettingsStore::load(&path).get(), Settings::default());
    }

    #[test]
    fn missing_fields_get_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"language": "ru"}"#).unwrap();
        assert_eq!(settings.language, Language::Ru);
        assert_eq!(settings.layout, Layout::Cards);
        assert!(settings.startup_animation);
    }

    #[test]
    fn json_matches_the_frontend_types() {
        assert_eq!(
            serde_json::to_string(&Settings::default()).unwrap(),
            r#"{"language":"auto","layout":"cards","startupAnimation":true}"#
        );
    }
}
