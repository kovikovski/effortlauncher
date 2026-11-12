//! Инстансы — отдельные «установки» игры: своя версия, свои моды, свои миры.
//!
//! Каждый инстанс — папка `<data>/instances/<id>/` с файлом `instance.json` внутри.
//! Здесь нет ничего от Tauri: модуль работает с обычной папкой, поэтому его можно
//! тестировать без окна и без WebView.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::paths::safe_name;

const INSTANCE_FILE: &str = "instance.json";
const MAX_FIELD_LEN: usize = 64;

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
}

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

    pub fn create(&self, name: &str, mc_version: &str) -> Result<Instance> {
        let name = checked_field(name, "название")?;
        let mc_version = checked_field(mc_version, "версия игры")?;

        fs::create_dir_all(&self.root)?;

        // Подбираем свободное имя папки: `мир`, `мир-2`, `мир-3`…
        // `create_dir` падает, если папка уже есть, — так имя занимается за один шаг,
        // без зазора между «проверил» и «создал».
        let base = slugify(name);
        let mut attempt = 1;
        let (id, dir) = loop {
            let id = if attempt == 1 {
                base.clone()
            } else {
                format!("{base}-{attempt}")
            };
            let dir = self.root.join(&id);
            match fs::create_dir(&dir) {
                Ok(()) => break (id, dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => attempt += 1,
                Err(err) => return Err(err.into()),
            }
        };

        let instance = Instance {
            id,
            name: name.to_string(),
            mc_version: mc_version.to_string(),
            created_at: unix_now(),
        };
        if let Err(err) = write_instance(&dir, &instance) {
            // Не оставляем после себя пустую папку без instance.json.
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        Ok(instance)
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
        let created = store.create("  My World  ", " 1.21.4 ").unwrap();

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
        let first = store.create("Мир", "1.21.4").unwrap();
        let second = store.create("Мир", "1.20.1").unwrap();
        let third = store.create("мир", "1.20.1").unwrap();

        assert_eq!(first.id, "мир");
        assert_eq!(second.id, "мир-2");
        assert_eq!(third.id, "мир-3");
        assert_eq!(store.list().unwrap().len(), 3);
    }

    #[test]
    fn empty_and_too_long_fields_are_rejected() {
        let (_tmp, store) = store();
        assert!(matches!(
            store.create("   ", "1.21.4"),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(store.create("Мир", ""), Err(AppError::Invalid(_))));
        assert!(matches!(
            store.create(&"я".repeat(MAX_FIELD_LEN + 1), "1.21.4"),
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
        store.create("Мир", "1.21.4").unwrap();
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
        let good = store.create("Мир", "1.21.4").unwrap();
        let broken = tmp.path().join("instances").join("broken");
        fs::create_dir(&broken).unwrap();
        fs::write(broken.join(INSTANCE_FILE), "{ это не json").unwrap();
        fs::create_dir(tmp.path().join("instances").join("empty")).unwrap();

        assert_eq!(store.list().unwrap(), vec![good]);
    }

    #[test]
    fn id_follows_the_folder_name() {
        let (tmp, store) = store();
        store.create("Мир", "1.21.4").unwrap();
        let root = tmp.path().join("instances");
        fs::rename(root.join("мир"), root.join("renamed")).unwrap();

        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "renamed");
        assert_eq!(listed[0].name, "Мир");
    }
}
