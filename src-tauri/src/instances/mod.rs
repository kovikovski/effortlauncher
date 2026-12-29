//! Инстансы — отдельные «установки» игры: своя версия, свои моды, свои миры.
//!
//! Каждый инстанс — папка `<data>/instances/<id>/` с файлом `instance.json` внутри.
//! Здесь нет ничего от Tauri: модуль работает с обычной папкой, поэтому его можно
//! тестировать без окна и без WebView.

pub mod tidy;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::net::sha1_hex;
use crate::paths::safe_name;
use crate::settings::MEMORY_RANGE;
use crate::settings::background::image_format;

const INSTANCE_FILE: &str = "instance.json";
const MAX_FIELD_LEN: usize = 64;
/// Описание — пара абзацев, не роман.
const MAX_DESCRIPTION_LEN: usize = 1000;
/// Картинка сборки приходит уже ужатой (256×256) — больше ей быть незачем.
const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
const ICON_PREFIX: &str = "icon-";

/// `camelCase` — чтобы в TypeScript поля назывались привычно: `mcVersion`, `createdAt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    /// Имя папки инстанса. В файле тоже записано, но при чтении всегда берётся с диска.
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// Секунды с 1970 года.
    pub created_at: u64,
    /// На каком ядре запускается игра. У инстансов из старых версий лаунчера поля нет —
    /// значит, ванилла.
    #[serde(default)]
    pub loader: Loader,
    /// Своя картинка сборки — имя файла в папке инстанса (`icon-<хеш>.<формат>`).
    /// Нет — интерфейс показывает всё как без неё.
    #[serde(default)]
    pub icon: Option<String>,
    /// Описание сборки своими словами — для себя или для друзей; может быть пустым.
    #[serde(default)]
    pub description: String,
    /// Своя память для игры, МБ. Нет — сколько выбрано в настройках для всех.
    #[serde(default)]
    pub memory_mb: Option<u32>,
    /// Сколько всего сыграно, секунды.
    #[serde(default)]
    pub play_seconds: u64,
    /// Когда игру запускали в последний раз, секунды с 1970 года; `None` — ни разу.
    #[serde(default)]
    pub last_played: Option<u64>,
}

/// Ядро (загрузчик модов), на котором запускается игра.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Loader {
    /// Чистая игра, без модов.
    #[default]
    Vanilla,
    /// Fabric — лёгкий загрузчик модов; `version` — версия загрузчика (`0.16.14`).
    Fabric { version: String },
    /// NeoForge — `version` вида `21.1.77`.
    NeoForge { version: String },
    /// Forge — `version` без версии игры: `47.4.28` (для 1.20.1).
    Forge { version: String },
}

impl Loader {
    /// Проверяет то, что пришло из интерфейса: версия ядра пойдёт в адреса и имена файлов.
    fn checked(self) -> Result<Self> {
        match &self {
            Loader::Vanilla => {}
            Loader::Fabric { version }
            | Loader::NeoForge { version }
            | Loader::Forge { version } => crate::versions::loader::check_version(version)?,
        }
        Ok(self)
    }
}

/// Папки, которые человек ищет в папке игры. Игра заводит их сама, но только при первом
/// запуске — а до него папка пустая, и непонятно, куда класть миры и ресурспаки.
const GAME_FOLDERS: [&str; 3] = ["saves", "resourcepacks", "screenshots"];
/// …и у сборки с ядром: моды (их ищут Fabric, Forge и NeoForge), их настройки, шейдеры.
const MODDED_FOLDERS: [&str; 3] = ["mods", "config", "shaderpacks"];

#[derive(Debug, Clone)]
pub struct InstanceStore {
    root: PathBuf,
}

impl InstanceStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Все инстансы, от старых к новым. Папки с битым `instance.json` пропускаются,
    /// чтобы один испорченный инстанс не прятал остальные.
    pub fn list(&self) -> Result<Vec<Instance>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            // Папки ещё нет — значит, инстансов просто пока не создавали.
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };

        let mut instances = Vec::new();
        for entry in entries {
            let dir = entry?.path();
            if !dir.is_dir() {
                continue;
            }
            match read_instance(&dir) {
                Ok(instance) => instances.push(instance),
                Err(err) => eprintln!("пропускаю инстанс {}: {err}", dir.display()),
            }
        }
        instances.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(instances)
    }

    pub fn get(&self, id: &str) -> Result<Instance> {
        // id приходит из интерфейса. Не даём через него вылезти из папки инстансов
        // (`../что-то`, абсолютный путь и т.п.).
        let not_found = || AppError::InstanceNotFound(id.to_string());
        let dir = self.root.join(safe_name(id).map_err(|_| not_found())?);
        if !dir.join(INSTANCE_FILE).is_file() {
            return Err(not_found());
        }
        read_instance(&dir)
    }

    /// Папка игры этого инстанса — то, что у обычного лаунчера называется `.minecraft`.
    pub fn game_dir(&self, instance: &Instance) -> PathBuf {
        self.root.join(&instance.id).join("minecraft")
    }

    /// Куда распаковываются нативные библиотеки перед запуском (нужно старым версиям игры).
    pub fn natives_dir(&self, instance: &Instance) -> PathBuf {
        self.root.join(&instance.id).join("natives")
    }

    /// Папка инстанса целиком: `instance.json`, игра, natives.
    pub fn dir(&self, instance: &Instance) -> PathBuf {
        self.root.join(&instance.id)
    }

    /// Папка игры со стандартными папками внутри — её человек открывает из меню инстанса.
    pub fn prepare_game_dir(&self, instance: &Instance) -> Result<PathBuf> {
        let game = self.game_dir(instance);
        let modded = !matches!(instance.loader, Loader::Vanilla);
        let folders = GAME_FOLDERS
            .iter()
            .chain(MODDED_FOLDERS.iter().filter(|_| modded));
        for folder in folders {
            fs::create_dir_all(game.join(folder))?;
        }
        Ok(game)
    }

    pub fn create(&self, name: &str, mc_version: &str, loader: Loader) -> Result<Instance> {
        let name = checked_field(name, "название")?;
        let mc_version = checked_field(mc_version, "версия игры")?;
        let loader = loader.checked()?;
        let (id, dir) = self.claim_folder(name)?;

        let instance = Instance {
            id,
            name: name.to_string(),
            mc_version: mc_version.to_string(),
            created_at: unix_now(),
            loader,
            icon: None,
            description: String::new(),
            memory_mb: None,
            play_seconds: 0,
            last_played: None,
        };
        if let Err(err) = write_instance(&dir, &instance) {
            // Не оставляем после себя пустую папку без instance.json.
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        Ok(instance)
    }

    /// Новое название, версия и ядро. Папка остаётся прежней: на неё могут ссылаться ярлыки
    /// и привычки человека, а миры внутри никуда не переезжают.
    pub fn update(
        &self,
        id: &str,
        name: &str,
        mc_version: &str,
        loader: Loader,
    ) -> Result<Instance> {
        let mut instance = self.get(id)?;
        instance.name = checked_field(name, "название")?.to_string();
        instance.mc_version = checked_field(mc_version, "версия игры")?.to_string();
        instance.loader = loader.checked()?;
        write_instance(&self.dir(&instance), &instance)?;
        Ok(instance)
    }

    /// Новое название и описание — то, что меняется прямо на странице «сборки».
    pub fn describe(&self, id: &str, name: &str, description: &str) -> Result<Instance> {
        let mut instance = self.get(id)?;
        instance.name = checked_field(name, "название")?.to_string();
        let description = description.trim();
        if description.chars().count() > MAX_DESCRIPTION_LEN {
            return Err(AppError::Invalid(format!(
                "слишком длинное описание (максимум {MAX_DESCRIPTION_LEN} символов)"
            )));
        }
        instance.description = description.to_string();
        write_instance(&self.dir(&instance), &instance)?;
        Ok(instance)
    }

    /// Своя память для игры этой сборки; `None` — снова как в общих настройках.
    pub fn set_memory(&self, id: &str, memory_mb: Option<u32>) -> Result<Instance> {
        if let Some(memory_mb) = memory_mb.filter(|mb| !MEMORY_RANGE.contains(mb)) {
            return Err(AppError::Invalid(format!(
                "память для игры {}–{} МБ, а не {memory_mb}",
                MEMORY_RANGE.start(),
                MEMORY_RANGE.end(),
            )));
        }
        let mut instance = self.get(id)?;
        instance.memory_mb = memory_mb;
        write_instance(&self.dir(&instance), &instance)?;
        Ok(instance)
    }

    /// Игра запустилась: запоминаем, когда.
    pub fn record_start(&self, id: &str) -> Result<()> {
        let mut instance = self.get(id)?;
        instance.last_played = Some(unix_now());
        write_instance(&self.dir(&instance), &instance)
    }

    /// Игра закрылась: прибавляем сыгранное.
    pub fn record_play(&self, id: &str, played: Duration) -> Result<()> {
        let mut instance = self.get(id)?;
        instance.play_seconds = instance.play_seconds.saturating_add(played.as_secs());
        write_instance(&self.dir(&instance), &instance)
    }

    /// Копия инстанса со всем содержимым: миры, моды, настройки игры.
    /// Распакованные natives не копируются — они пересоздаются при запуске.
    pub fn duplicate(&self, id: &str, name: &str) -> Result<Instance> {
        let source = self.get(id)?;
        let name = checked_field(name, "название")?;
        let (new_id, dir) = self.claim_folder(name)?;

        let copy = Instance {
            id: new_id,
            name: name.to_string(),
            mc_version: source.mc_version.clone(),
            created_at: unix_now(),
            loader: source.loader.clone(),
            icon: source.icon.clone(),
            description: source.description.clone(),
            memory_mb: source.memory_mb,
            // Копия — новая сборка: в неё ещё не играли.
            play_seconds: 0,
            last_played: None,
        };
        let result = copy_dir(&self.game_dir(&source), &self.game_dir(&copy))
            .and_then(|()| copy_icon(&self.dir(&source), &dir, copy.icon.as_deref()))
            .and_then(|()| write_instance(&dir, &copy));
        if let Err(err) = result {
            // Недокопированный инстанс хуже, чем никакого.
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        Ok(copy)
    }

    /// Ставит свою картинку сборки. Интерфейс уже обрезал её до квадрата и ужал, здесь —
    /// проверка, что это картинка, и копия в папку инстанса. Прежняя картинка удаляется.
    pub fn set_icon(&self, id: &str, bytes: &[u8]) -> Result<Instance> {
        if bytes.len() > MAX_ICON_BYTES {
            return Err(AppError::ImageTooLarge {
                max_mb: (MAX_ICON_BYTES / (1024 * 1024)) as u32,
            });
        }
        let format = image_format(bytes).ok_or(AppError::NotAnImage)?;
        let mut instance = self.get(id)?;
        let dir = self.dir(&instance);
        let name = format!("{ICON_PREFIX}{}.{format}", &sha1_hex(bytes)[..12]);
        crate::settings::write_atomically(&dir.join(&name), bytes)?;
        let previous = instance.icon.replace(name.clone());
        write_instance(&dir, &instance)?;
        if let Some(previous) = previous.filter(|previous| *previous != name) {
            remove_icon(&dir, &previous);
        }
        Ok(instance)
    }

    /// Убирает свою картинку — сборка снова выглядит как без неё.
    pub fn clear_icon(&self, id: &str) -> Result<Instance> {
        let mut instance = self.get(id)?;
        let dir = self.dir(&instance);
        if let Some(previous) = instance.icon.take() {
            write_instance(&dir, &instance)?;
            remove_icon(&dir, &previous);
        }
        Ok(instance)
    }

    /// Байты картинки сборки.
    pub fn icon(&self, id: &str) -> Result<Vec<u8>> {
        let instance = self.get(id)?;
        let name = instance
            .icon
            .as_deref()
            .ok_or_else(|| AppError::Invalid("у сборки нет своей картинки".to_string()))?;
        Ok(fs::read(self.dir(&instance).join(checked_icon(name)?))?)
    }

    /// Занимает свободную папку под новый инстанс: `мир`, `мир-2`, `мир-3`…
    /// `create_dir` падает, если папка уже есть, — так имя занимается за один шаг,
    /// без зазора между «проверил» и «создал».
    fn claim_folder(&self, name: &str) -> Result<(String, PathBuf)> {
        fs::create_dir_all(&self.root)?;
        let base = slugify(name);
        let mut attempt = 1;
        loop {
            let id = if attempt == 1 {
                base.clone()
            } else {
                format!("{base}-{attempt}")
            };
            let dir = self.root.join(&id);
            match fs::create_dir(&dir) {
                Ok(()) => return Ok((id, dir)),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => attempt += 1,
                Err(err) => return Err(err.into()),
            }
        }
    }
}

/// Копирует папку со всем содержимым. Ссылки (symlink) не повторяются и не разыменовываются:
/// ссылка из инстанса наружу не должна превратиться в копию чужих файлов.
/// Папки-источника может и не быть — у ни разу не запущенного инстанса её нет.
fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    fs::create_dir_all(to)?;
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Картинка копии — та же, что у оригинала.
fn copy_icon(from: &Path, to: &Path, icon: Option<&str>) -> Result<()> {
    if let Some(name) = icon {
        let name = checked_icon(name)?;
        fs::copy(from.join(name), to.join(name))?;
    }
    Ok(())
}

/// Удаляет прежнюю картинку. Не вышло — не беда: лишний файл в папке сборки.
fn remove_icon(dir: &Path, name: &str) {
    let Ok(name) = checked_icon(name) else { return };
    match fs::remove_file(dir.join(name)) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => eprintln!("не удалось удалить старую картинку сборки {name}: {err}"),
    }
}

/// Имя картинки из instance.json — только наше и только внутри папки инстанса: файл
/// правят руками, и `../` в нём не должен увести за её пределы.
fn checked_icon(name: &str) -> Result<&str> {
    let name = safe_name(name)?;
    if name.starts_with(ICON_PREFIX) {
        Ok(name)
    } else {
        Err(AppError::Invalid(format!(
            "это не картинка сборки: {name:?}"
        )))
    }
}

fn read_instance(dir: &Path) -> Result<Instance> {
    let id = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::Invalid("имя папки инстанса не в UTF-8".to_string()))?;
    let mut instance: Instance =
        serde_json::from_str(&fs::read_to_string(dir.join(INSTANCE_FILE))?)?;
    // Папку могли переименовать руками — верим диску, а не тому, что записано в файле.
    instance.id = id.to_string();
    Ok(instance)
}

fn write_instance(dir: &Path, instance: &Instance) -> Result<()> {
    fs::write(
        dir.join(INSTANCE_FILE),
        serde_json::to_string_pretty(instance)?,
    )?;
    Ok(())
}

fn checked_field<'a>(value: &'a str, what: &str) -> Result<&'a str> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Invalid(format!("пустое поле: {what}")));
    }
    if value.chars().count() > MAX_FIELD_LEN {
        return Err(AppError::Invalid(format!(
            "слишком длинное поле: {what} (максимум {MAX_FIELD_LEN} символов)"
        )));
    }
    Ok(value)
}

/// Делает из названия имя папки, безопасное и на Linux, и на Windows:
/// буквы и цифры в нижнем регистре, всё остальное — дефис.
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');

    if slug.is_empty() {
        "instance".to_string()
    } else if is_windows_reserved(slug) {
        // На Windows папку нельзя назвать `con`, `nul`, `com1` и т.п. — это имена устройств.
        format!("{slug}-instance")
    } else {
        slug.to_string()
    }
}

fn is_windows_reserved(name: &str) -> bool {
    const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
    if DEVICES.contains(&name) {
        return true;
    }
    ["com", "lpt"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
    })
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, InstanceStore) {
        let tmp = tempfile::tempdir().unwrap();
        let store = InstanceStore::new(tmp.path().join("instances"));
        (tmp, store)
    }

    #[test]
    fn list_is_empty_when_folder_does_not_exist() {
        let (_tmp, store) = store();
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn created_instance_is_saved_and_listed() {
        let (tmp, store) = store();
        let created = store
            .create("  My World  ", " 1.21.4 ", Loader::Vanilla)
            .unwrap();

        assert_eq!(created.id, "my-world");
        assert_eq!(created.name, "My World");
        assert_eq!(created.mc_version, "1.21.4");
        assert!(
            tmp.path()
                .join("instances")
                .join("my-world")
                .join(INSTANCE_FILE)
                .is_file()
        );
        assert_eq!(store.list().unwrap(), vec![created.clone()]);
        assert_eq!(store.get("my-world").unwrap(), created);
    }

    #[test]
    fn same_name_gets_a_numbered_folder() {
        let (_tmp, store) = store();
        let first = store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        let second = store.create("Мир", "1.20.1", Loader::Vanilla).unwrap();
        let third = store.create("мир", "1.20.1", Loader::Vanilla).unwrap();

        assert_eq!(first.id, "мир");
        assert_eq!(second.id, "мир-2");
        assert_eq!(third.id, "мир-3");
        assert_eq!(store.list().unwrap().len(), 3);
    }

    #[test]
    fn empty_and_too_long_fields_are_rejected() {
        let (_tmp, store) = store();
        assert!(matches!(
            store.create("   ", "1.21.4", Loader::Vanilla),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            store.create("Мир", "", Loader::Vanilla),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            store.create(&"я".repeat(MAX_FIELD_LEN + 1), "1.21.4", Loader::Vanilla),
            Err(AppError::Invalid(_))
        ));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn slugify_makes_safe_folder_names() {
        assert_eq!(slugify("My World!"), "my-world");
        assert_eq!(slugify("Выживание 1.21"), "выживание-1-21");
        assert_eq!(slugify("  --a//b\\c:d  "), "a-b-c-d");
        assert_eq!(slugify("!!!"), "instance");
        assert_eq!(slugify("../.."), "instance");
        assert_eq!(slugify("CON"), "con-instance");
        assert_eq!(slugify("Lpt1"), "lpt1-instance");
        assert_eq!(slugify("com10"), "com10");
    }

    #[test]
    fn get_does_not_escape_the_instances_folder() {
        let (tmp, store) = store();
        store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        // Приманка: валидный instance.json на уровень выше папки инстансов.
        fs::write(
            tmp.path().join(INSTANCE_FILE),
            r#"{"id":"x","name":"x","mcVersion":"1","createdAt":0}"#,
        )
        .unwrap();

        for id in ["..", "../", "мир/..", "", ".", "/", "нет-такого"] {
            assert!(
                matches!(store.get(id), Err(AppError::InstanceNotFound(_))),
                "id {id:?} должен быть отклонён"
            );
        }
    }

    #[test]
    fn broken_instance_does_not_hide_the_rest() {
        let (tmp, store) = store();
        let good = store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        let broken = tmp.path().join("instances").join("broken");
        fs::create_dir(&broken).unwrap();
        fs::write(broken.join(INSTANCE_FILE), "{ это не json").unwrap();
        fs::create_dir(tmp.path().join("instances").join("empty")).unwrap();

        assert_eq!(store.list().unwrap(), vec![good]);
    }

    #[test]
    fn update_changes_name_and_version_but_keeps_the_folder() {
        let (_tmp, store) = store();
        let created = store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();

        let updated = store
            .update("мир", " Выживание ", "1.20.1", Loader::Vanilla)
            .unwrap();
        assert_eq!(updated.id, "мир");
        assert_eq!(updated.name, "Выживание");
        assert_eq!(updated.mc_version, "1.20.1");
        assert_eq!(updated.created_at, created.created_at);
        assert_eq!(store.get("мир").unwrap(), updated);

        assert!(matches!(
            store.update("мир", " ", "1.20.1", Loader::Vanilla),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            store.update("нет-такого", "x", "1", Loader::Vanilla),
            Err(AppError::InstanceNotFound(_))
        ));
    }

    #[test]
    fn describe_sets_name_and_description_and_old_files_read_without_it() {
        let (_tmp, store) = store();
        store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        assert_eq!(store.get("мир").unwrap().description, "");

        let described = store
            .describe("мир", "Мир с друзьями", "  Сервер по пятницам \n")
            .unwrap();
        assert_eq!(described.name, "Мир с друзьями");
        assert_eq!(described.description, "Сервер по пятницам");
        assert_eq!(described.mc_version, "1.21.4");
        assert_eq!(store.get("мир").unwrap(), described);

        let long = "а".repeat(MAX_DESCRIPTION_LEN + 1);
        assert!(store.describe("мир", "Мир", &long).is_err());
        assert!(store.describe("мир", " ", "").is_err());
    }

    #[test]
    fn memory_and_play_time_are_kept_and_old_files_read_without_them() {
        let (_tmp, store) = store();
        let old: Instance = serde_json::from_str(
            r#"{"id": "мир", "name": "Мир", "mcVersion": "1.20.1", "createdAt": 1}"#,
        )
        .unwrap();
        assert_eq!(
            (old.memory_mb, old.play_seconds, old.last_played),
            (None, 0, None)
        );

        store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        assert_eq!(
            store.set_memory("мир", Some(6144)).unwrap().memory_mb,
            Some(6144)
        );
        assert!(store.set_memory("мир", Some(1)).is_err());

        store.record_start("мир").unwrap();
        store.record_play("мир", Duration::from_secs(90)).unwrap();
        store.record_play("мир", Duration::from_secs(30)).unwrap();
        let played = store.get("мир").unwrap();
        assert_eq!(played.play_seconds, 120);
        assert!(played.last_played.is_some());
        assert_eq!(played.memory_mb, Some(6144), "запуск не трогает память");

        let copy = store.duplicate("мир", "Копия").unwrap();
        assert_eq!(
            (copy.memory_mb, copy.play_seconds, copy.last_played),
            (Some(6144), 0, None)
        );
        assert_eq!(store.set_memory("мир", None).unwrap().memory_mb, None);
    }

    #[test]
    fn duplicate_copies_the_game_folder_but_not_natives() {
        let (_tmp, store) = store();
        let source = store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        let level = store.game_dir(&source).join("saves").join("дом");
        fs::create_dir_all(&level).unwrap();
        fs::write(level.join("level.dat"), "мир").unwrap();
        fs::create_dir_all(store.natives_dir(&source)).unwrap();
        fs::write(store.natives_dir(&source).join("lwjgl.so"), "x").unwrap();

        let copy = store.duplicate("мир", "Мир (копия)").unwrap();
        assert_eq!(copy.id, "мир-копия");
        assert_eq!(copy.mc_version, "1.21.4");
        assert_eq!(
            fs::read_to_string(
                store
                    .game_dir(&copy)
                    .join("saves")
                    .join("дом")
                    .join("level.dat")
            )
            .unwrap(),
            "мир"
        );
        assert!(!store.natives_dir(&copy).exists());
        // Оригинал на месте.
        assert!(level.join("level.dat").is_file());
        assert_eq!(store.list().unwrap().len(), 2);

        // Ни разу не запускавшийся инстанс тоже копируется — просто без папки игры.
        let fresh = store.create("Новый", "1.21.4", Loader::Vanilla).unwrap();
        let fresh_copy = store.duplicate(&fresh.id, "Новый 2").unwrap();
        assert!(store.get(&fresh_copy.id).is_ok());
    }

    #[test]
    fn id_follows_the_folder_name() {
        let (tmp, store) = store();
        store.create("Мир", "1.21.4", Loader::Vanilla).unwrap();
        let root = tmp.path().join("instances");
        fs::rename(root.join("мир"), root.join("renamed")).unwrap();

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "renamed");
        assert_eq!(listed[0].name, "Мир");
    }

    #[test]
    fn opened_game_folder_is_not_empty() {
        let (_tmp, store) = store();
        let vanilla = store.create("Ванила", "1.20.1", Loader::Vanilla).unwrap();
        let game = store.prepare_game_dir(&vanilla).unwrap();
        assert_eq!(game, store.game_dir(&vanilla));
        assert!(game.join("saves").is_dir() && game.join("resourcepacks").is_dir());
        assert!(!game.join("mods").exists(), "ваниле папка модов ни к чему");

        let fabric = Loader::Fabric {
            version: "0.16.14".to_string(),
        };
        let modded = store.create("Моды", "1.20.1", fabric).unwrap();
        let game = store.prepare_game_dir(&modded).unwrap();
        assert!(game.join("mods").is_dir() && game.join("config").is_dir());
        // Второй раз — ничего не ломается: папки уже есть.
        std::fs::write(game.join("mods").join("sodium.jar"), b"jar").unwrap();
        store.prepare_game_dir(&modded).unwrap();
        assert!(game.join("mods").join("sodium.jar").is_file());
    }

    #[test]
    fn loader_is_kept_and_old_files_mean_vanilla() {
        let (_tmp, store) = store();
        let fabric = Loader::Fabric {
            version: "0.16.14".to_string(),
        };
        let created = store.create("Моды", "1.21.1", fabric.clone()).unwrap();
        assert_eq!(store.get(&created.id).unwrap().loader, fabric);
        let copy = store.duplicate(&created.id, "Моды 2").unwrap();
        assert_eq!(copy.loader, fabric, "копия — на том же ядре");
        let back = store
            .update(&created.id, "Моды", "1.21.1", Loader::Vanilla)
            .unwrap();
        assert_eq!(back.loader, Loader::Vanilla);

        let bad = Loader::Fabric {
            version: "../../x".to_string(),
        };
        assert!(store.create("Плохо", "1.21.1", bad).is_err());

        // Так instance.json записывали версии лаунчера до появления ядер.
        let old: Instance = serde_json::from_str(
            r#"{"id": "мир", "name": "Мир", "mcVersion": "1.20.1", "createdAt": 1}"#,
        )
        .unwrap();
        assert_eq!(old.loader, Loader::Vanilla);
        assert_eq!(old.icon, None, "без картинки — как раньше");
        assert_eq!(
            serde_json::to_value(&fabric).unwrap(),
            serde_json::json!({"kind": "fabric", "version": "0.16.14"})
        );
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR-1";
    const OTHER_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR-2";

    #[test]
    fn icon_is_stored_replaced_copied_and_cleared() {
        let (_tmp, store) = store();
        let created = store.create("Сборка", "1.21.1", Loader::Vanilla).unwrap();
        let dir = store.dir(&created);

        let with_icon = store.set_icon(&created.id, PNG).unwrap();
        let first = with_icon.icon.clone().unwrap();
        assert!(
            first.starts_with("icon-") && first.ends_with(".png"),
            "{first}"
        );
        assert_eq!(
            store.get(&created.id).unwrap().icon.as_deref(),
            Some(&*first)
        );
        assert_eq!(store.icon(&created.id).unwrap(), PNG);

        // Новая картинка заменяет старую, старый файл удаляется.
        let second = store
            .set_icon(&created.id, OTHER_PNG)
            .unwrap()
            .icon
            .unwrap();
        assert_ne!(first, second);
        assert!(!dir.join(&first).exists());
        assert_eq!(store.icon(&created.id).unwrap(), OTHER_PNG);

        // Правка названия картинку не теряет, копия забирает её с собой.
        let renamed = store
            .update(&created.id, "Сборка!", "1.21.1", Loader::Vanilla)
            .unwrap();
        assert_eq!(renamed.icon.as_deref(), Some(&*second));
        let copy = store.duplicate(&created.id, "Копия").unwrap();
        assert_eq!(store.icon(&copy.id).unwrap(), OTHER_PNG);

        let cleared = store.clear_icon(&created.id).unwrap();
        assert_eq!(cleared.icon, None);
        assert!(!dir.join(&second).exists());
        assert!(store.icon(&created.id).is_err());
        assert_eq!(store.icon(&copy.id).unwrap(), OTHER_PNG, "у копии — своя");
    }

    #[test]
    fn icon_must_be_a_picture_inside_the_instance() {
        let (_tmp, store) = store();
        let created = store.create("Сборка", "1.21.1", Loader::Vanilla).unwrap();
        assert!(matches!(
            store.set_icon(&created.id, b"MZ not a picture"),
            Err(AppError::NotAnImage)
        ));

        // instance.json правят руками: путь наружу из папки инстанса не читается.
        let mut hacked = store.get(&created.id).unwrap();
        hacked.icon = Some("../../secret.png".to_string());
        write_instance(&store.dir(&hacked), &hacked).unwrap();
        assert!(store.icon(&created.id).is_err());
    }
}
