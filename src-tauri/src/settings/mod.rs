//! Настройки самого лаунчера: язык, раскладка, анимация при запуске и оформление
//! (акцентный цвет, своя картинка на фоне).
//!
//! Лежат в `<data>/settings.json`. Файла нет или он испорчен — берутся значения по умолчанию:
//! из-за битых настроек лаунчер не должен переставать открываться.

pub mod background;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

/// Самое сильное затемнение картинки фона, в процентах: при 100 её просто не видно.
pub const MAX_BACKGROUND_DIM: u8 = 90;
/// Самое сильное размытие картинки фона, в пикселях.
pub const MAX_BACKGROUND_BLUR: u8 = 20;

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
    pub appearance: Appearance,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            layout: Layout::Cards,
            startup_animation: true,
            appearance: Appearance::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    /// Акцентный цвет `#rrggbb`: кнопки «играть», курсор, выбранное.
    pub accent: String,
    /// Картинка фона — имя файла в `<data>/backgrounds/`. Ставят и убирают её только
    /// команды фона (см. `SettingsStore::set_background`), не сохранение настроек.
    pub background: Option<String>,
    /// Затемнение картинки, проценты: 0…`MAX_BACKGROUND_DIM`.
    pub background_dim: u8,
    /// Размытие картинки, пиксели: 0…`MAX_BACKGROUND_BLUR`.
    pub background_blur: u8,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "#4ee38a".to_string(),
            background: None,
            // Чтобы текст поверх любой картинки читался сразу, без подкручивания.
            background_dim: 55,
            background_blur: 0,
        }
    }
}

impl Settings {
    /// Проверяет то, что пришло из интерфейса.
    fn check(&self) -> Result<()> {
        let appearance = &self.appearance;
        if !is_hex_color(&appearance.accent) {
            return Err(AppError::Invalid(format!(
                "акцентный цвет должен быть вида #rrggbb, а не {:?}",
                appearance.accent
            )));
        }
        if appearance.background_dim > MAX_BACKGROUND_DIM
            || appearance.background_blur > MAX_BACKGROUND_BLUR
        {
            return Err(AppError::Invalid(format!(
                "затемнение фона 0–{MAX_BACKGROUND_DIM}%, размытие 0–{MAX_BACKGROUND_BLUR} px"
            )));
        }
        Ok(())
    }
}

fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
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

    /// Сохраняет то, что человек выбрал в интерфейсе. Картинку фона так не поменять:
    /// интерфейс не должен указывать лаунчеру на произвольные файлы.
    pub fn save_choice(&self, mut settings: Settings) -> Result<Settings> {
        settings.check()?;
        let mut current = self.lock();
        settings.appearance.background = current.appearance.background.clone();
        self.write(&mut current, settings)
    }

    /// Меняет только картинку фона. Возвращает новые настройки и прежнюю картинку —
    /// её файл теперь можно удалить.
    pub fn set_background(&self, file: Option<String>) -> Result<(Settings, Option<String>)> {
        let mut current = self.lock();
        let mut settings = current.clone();
        let previous = std::mem::replace(&mut settings.appearance.background, file);
        let saved = self.write(&mut current, settings)?;
        Ok((saved, previous))
    }

    /// Замок держим и на время записи: два сохранения подряд не перемешаются в файле.
    fn write(&self, current: &mut Settings, settings: Settings) -> Result<Settings> {
        write_atomically(&self.path, &serde_json::to_vec_pretty(&settings)?)?;
        *current = settings.clone();
        Ok(settings)
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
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
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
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

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let tmp = tempfile::tempdir().unwrap();
        let store = SettingsStore::load(tmp.path().join("settings.json"));
        (tmp, store)
    }

    #[test]
    fn missing_file_gives_defaults() {
        let (_tmp, store) = store();
        assert_eq!(store.get(), Settings::default());
    }

    #[test]
    fn saved_settings_survive_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nested").join("settings.json");
        let mut wanted = Settings {
            language: Language::En,
            layout: Layout::List,
            startup_animation: false,
            appearance: Appearance::default(),
        };
        wanted.appearance.accent = "#B05C5C".to_string();
        wanted.appearance.background_blur = 8;

        SettingsStore::load(&path)
            .save_choice(wanted.clone())
            .unwrap();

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
        // Так выглядел файл до появления оформления.
        let settings: Settings = serde_json::from_str(r#"{"language": "ru"}"#).unwrap();
        assert_eq!(settings.language, Language::Ru);
        assert_eq!(settings.layout, Layout::Cards);
        assert!(settings.startup_animation);
        assert_eq!(settings.appearance, Appearance::default());
    }

    #[test]
    fn bad_choices_are_rejected() {
        let (_tmp, store) = store();
        for accent in ["green", "#12345", "#1234567", "#12345g", "4ee38a#"] {
            let mut settings = Settings::default();
            settings.appearance.accent = accent.to_string();
            assert!(store.save_choice(settings).is_err(), "{accent:?}");
        }
        let mut too_dark = Settings::default();
        too_dark.appearance.background_dim = MAX_BACKGROUND_DIM + 1;
        assert!(store.save_choice(too_dark).is_err());
        assert_eq!(store.get(), Settings::default(), "ничего не записалось");
    }

    #[test]
    fn interface_cannot_point_background_at_any_file() {
        let (_tmp, store) = store();
        store
            .set_background(Some("background-1.png".to_string()))
            .unwrap();

        let mut sneaky = Settings::default();
        sneaky.appearance.background = Some("../../.ssh/id_ed25519".to_string());
        let saved = store.save_choice(sneaky).unwrap();

        assert_eq!(
            saved.appearance.background.as_deref(),
            Some("background-1.png")
        );
    }

    #[test]
    fn changing_background_reports_the_previous_one() {
        let (_tmp, store) = store();
        let (_, previous) = store
            .set_background(Some("background-1.png".into()))
            .unwrap();
        assert_eq!(previous, None);
        let (saved, previous) = store
            .set_background(Some("background-2.jpg".into()))
            .unwrap();
        assert_eq!(previous.as_deref(), Some("background-1.png"));
        assert_eq!(
            saved.appearance.background.as_deref(),
            Some("background-2.jpg")
        );
        let (_, previous) = store.set_background(None).unwrap();
        assert_eq!(previous.as_deref(), Some("background-2.jpg"));
    }

    #[test]
    fn json_matches_the_frontend_types() {
        assert_eq!(
            serde_json::to_string(&Settings::default()).unwrap(),
            r##"{"language":"auto","layout":"cards","startupAnimation":true,"appearance":{"accent":"#4ee38a","background":null,"backgroundDim":55,"backgroundBlur":0}}"##
        );
    }
}
