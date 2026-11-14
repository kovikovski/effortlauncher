//! Содержимое сборки: всё, что лежит в `mods/`, `resourcepacks/` и `shaderpacks/` папки
//! игры, — и поставленное лаунчером, и положенное руками. Здесь же включение и выключение.
//!
//! Как выключить так, чтобы игра не увидела, а человек — видел и мог вернуть:
//! - файл переименовывается в `<имя>.disabled` (`sodium.jar` → `sodium.jar.disabled`). Это
//!   общепринятое соглашение: так же делают другие лаунчеры и люди руками, поэтому
//!   выключенные где-то ещё файлы тоже узнаются. Ядра берут только `.jar`, игра и шейдерные
//!   моды — только `.zip`, так что `.disabled` им не виден;
//! - распакованная папка (ресурспак или шейдер без архива) так не прячется: игра находит
//!   пак по `pack.mcmeta` внутри, как бы папка ни называлась. Поэтому она переезжает в
//!   скрытую папку `.disabled/` рядом — её саму игра паком не считает.
//!
//! Мод (пак) узнаётся по имени во включённом виде — по нему его находят команды.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use super::{InstalledMod, Kind, read_index};
use crate::error::{AppError, Result};
use crate::paths::safe_name;

/// Приставка выключенного файла и имя папки для выключенных папок.
const DISABLED: &str = ".disabled";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub kind: Kind,
    /// Имя во включённом виде.
    pub name: String,
    pub enabled: bool,
    /// Распакованная папка, а не архив.
    pub directory: bool,
    /// Размер архива в байтах; у папки — `None` (считать её целиком долго и незачем).
    pub size: Option<u64>,
    /// Когда файл появился или менялся, секунды с 1970 года.
    pub modified: u64,
    /// Поставил лаунчер — что о нём известно; `None` — положили руками.
    pub installed: Option<InstalledMod>,
}

/// Всё содержимое сборки, по алфавиту внутри каждого типа.
pub fn list(instance_dir: &Path, game_dir: &Path) -> Result<Vec<Item>> {
    let index = read_index(instance_dir)?;
    let mut items = Vec::new();
    for kind in Kind::ALL {
        let folder = game_dir.join(kind.folder());
        let mut found = Vec::new();
        for (path, name) in entries(&folder)? {
            let directory = path.is_dir();
            if !directory && let Some(base) = name.strip_suffix(DISABLED) {
                if accepts(kind, base, false) {
                    found.push((path, base.to_string(), false, false));
                }
            } else if accepts(kind, &name, directory) {
                found.push((path, name, true, directory));
            }
        }
        for (path, name) in entries(&folder.join(DISABLED))? {
            let directory = path.is_dir();
            if accepts(kind, &name, directory) {
                found.push((path, name, false, directory));
            }
        }
        let mut items_of_kind: Vec<Item> = found
            .into_iter()
            .map(|(path, name, enabled, directory)| {
                let meta = fs::metadata(&path).ok();
                Item {
                    kind,
                    installed: index
                        .mods
                        .iter()
                        .find(|item| item.kind == kind && item.file_name == name)
                        .cloned(),
                    size: meta.as_ref().filter(|_| !directory).map(|meta| meta.len()),
                    modified: meta
                        .and_then(|meta| meta.modified().ok())
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |time| time.as_secs()),
                    name,
                    enabled,
                    directory,
                }
            })
            .collect();
        items_of_kind.sort_by_cached_key(sort_key);
        items.extend(items_of_kind);
    }
    Ok(items)
}

/// Где сейчас лежит мод (пак) — включённым или выключенным; `None` — его нет.
pub fn locate(game_dir: &Path, kind: Kind, name: &str) -> Option<PathBuf> {
    let folder = game_dir.join(kind.folder());
    [
        folder.join(name),
        folder.join(format!("{name}{DISABLED}")),
        folder.join(DISABLED).join(name),
    ]
    .into_iter()
    .find(|path| path.symlink_metadata().is_ok())
}

/// Включает или выключает. Уже в нужном состоянии — ничего не делает.
pub fn set_enabled(game_dir: &Path, kind: Kind, name: &str, enabled: bool) -> Result<()> {
    safe_name(name)?;
    let folder = game_dir.join(kind.folder());
    let on = folder.join(name);
    let off_file = folder.join(format!("{name}{DISABLED}"));
    let off_dir = folder.join(DISABLED).join(name);
    let exists = |path: &Path| path.symlink_metadata().is_ok();

    if enabled {
        let from = if exists(&off_file) {
            off_file
        } else if exists(&off_dir) {
            off_dir
        } else if exists(&on) {
            return Ok(());
        } else {
            return Err(AppError::ContentMissing(name.to_string()));
        };
        if exists(&on) {
            return Err(AppError::ContentClash(name.to_string()));
        }
        fs::rename(&from, &on)?;
        // Пустая `.disabled/` больше не нужна; не пустая — remove_dir не удалит.
        let _ = fs::remove_dir(folder.join(DISABLED));
        return Ok(());
    }

    if !exists(&on) {
        return if exists(&off_file) || exists(&off_dir) {
            Ok(())
        } else {
            Err(AppError::ContentMissing(name.to_string()))
        };
    }
    let to = if on.is_dir() {
        fs::create_dir_all(folder.join(DISABLED))?;
        off_dir
    } else {
        off_file
    };
    if exists(&to) {
        return Err(AppError::ContentClash(name.to_string()));
    }
    fs::rename(&on, &to)?;
    Ok(())
}

/// Записи папки: путь и имя. Нет папки — пусто. Скрытые (`.disabled`, `.hidden`,
/// `.DS_Store`…) пропускаются — это не моды.
fn entries(folder: &Path) -> Result<Vec<(PathBuf, String)>> {
    let read = match fs::read_dir(folder) {
        Ok(read) => read,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut list = Vec::new();
    for entry in read {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            // Имя не в UTF-8 в интерфейс не передать — такой файл пропускаем.
            continue;
        };
        // Мод «плеер в игре» — не содержимое сборки: им управляет галочка (crate::player).
        let player = name
            .strip_suffix(DISABLED)
            .unwrap_or(&name)
            .eq(crate::player::FILE_NAME);
        if !name.starts_with('.') && !player {
            list.push((entry.path(), name));
        }
    }
    Ok(list)
}

/// Похоже ли это на мод (пак) этого типа: моды — `.jar` (совсем старые — `.zip`),
/// ресурспаки и шейдеры — `.zip` или распакованная папка.
fn accepts(kind: Kind, name: &str, directory: bool) -> bool {
    if name.starts_with('.') {
        return false;
    }
    let extension = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match kind {
        Kind::Mod => !directory && matches!(extension.as_deref(), Some("jar" | "zip")),
        Kind::Resourcepack | Kind::Shader => directory || extension.as_deref() == Some("zip"),
    }
}

fn sort_key(item: &Item) -> String {
    item.installed
        .as_ref()
        .map_or(item.name.as_str(), |installed| installed.title.as_str())
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::{Index, Source, write_index};

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x").unwrap();
    }

    fn state(items: &[Item], kind: Kind) -> Vec<(String, bool)> {
        items
            .iter()
            .filter(|item| item.kind == kind)
            .map(|item| (item.name.clone(), item.enabled))
            .collect()
    }

    #[test]
    fn files_put_by_hand_are_listed_and_can_be_switched_off_and_on() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        touch(&game.join("mods/sodium.jar"));
        touch(&game.join("mods/old.jar.disabled"));
        touch(&game.join("mods/readme.txt"));
        touch(&game.join("mods/.hidden"));
        touch(&game.join("resourcepacks/Faithful.zip"));
        touch(&game.join("resourcepacks/Unzipped/pack.mcmeta"));
        touch(&game.join("shaderpacks/BSL.zip"));
        touch(&game.join("shaderpacks/BSL.zip.txt"));

        let items = list(tmp.path(), &game).unwrap();
        assert_eq!(
            state(&items, Kind::Mod),
            vec![("old.jar".into(), false), ("sodium.jar".into(), true)]
        );
        assert_eq!(
            state(&items, Kind::Resourcepack),
            vec![("Faithful.zip".into(), true), ("Unzipped".into(), true)]
        );
        assert_eq!(state(&items, Kind::Shader), vec![("BSL.zip".into(), true)]);
        assert!(items.iter().all(|item| item.installed.is_none()));

        // Архив — приставка .disabled; папка — в скрытую .disabled/ рядом.
        set_enabled(&game, Kind::Mod, "sodium.jar", false).unwrap();
        assert!(game.join("mods/sodium.jar.disabled").is_file());
        set_enabled(&game, Kind::Resourcepack, "Unzipped", false).unwrap();
        assert!(
            game.join("resourcepacks/.disabled/Unzipped/pack.mcmeta")
                .is_file()
        );
        assert!(!game.join("resourcepacks/Unzipped").exists());

        let items = list(tmp.path(), &game).unwrap();
        assert_eq!(
            state(&items, Kind::Resourcepack),
            vec![("Faithful.zip".into(), true), ("Unzipped".into(), false)]
        );
        // Выключить выключенное — ничего не меняет.
        set_enabled(&game, Kind::Mod, "sodium.jar", false).unwrap();

        set_enabled(&game, Kind::Resourcepack, "Unzipped", true).unwrap();
        assert!(game.join("resourcepacks/Unzipped/pack.mcmeta").is_file());
        assert!(
            !game.join("resourcepacks/.disabled").exists(),
            "пустая убрана"
        );
        set_enabled(&game, Kind::Mod, "old.jar", true).unwrap();
        assert!(game.join("mods/old.jar").is_file());

        assert!(matches!(
            set_enabled(&game, Kind::Mod, "nope.jar", true),
            Err(AppError::ContentMissing(_))
        ));
        assert!(set_enabled(&game, Kind::Mod, "../escape.jar", false).is_err());
    }

    #[test]
    fn both_states_at_once_are_not_overwritten() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        touch(&game.join("mods/a.jar"));
        touch(&game.join("mods/a.jar.disabled"));
        assert!(matches!(
            set_enabled(&game, Kind::Mod, "a.jar", true),
            Err(AppError::ContentClash(_))
        ));
        assert!(game.join("mods/a.jar").is_file() && game.join("mods/a.jar.disabled").is_file());
    }

    #[test]
    fn launcher_installed_items_keep_their_info_when_switched_off() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        touch(&game.join("shaderpacks/complementary.zip"));
        let entry = InstalledMod {
            kind: Kind::Shader,
            source: Source::Modrinth,
            project_id: "P".into(),
            version_id: "v".into(),
            version_number: "5.4".into(),
            title: "Complementary".into(),
            file_name: "complementary.zip".into(),
            icon_url: None,
            dependency: false,
        };
        write_index(
            tmp.path(),
            &Index {
                mods: vec![entry.clone()],
            },
        )
        .unwrap();
        set_enabled(&game, Kind::Shader, "complementary.zip", false).unwrap();

        let items = list(tmp.path(), &game).unwrap();
        assert_eq!(items.len(), 1);
        assert!(!items[0].enabled);
        assert_eq!(items[0].installed.as_ref(), Some(&entry));
        // Выключенный — всё ещё «установлен»: каталог не предложит поставить его второй раз.
        assert_eq!(
            crate::mods::installed(tmp.path(), &game).unwrap(),
            vec![entry]
        );
        assert_eq!(
            locate(&game, Kind::Shader, "complementary.zip"),
            Some(game.join("shaderpacks/complementary.zip.disabled"))
        );
    }
}
