//! Мод «плеер в игре» в сборке: под какие ядро и версию игры он есть и как лаунчер кладёт
//! его в папку модов.
//!
//! Сам мод — в папке `mod/` репозитория; готовые jar лежат в `src-tauri/resources/player/`
//! и вшиты в лаунчер (`scripts/build-player-mod.sh` пересобирает их). Мод кладётся в `mods/`
//! под своим именем ([`FILE_NAME`]) перед каждым запуском сборки с включённым плеером —
//! так он всегда той же версии, что и лаунчер с его мостом (`crate::bridge`); у сборки с
//! выключенным плеером — убирается. На странице «сборки» его не видно: он управляется
//! галочкой «плеер в игре», а не переключателем мода.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::error::Result;
use crate::instances::{Instance, Loader};

/// Имя файла мода в `mods/`.
pub const FILE_NAME: &str = "effortlauncher-player.jar";

/// Сборка мода под одно ядро и одну версию игры.
struct Build {
    loader: fn(&Loader) -> bool,
    mc_version: &'static str,
    jar: &'static [u8],
}

const BUILDS: &[Build] = &[Build {
    loader: |loader| matches!(loader, Loader::Forge { .. }),
    mc_version: "26.2",
    jar: include_bytes!("../resources/player/effortlauncher-player-forge-26.2.jar"),
}];

fn build_for(mc_version: &str, loader: &Loader) -> Option<&'static Build> {
    BUILDS
        .iter()
        .find(|build| build.mc_version == mc_version && (build.loader)(loader))
}

/// Есть ли мод под это ядро и версию — интерфейс показывает галочку только тогда.
pub fn supported(mc_version: &str, loader: &Loader) -> bool {
    build_for(mc_version, loader).is_some()
}

/// Кладёт мод в `mods/` (или обновляет, если там старый) либо убирает его. Возвращает,
/// нужен ли игре мост: да — если плеер включён и мод под сборку есть.
pub fn sync(game_dir: &Path, instance: &Instance) -> Result<bool> {
    let path = game_dir.join("mods").join(FILE_NAME);
    let build = build_for(&instance.mc_version, &instance.loader).filter(|_| instance.player);
    let Some(build) = build else {
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
        return Ok(false);
    };
    if fs::read(&path).ok().as_deref() != Some(build.jar) {
        fs::create_dir_all(game_dir.join("mods"))?;
        crate::settings::write_atomically(&path, build.jar)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(version: &str, loader: Loader, player: bool) -> Instance {
        Instance {
            id: "x".into(),
            name: "x".into(),
            mc_version: version.into(),
            created_at: 0,
            loader,
            icon: None,
            description: String::new(),
            player,
        }
    }

    fn forge() -> Loader {
        Loader::Forge {
            version: "65.1.5".into(),
        }
    }

    #[test]
    fn mod_is_placed_only_where_it_exists_and_is_wanted() {
        assert!(supported("26.2", &forge()));
        assert!(!supported("26.2", &Loader::Vanilla));
        assert!(!supported("1.21.1", &forge()));

        let tmp = tempfile::tempdir().unwrap();
        let jar = tmp.path().join("mods").join(FILE_NAME);

        assert!(sync(tmp.path(), &instance("26.2", forge(), true)).unwrap());
        assert_eq!(fs::read(&jar).unwrap(), BUILDS[0].jar);

        // Старая версия мода заменяется той, что вшита в лаунчер.
        fs::write(&jar, b"old").unwrap();
        assert!(sync(tmp.path(), &instance("26.2", forge(), true)).unwrap());
        assert_eq!(fs::read(&jar).unwrap(), BUILDS[0].jar);

        // Плеер выключили — мод убран; под другую версию его нет — тоже.
        assert!(!sync(tmp.path(), &instance("26.2", forge(), false)).unwrap());
        assert!(!jar.exists());
        assert!(!sync(tmp.path(), &instance("1.21.1", forge(), true)).unwrap());
        assert!(!jar.exists());
    }
}
