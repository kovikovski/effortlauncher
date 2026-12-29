//! Локальные миры, резервные копии и снимки экрана. Интерфейс передаёт только
//! имя элемента. Даже из каталога модифицированной игры не переходим по ссылкам.
use crate::error::{AppError, Result};
use crate::instances::Instance;
use crate::paths::{Dirs, safe_name};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Worlds,
    Backups,
    Screenshots,
}

#[derive(Serialize, Debug)]
pub struct Entry {
    name: String,
    modified: u64,
    image: bool,
}

fn invalid() -> AppError {
    AppError::Invalid("Недоступный файл или ссылка в папке игры".into())
}

fn plain(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

fn directory(path: &Path, create: bool) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(true),
        Ok(_) => Err(invalid()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            if create {
                fs::create_dir(path)?;
            }
            Ok(create)
        }
        Err(err) => Err(err.into()),
    }
}

pub struct Library {
    game: PathBuf,
    backups: PathBuf,
    instance: PathBuf,
}

impl Library {
    pub fn new(dirs: &Dirs, instance: &Instance) -> Self {
        let root = dirs.instances().join(&instance.id);
        Self {
            game: root.join("minecraft"),
            backups: dirs
                .root()
                .join("backups")
                .join(format!("{}-{}", instance.id, instance.created_at)),
            instance: root,
        }
    }

    pub fn folder(&self, section: Section, create: bool) -> Result<PathBuf> {
        let path = match section {
            Section::Worlds => self.game.join("saves"),
            Section::Screenshots => self.game.join("screenshots"),
            Section::Backups => self.backups.clone(),
        };
        let parent = path.parent().ok_or_else(invalid)?;
        if section != Section::Backups {
            directory(self.instance.parent().ok_or_else(invalid)?, false)?;
            if !directory(&self.instance, false)? {
                return Err(invalid());
            }
        }
        if directory(parent, create)? {
            directory(&path, create)?;
        }
        Ok(path)
    }

    pub fn list(&self, section: Section) -> Result<Vec<Entry>> {
        let path = self.folder(section, false)?;
        let mut list = Vec::new();
        if !path.try_exists()? {
            return Ok(list);
        }
        for item in fs::read_dir(path)? {
            let item = item?;
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            if safe_name(&name).is_err() || name.starts_with(".effort-copy-") {
                continue;
            }
            let p = item.path();
            let (file, image) = if section == Section::Screenshots {
                if !name.to_ascii_lowercase().ends_with(".png") || !plain(&p) {
                    continue;
                }
                (p, true)
            } else {
                if !item.file_type()?.is_dir() || !plain(&p.join("level.dat")) {
                    continue;
                }
                let icon = plain(&p.join("icon.png"));
                (
                    if section == Section::Backups {
                        p
                    } else {
                        p.join("level.dat")
                    },
                    icon,
                )
            };
            let modified = file
                .metadata()?
                .modified()?
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            list.push(Entry {
                name,
                modified,
                image,
            });
        }
        list.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(list)
    }

    pub fn image(&self, section: Section, name: &str) -> Result<Vec<u8>> {
        let path = self.folder(section, false)?.join(safe_name(name)?);
        let file = if section == Section::Screenshots {
            if !name.to_ascii_lowercase().ends_with(".png") {
                return Err(invalid());
            }
            path
        } else {
            if !directory(&path, false)? {
                return Err(invalid());
            }
            path.join("icon.png")
        };
        let limit = if section == Section::Screenshots {
            32 * 1024 * 1024
        } else {
            1024 * 1024
        };
        if !plain(&file) || file.metadata()?.len() > limit {
            return Err(invalid());
        }
        let bytes = fs::read(file)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(invalid());
        }
        Ok(bytes)
    }

    pub fn copy(&self, name: &str, restore: bool) -> Result<String> {
        let (from, to) = if restore {
            (Section::Backups, Section::Worlds)
        } else {
            (Section::Worlds, Section::Backups)
        };
        let source = self.folder(from, false)?.join(safe_name(name)?);
        if !directory(&source, false)? || !plain(&source.join("level.dat")) {
            return Err(invalid());
        }
        let dest = self.folder(to, true)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let base = if restore {
            name.split_once(" - ").map_or(name, |p| p.1)
        } else {
            name
        };
        let base: String = base.chars().take(50).collect();
        let target = if restore {
            format!("{base} - V2 {stamp}")
        } else {
            format!("{stamp} - {base}")
        };
        let tmp = dest.join(format!(".effort-copy-{stamp}"));
        let final_dir = dest.join(&target);
        fs::create_dir(&tmp)?;
        let result = copy_tree(&source, &tmp).and_then(|_| {
            if final_dir.try_exists()? {
                return Err(invalid());
            }
            fs::rename(&tmp, &final_dir)?;
            Ok(target)
        });
        if result.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        result
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dst = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&dst)?;
            copy_tree(&entry.path(), &dst)?;
        } else if kind.is_file() {
            if entry.file_name() != "session.lock" {
                fs::copy(entry.path(), dst)?;
            }
        } else {
            return Err(invalid());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::{InstanceStore, Loader};
    fn setup() -> (tempfile::TempDir, Library, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path());
        let inst = InstanceStore::new(dirs.instances())
            .create("abc", "1.21.1", Loader::Vanilla)
            .unwrap();
        let lib = Library::new(&dirs, &inst);
        let world = lib.folder(Section::Worlds, true).unwrap().join("Мир");
        fs::create_dir_all(world.join("region")).unwrap();
        fs::write(world.join("level.dat"), "v1").unwrap();
        fs::write(world.join("region/a.mca"), "data").unwrap();
        fs::write(world.join("session.lock"), "busy").unwrap();
        (tmp, lib, world)
    }

    #[test]
    fn backup_and_restore_are_independent() {
        let (_tmp, lib, world) = setup();
        let copy = lib.copy("Мир", false).unwrap();
        fs::write(world.join("level.dat"), "v2").unwrap();
        let restored = world.parent().unwrap().join(lib.copy(&copy, true).unwrap());
        assert_eq!(fs::read(restored.join("region/a.mca")).unwrap(), b"data");
        assert_eq!(fs::read(restored.join("level.dat")).unwrap(), b"v1");
        assert_eq!(fs::read(world.join("level.dat")).unwrap(), b"v2");
        assert!(!restored.join("session.lock").exists());
        assert_eq!(lib.list(Section::Worlds).unwrap().len(), 2);
        fs::remove_dir_all(lib.instance.clone()).unwrap();
        assert_eq!(lib.list(Section::Backups).unwrap().len(), 1);
    }

    #[test]
    fn validates_images_and_paths() {
        let (_tmp, lib, _) = setup();
        assert!(lib.copy("../Мир", false).is_err());
        let dir = lib.folder(Section::Screenshots, true).unwrap();
        fs::write(dir.join("a.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        fs::write(dir.join("b.png"), "wrong").unwrap();
        fs::write(dir.join("c.txt"), "wrong").unwrap();
        assert_eq!(lib.list(Section::Screenshots).unwrap().len(), 2);
        assert!(lib.image(Section::Screenshots, "a.png").is_ok());
        assert!(lib.image(Section::Screenshots, "b.png").is_err());
        assert!(lib.image(Section::Screenshots, "../a.png").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn symlinks_abort_without_partial_backups() {
        let (tmp, lib, world) = setup();
        std::os::unix::fs::symlink(tmp.path(), world.join("nested")).unwrap();
        assert!(lib.copy("Мир", false).is_err());
        assert_eq!(fs::read_dir(&lib.backups).unwrap().count(), 0);
        std::os::unix::fs::symlink(tmp.path(), lib.game.join("screenshots")).unwrap();
        assert!(lib.list(Section::Screenshots).is_err());
    }
}
