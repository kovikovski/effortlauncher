//! Настройки самого лаунчера: язык, раскладка, анимация при запуске и оформление —
//! «конструктор»: акцент, своя картинка на фоне, шрифт, масштаб, углы, эффекты.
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
/// Масштаб интерфейса, проценты.
pub const SCALE_RANGE: std::ops::RangeInclusive<u8> = 80..=150;
/// Непрозрачность панелей поверх картинки фона, проценты: ниже 40 текст уже не читается.
pub const PANEL_OPACITY_RANGE: std::ops::RangeInclusive<u8> = 40..=100;
/// Память для игры, МБ: меньше 512 не запустится даже ванилла, больше 64 ГБ — явно ошибка.
pub const MEMORY_RANGE: std::ops::RangeInclusive<u32> = 512..=65_536;
/// Длина путей и строки аргументов Java — с запасом, но не бесконечно.
const MAX_JAVA_TEXT: usize = 2_000;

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
    Cards,
    /// Список слева, выбранный инстанс справа.
    List,
    /// Плотная таблица: строка на инстанс.
    Compact,
    /// «Витрина»: выбранный инстанс крупно, остальные лентой внизу.
    #[default]
    Focus,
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
    pub java: JavaSettings,
    /// Порядок в папке игры: служебное прячется, старые логи чистятся (instances::tidy).
    pub tidy_game_folder: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            layout: Layout::Focus,
            startup_animation: false,
            appearance: Appearance::default(),
            java: JavaSettings::default(),
            tidy_game_folder: true,
        }
    }
}

/// Java для игры — общие для всех инстансов (свои на инстанс — потом).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JavaSettings {
    /// Сколько памяти игре можно занять, МБ (`-Xmx`).
    pub memory_mb: u32,
    /// Своя Java — путь к `java` (`javaw.exe` на Windows). `None` или пусто — та, что нужна
    /// версии игры, от Mojang (качается сама).
    pub path: Option<String>,
    /// Дополнительные аргументы Java через пробел — для опытных (`-XX:+UseZGC`…).
    pub jvm_args: String,
    /// Подстраивать Java под сборки с модами (`launch::tuning`).
    pub auto_tune: bool,
}

impl Default for JavaSettings {
    fn default() -> Self {
        Self {
            // Столько же по умолчанию даёт официальный лаунчер.
            memory_mb: 2048,
            path: None,
            jvm_args: String::new(),
            auto_tune: true,
        }
    }
}

impl JavaSettings {
    /// Своя Java, если она указана (пустое поле — всё равно что не указана).
    pub fn custom_path(&self) -> Option<&str> {
        self.path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
    }

    /// Дополнительные аргументы Java по одному.
    pub fn extra_args(&self) -> Vec<String> {
        self.jvm_args
            .split_whitespace()
            .map(str::to_string)
            .collect()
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
    /// Непрозрачность панелей поверх картинки фона, проценты (`PANEL_OPACITY_RANGE`).
    pub panel_opacity: u8,
    pub font: Font,
    /// Масштаб всего интерфейса, проценты (`SCALE_RANGE`).
    pub scale: u8,
    pub corners: Corners,
    pub rail_side: RailSide,
    /// Стиль элементов: переключатели, флажки, карточки, отклик кнопок.
    pub ui_style: UiStyle,
    /// Как выглядят пункты панели разделов: текст, значки с текстом или одни значки.
    pub rail_style: RailStyle,
    /// Значки рядом с надписями: на вкладках настроек, кнопках.
    pub icons: bool,
    /// Переходы и появления элементов. Выключено — интерфейс просто переключается.
    pub animations: bool,
    /// Как одна страница сменяет другую.
    pub page_animation: PageAnimation,
    /// Скорость всех заметных анимаций: переходов, островка, подсветки на панели.
    pub animation_speed: AnimationSpeed,
    /// Свечение вокруг выбранного и кнопок.
    pub glow: bool,
    /// Мигающий курсор после заголовков. Выключено — курсор просто стоит.
    pub cursor_blink: bool,
    /// Плеер-«островок»: что играет в системе, кнопки, громкость.
    pub show_player: bool,
    /// С какого края окна растёт островок.
    pub player_place: PlayerPlace,
    /// Полоски спектра по бокам островка — «как cava».
    pub visualizer: bool,
    /// Островок уезжает за край окна, когда ничего не играет и не стоит на паузе.
    /// Выключено — висит всегда («ничего не играет»), как в первых версиях.
    pub player_auto_hide: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "#a5f8dc".to_string(),
            background: None,
            // Чтобы текст поверх любой картинки читался сразу, без подкручивания.
            background_dim: 6,
            background_blur: 0,
            panel_opacity: 78,
            font: Font::Manrope,
            scale: 100,
            corners: Corners::Rounded,
            rail_side: RailSide::Left,
            ui_style: UiStyle::Modern,
            rail_style: RailStyle::Full,
            icons: true,
            animations: true,
            page_animation: PageAnimation::Rise,
            animation_speed: AnimationSpeed::Normal,
            glow: true,
            cursor_blink: true,
            show_player: true,
            player_place: PlayerPlace::Top,
            visualizer: true,
            player_auto_hide: true,
        }
    }
}

/// Шрифты, вшитые в лаунчер (лицензия OFL), плюс моноширинный шрифт системы.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    #[default]
    Manrope,
    Jetbrains,
    Iosevka,
    /// IBM Plex Mono.
    Plex,
    /// Fira Code.
    Fira,
    /// Source Code Pro.
    SourceCode,
    System,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Corners {
    /// Острые, как в терминале.
    #[default]
    Sharp,
    Rounded,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayerPlace {
    /// Сверху по центру, как островок в панели.
    #[default]
    Top,
    Bottom,
}

/// С какой стороны окна панель иконок.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RailSide {
    #[default]
    Left,
    Right,
}

/// Стиль элементов интерфейса.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiStyle {
    /// Переключатели-сегменты, тумблеры, спокойные карточки с откликом на мышь.
    #[default]
    Modern,
    /// Как в первых версиях: «● ○», обычные флажки, все кнопки «играть» в акценте.
    Classic,
}

/// Вид пунктов панели разделов.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RailStyle {
    /// Узкая, одни значки; под мышью выезжает и отодвигает страницу — значки с надписями.
    /// Пока бета.
    Auto,
    /// Только надписи, строки разделены линиями — как в первых версиях.
    Text,
    /// Значок и надпись.
    #[default]
    Full,
    /// Одни значки: панель узкая, надпись — во всплывающей подсказке.
    Icons,
}

/// Переход между страницами.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageAnimation {
    /// Новая страница всплывает снизу и проявляется, старая быстро гаснет.
    #[default]
    Rise,
    /// Просто растворение одной в другой.
    Fade,
    /// Страницы листаются вбок.
    Slide,
    /// Вертикальный «свайп», как воркспейсы в Hyprland, — как в первых версиях.
    Swipe,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimationSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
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
        let java = &self.java;
        if !MEMORY_RANGE.contains(&java.memory_mb) {
            return Err(AppError::Invalid(format!(
                "память для игры {}–{} МБ, а не {}",
                MEMORY_RANGE.start(),
                MEMORY_RANGE.end(),
                java.memory_mb
            )));
        }
        if java
            .path
            .as_ref()
            .is_some_and(|path| path.len() > MAX_JAVA_TEXT)
            || java.jvm_args.len() > MAX_JAVA_TEXT
        {
            return Err(AppError::Invalid(
                "путь к Java или аргументы Java слишком длинные".to_string(),
            ));
        }
        if !SCALE_RANGE.contains(&appearance.scale)
            || !PANEL_OPACITY_RANGE.contains(&appearance.panel_opacity)
        {
            return Err(AppError::Invalid(format!(
                "масштаб {}–{}%, непрозрачность панелей {}–{}%",
                SCALE_RANGE.start(),
                SCALE_RANGE.end(),
                PANEL_OPACITY_RANGE.start(),
                PANEL_OPACITY_RANGE.end()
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
        Ok(text) => {
            let mut value: serde_json::Value = serde_json::from_str(&text)?;
            migrate(&mut value);
            Ok(serde_json::from_value(value)?)
        }
        // Первый запуск: файла ещё нет.
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(err) => Err(err.into()),
    }
}

/// Переводит то, что записали старые версии лаунчера, на нынешние поля — чтобы обновление
/// не сбрасывало выбор человека.
///
/// Плеер раньше был одним полем `player`: `"off"`, `"top"`, `"bottom"` или `"right"` (колонка
/// справа — её больше нет, такой плеер встаёт на место по умолчанию).
fn migrate(value: &mut serde_json::Value) {
    let Some(appearance) = value
        .get_mut("appearance")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    let Some(old) = appearance.remove("player") else {
        return;
    };
    match old.as_str() {
        Some("off") => {
            appearance.entry("showPlayer").or_insert(false.into());
        }
        Some(place @ ("top" | "bottom")) => {
            appearance.entry("playerPlace").or_insert(place.into());
        }
        _ => {}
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
            java: JavaSettings {
                memory_mb: 6144,
                path: Some("/usr/lib/jvm/java-21/bin/java".to_string()),
                jvm_args: "-XX:+UseZGC".to_string(),
                auto_tune: false,
            },
            tidy_game_folder: false,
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
        assert_eq!(settings.layout, Layout::Focus);
        assert!(!settings.startup_animation);
        assert_eq!(settings.appearance, Appearance::default());
    }

    #[test]
    fn java_settings_are_checked_and_read() {
        let (_tmp, store) = store();
        for memory_mb in [0, 256, 511, 70_000] {
            let mut settings = Settings::default();
            settings.java.memory_mb = memory_mb;
            assert!(store.save_choice(settings).is_err(), "{memory_mb} МБ");
        }
        let mut long = Settings::default();
        long.java.jvm_args = "-X".repeat(MAX_JAVA_TEXT);
        assert!(store.save_choice(long).is_err());

        let java = JavaSettings {
            memory_mb: 4096,
            path: Some("  ".to_string()),
            jvm_args: "  -XX:+UseZGC   -Dfoo=bar ".to_string(),
            auto_tune: true,
        };
        assert_eq!(java.custom_path(), None, "пустой путь — Java от Mojang");
        assert_eq!(java.extra_args(), ["-XX:+UseZGC", "-Dfoo=bar"]);
        let custom = JavaSettings {
            path: Some(" /opt/java/bin/java ".to_string()),
            ..java
        };
        assert_eq!(custom.custom_path(), Some("/opt/java/bin/java"));
    }

    #[test]
    fn old_player_setting_is_carried_over() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        let file = |player: &str| {
            format!(
                r##"{{"language":"en","appearance":{{"accent":"#f28cb1","backgroundDim":90,"player":"{player}"}}}}"##
            )
        };
        let load = |player: &str| {
            fs::write(&path, file(player)).unwrap();
            SettingsStore::load(&path).get()
        };

        let hidden = load("off");
        assert!(!hidden.appearance.show_player);
        // Остальной выбор человека на месте.
        assert_eq!(hidden.language, Language::En);
        assert_eq!(hidden.appearance.accent, "#f28cb1");
        assert_eq!(hidden.appearance.background_dim, 90);

        let bottom = load("bottom");
        assert!(bottom.appearance.show_player);
        assert_eq!(bottom.appearance.player_place, PlayerPlace::Bottom);

        let right = load("right");
        assert!(right.appearance.show_player);
        assert_eq!(right.appearance.player_place, PlayerPlace::Top);
    }

    #[test]
    fn every_layout_has_a_name_in_the_file() {
        for (layout, name) in [
            (Layout::Cards, "cards"),
            (Layout::List, "list"),
            (Layout::Compact, "compact"),
            (Layout::Focus, "focus"),
        ] {
            assert_eq!(
                serde_json::to_string(&layout).unwrap(),
                format!("\"{name}\"")
            );
            assert_eq!(
                serde_json::from_str::<Layout>(&format!("\"{name}\"")).unwrap(),
                layout
            );
        }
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
        for scale in [79, 151, 0, 255] {
            let mut settings = Settings::default();
            settings.appearance.scale = scale;
            assert!(store.save_choice(settings).is_err(), "масштаб {scale}");
        }
        let mut invisible = Settings::default();
        invisible.appearance.panel_opacity = 39;
        assert!(store.save_choice(invisible).is_err());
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
            concat!(
                r##"{"language":"auto","layout":"focus","startupAnimation":false,"appearance":{"##,
                r##""accent":"#a5f8dc","background":null,"backgroundDim":6,"backgroundBlur":0,"##,
                r##""panelOpacity":78,"font":"manrope","scale":100,"corners":"rounded","##,
                r##""railSide":"left","uiStyle":"modern","railStyle":"full","icons":true,"##,
                r##""animations":true,"pageAnimation":"rise","animationSpeed":"normal","##,
                r##""glow":true,"cursorBlink":true,"##,
                r##""showPlayer":true,"playerPlace":"top","visualizer":true,"##,
                r##""playerAutoHide":true},"##,
                r##""java":{"memoryMb":2048,"path":null,"jvmArgs":"","autoTune":true},"tidyGameFolder":true}"##
            )
        );
    }

    #[test]
    fn new_fonts_have_the_names_the_interface_uses() {
        for (font, name) in [
            (Font::Plex, "plex"),
            (Font::Fira, "fira"),
            (Font::SourceCode, "sourcecode"),
        ] {
            assert_eq!(serde_json::to_value(font).unwrap(), name);
        }
    }

    #[test]
    fn interface_choices_survive_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        let mut wanted = Settings::default();
        wanted.appearance.font = Font::Iosevka;
        wanted.appearance.scale = 125;
        wanted.appearance.corners = Corners::Rounded;
        wanted.appearance.rail_side = RailSide::Right;
        wanted.appearance.ui_style = UiStyle::Classic;
        wanted.appearance.rail_style = RailStyle::Icons;
        wanted.appearance.icons = false;
        wanted.appearance.panel_opacity = 40;
        wanted.appearance.animations = false;
        wanted.appearance.page_animation = PageAnimation::Slide;
        wanted.appearance.animation_speed = AnimationSpeed::Fast;
        wanted.appearance.glow = false;
        wanted.appearance.cursor_blink = false;
        wanted.appearance.show_player = false;
        wanted.appearance.player_place = PlayerPlace::Bottom;
        wanted.appearance.visualizer = false;
        wanted.appearance.player_auto_hide = false;

        SettingsStore::load(&path)
            .save_choice(wanted.clone())
            .unwrap();
        assert_eq!(SettingsStore::load(&path).get(), wanted);
    }
}
