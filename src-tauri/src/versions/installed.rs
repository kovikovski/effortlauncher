//! Скачанные версии игры: что лежит на диске, сколько места занимает и кто этим пользуется.
//!
//! Версия на диске — это `versions/<версия>/` (client.jar) и `meta/versions/<версия>.json`
//! (её описание). Библиотеки и ассеты общие для всех версий и здесь не трогаются.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;

use crate::error::{AppError, Result};
use crate::instances::Instance;
use crate::paths::{Dirs, safe_name};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledVersion {
    pub id: String,
    pub size_bytes: u64,
    /// Названия инстансов на этой версии. Пока список не пуст, версию не удалить.
    pub used_by: Vec<String>,
}

/// Все скачанные версии, по алфавиту.
pub fn list(dirs: &Dirs, instances: &[Instance]) -> Result<Vec<InstalledVersion>> {
    let entries = match fs::read_dir(dirs.versions()) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };

    let mut versions = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Some(id) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let meta_size = dirs
            .version_json(&id)
            .ok()
            .and_then(|path| fs::metadata(path).ok())
            .map_or(0, |meta| meta.len());
        versions.push(InstalledVersion {
            size_bytes: dir_size(&entry.path()) + meta_size,
            used_by: users(instances, &id),
            id,
        });
    }
    versions.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(versions)
}

/// Удаляет версию с диска. Версию, на которой стоит хоть один инстанс, удалить нельзя:
/// при следующем запуске она всё равно скачалась бы заново.
pub fn remove(dirs: &Dirs, instances: &[Instance], id: &str) -> Result<()> {
    let id = safe_name(id)?;
    if let Some(name) = users(instances, id).into_iter().next() {
        return Err(AppError::VersionInUse {
            version: id.to_string(),
            name,
        });
    }
    match fs::remove_dir_all(dirs.versions().join(id)) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    match fs::remove_file(dirs.version_json(id)?) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn users(instances: &[Instance], version: &str) -> Vec<String> {
    instances
        .iter()
        .filter(|instance| instance.mc_version == version)
        .map(|instance| instance.name.clone())
        .collect()
}

/// Размер папки со всем содержимым. Что не прочиталось — не считается: это подсказка
/// для человека, а не бухгалтерия.
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => dir_size(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |meta| meta.len()),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(name: &str, version: &str) -> Instance {
        Instance {
            id: name.to_lowercase(),
            name: name.to_string(),
            mc_version: version.to_string(),
            created_at: 0,
            loader: crate::instances::Loader::Vanilla,
            icon: None,
            description: String::new(),
            memory_mb: None,
            play_seconds: 0,
            last_played: None,
        }
    }

    fn install(dirs: &Dirs, version: &str, jar_bytes: usize) {
        let jar = dirs.client_jar(version).unwrap();
        fs::create_dir_all(jar.parent().unwrap()).unwrap();
        fs::write(jar, vec![0; jar_bytes]).unwrap();
        let meta = dirs.version_json(version).unwrap();
        fs::create_dir_all(meta.parent().unwrap()).unwrap();
        fs::write(meta, "{}").unwrap();
    }

    #[test]
    fn lists_versions_with_size_and_users() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path());
        assert!(list(&dirs, &[]).unwrap().is_empty());

        install(&dirs, "1.21.4", 100);
        install(&dirs, "1.20.1", 10);
        let instances = [instance("Мир", "1.21.4"), instance("Тест", "1.21.4")];

        assert_eq!(
            list(&dirs, &instances).unwrap(),
            vec![
                InstalledVersion {
                    id: "1.20.1".to_string(),
                    size_bytes: 12,
                    used_by: vec![],
                },
                InstalledVersion {
                    id: "1.21.4".to_string(),
                    size_bytes: 102,
                    used_by: vec!["Мир".to_string(), "Тест".to_string()],
                },
            ]
        );
    }

    #[test]
    fn removes_only_unused_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path());
        install(&dirs, "1.21.4", 1);
        install(&dirs, "1.20.1", 1);
        let instances = [instance("Мир", "1.21.4")];

        assert!(matches!(
            remove(&dirs, &instances, "1.21.4"),
            Err(AppError::VersionInUse { ref name, .. }) if name == "Мир"
        ));
        remove(&dirs, &instances, "1.20.1").unwrap();

        let left: Vec<_> = list(&dirs, &instances)
            .unwrap()
            .into_iter()
            .map(|version| version.id)
            .collect();
        assert_eq!(left, ["1.21.4"]);
        assert!(!dirs.version_json("1.20.1").unwrap().exists());
        // Повторное удаление — не ошибка, а «уже нет».
        remove(&dirs, &instances, "1.20.1").unwrap();
        assert!(remove(&dirs, &instances, "../meta").is_err());
    }
}
