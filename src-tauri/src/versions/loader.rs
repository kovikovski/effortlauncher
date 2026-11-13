//! Ядра — загрузчики модов поверх обычной игры. Пока Fabric; Forge и NeoForge — дальше.
//!
//! Fabric раздаёт для каждой пары «версия игры + версия загрузчика» готовый профиль запуска:
//! свой главный класс, аргументы и библиотеки (с SHA-1 и размером — проверяются, как файлы
//! Mojang). Профиль накладывается на описание ванильной версии (`apply`), и дальше запуск
//! идёт как обычно: те же загрузки, та же сборка командной строки.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::meta::{Arguments, Library, VersionMeta};
use crate::error::{AppError, Result};
use crate::instances::Loader;
use crate::net;
use crate::paths::{Dirs, safe_name};

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";

/// Какое ядро — для списка версий в интерфейсе.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoaderKind {
    Fabric,
}

/// Версия ядра в списке выбора.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub version: String,
    /// Стабильная (не бета) — её и предлагать по умолчанию.
    pub stable: bool,
}

/// Версии ядра для этой версии игры, от новых к старым. Пусто — ядро её не поддерживает.
pub async fn versions(
    client: &reqwest::Client,
    dirs: &Dirs,
    kind: LoaderKind,
    mc_version: &str,
) -> Result<Vec<LoaderVersion>> {
    match kind {
        LoaderKind::Fabric => {
            #[derive(Deserialize)]
            struct Entry {
                loader: FabricLoader,
            }
            #[derive(Deserialize)]
            struct FabricLoader {
                version: String,
                stable: bool,
            }

            let url = format!("{FABRIC_META}/versions/loader/{mc_version}");
            let cache = cache_path(dirs, "fabric", &format!("versions-{mc_version}"))?;
            let entries: Vec<Entry> = match net::fresh_json(client, &url, &cache).await {
                Ok(entries) => entries,
                // Версию игры, которую Fabric не поддерживает, сервер отвергает с 400.
                Err(AppError::Network(text)) if text.contains("400 Bad Request") => Vec::new(),
                Err(err) => return Err(err),
            };
            Ok(entries
                .into_iter()
                .map(|entry| LoaderVersion {
                    version: entry.loader.version,
                    stable: entry.loader.stable,
                })
                .collect())
        }
    }
}

/// Профиль запуска ядра: что поменять в описании ванильной версии.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderProfile {
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub arguments: Option<Arguments>,
}

/// Профиль ядра инстанса. `None` — ванилла, накладывать нечего.
pub async fn profile(
    client: &reqwest::Client,
    dirs: &Dirs,
    loader: &Loader,
    mc_version: &str,
) -> Result<Option<LoaderProfile>> {
    match loader {
        Loader::Vanilla => Ok(None),
        Loader::Fabric { version } => {
            let url = format!("{FABRIC_META}/versions/loader/{mc_version}/{version}/profile/json");
            let cache = cache_path(dirs, "fabric", &format!("{mc_version}-{version}"))?;
            // Без интернета — последний скачанный профиль: играть можно и офлайн.
            let mut profile: LoaderProfile = net::fresh_json(client, &url, &cache).await?;
            fill_checksums(client, &mut profile).await;
            Ok(Some(profile))
        }
    }
}

/// У самого загрузчика Fabric и `intermediary` в профиле нет SHA-1 (есть только у сторонних
/// библиотек). Maven-репозиторий кладёт сумму рядом с файлом — `файл.jar.sha1`: берём её
/// оттуда, чтобы и эти файлы проверялись при загрузке. Не вышло (нет сети) — без суммы:
/// файлы к тому времени обычно уже скачаны.
async fn fill_checksums(client: &reqwest::Client, profile: &mut LoaderProfile) {
    for library in &mut profile.libraries {
        if library.sha1.is_some() {
            continue;
        }
        let (Some(repo), Some(path)) = (&library.url, maven_path(&library.name)) else {
            continue;
        };
        let url = format!("{}/{path}.sha1", repo.trim_end_matches('/'));
        match net::fetch_bytes(client, &url).await {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let sha1 = text.split_whitespace().next().unwrap_or_default();
                if sha1.len() == 40 && sha1.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    library.sha1 = Some(sha1.to_ascii_lowercase());
                }
            }
            Err(err) => eprintln!("нет SHA-1 для {}: {err}", library.name),
        }
    }
}

/// `группа:артефакт:версия` → `группа/с/точками/артефакт/версия/артефакт-версия.jar`.
fn maven_path(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    let [group, artifact, version] = parts.as_slice() else {
        return None;
    };
    Some(format!(
        "{}/{artifact}/{version}/{artifact}-{version}.jar",
        group.replace('.', "/")
    ))
}

/// Кладёт профиль ядра поверх ванильного описания: главный класс — ядра, его библиотеки —
/// первыми (одноимённые ванильные он заменяет: у ядра бывают свои версии ASM и т.п.),
/// его аргументы — после ванильных.
pub fn apply(mut vanilla: VersionMeta, profile: LoaderProfile) -> VersionMeta {
    let replaced: HashSet<String> = profile
        .libraries
        .iter()
        .filter_map(|library| artifact_key(&library.name))
        .collect();
    vanilla
        .libraries
        .retain(|library| artifact_key(&library.name).is_none_or(|key| !replaced.contains(&key)));
    let mut libraries = profile.libraries;
    libraries.append(&mut vanilla.libraries);
    vanilla.libraries = libraries;
    vanilla.main_class = profile.main_class;
    if let Some(extra) = profile.arguments {
        match &mut vanilla.arguments {
            Some(arguments) => {
                arguments.jvm.extend(extra.jvm);
                arguments.game.extend(extra.game);
            }
            None => vanilla.arguments = Some(extra),
        }
    }
    vanilla
}

/// `группа:артефакт:версия[:классификатор]` → `группа:артефакт[:классификатор]`: одна и та
/// же библиотека в разных версиях.
fn artifact_key(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(':').collect();
    match parts.as_slice() {
        [group, artifact, _version] => Some(format!("{group}:{artifact}")),
        [group, artifact, _version, classifier, ..] => {
            Some(format!("{group}:{artifact}:{classifier}"))
        }
        _ => None,
    }
}

fn cache_path(dirs: &Dirs, loader: &str, name: &str) -> Result<std::path::PathBuf> {
    let name = safe_name(name)?;
    Ok(dirs
        .meta()
        .join("loaders")
        .join(loader)
        .join(format!("{name}.json")))
}

/// Версия ядра пойдёт в адреса и имена файлов — только безопасные символы.
pub fn check_version(version: &str) -> Result<()> {
    let valid = !version.is_empty()
        && version.len() <= 64
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".+-_".contains(&byte));
    if valid {
        Ok(())
    } else {
        Err(AppError::Invalid(format!(
            "странная версия ядра: {version:?}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::fixtures;

    /// Как профиль Fabric выглядит на самом деле (сокращён до двух библиотек).
    const FABRIC_PROFILE: &str = r#"{
        "id": "fabric-loader-0.16.14-1.21.4",
        "inheritsFrom": "1.21.4",
        "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
        "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
        "libraries": [
            {"name": "org.ow2.asm:asm:9.8", "url": "https://maven.fabricmc.net/",
             "sha1": "dc19ecb3f7889b7860697215cae99c0f9b6f6b4b", "size": 126113},
            {"name": "net.fabricmc:fabric-loader:0.16.14", "url": "https://maven.fabricmc.net/"}
        ]
    }"#;

    #[test]
    fn fabric_profile_goes_on_top_of_vanilla() {
        let vanilla = fixtures::modern();
        let vanilla_libraries = vanilla.libraries.len();
        let profile: LoaderProfile = serde_json::from_str(FABRIC_PROFILE).unwrap();
        let merged = apply(vanilla, profile);

        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(merged.libraries[0].name, "org.ow2.asm:asm:9.8");
        assert_eq!(
            merged.libraries[1].name,
            "net.fabricmc:fabric-loader:0.16.14"
        );
        assert_eq!(merged.libraries.len(), vanilla_libraries + 2);
        assert_eq!(
            merged.libraries[0].sha1.as_deref(),
            Some("dc19ecb3f7889b7860697215cae99c0f9b6f6b4b")
        );
        let jvm = &merged.arguments.as_ref().unwrap().jvm;
        assert!(jvm.iter().any(|argument| matches!(
            argument,
            crate::versions::meta::Argument::Plain(value) if value.starts_with("-DFabricMcEmu=")
        )));
    }

    #[test]
    fn loader_library_replaces_the_vanilla_one() {
        let mut vanilla = fixtures::modern();
        let mut old_asm = vanilla.libraries[0].clone();
        old_asm.name = "org.ow2.asm:asm:9.1".to_string();
        vanilla.libraries.push(old_asm);
        let profile: LoaderProfile = serde_json::from_str(FABRIC_PROFILE).unwrap();
        let merged = apply(vanilla, profile);
        let asm: Vec<_> = merged
            .libraries
            .iter()
            .filter(|library| library.name.starts_with("org.ow2.asm:asm:"))
            .collect();
        assert_eq!(asm.len(), 1);
        assert_eq!(asm[0].name, "org.ow2.asm:asm:9.8");
    }

    #[test]
    fn artifact_keys_ignore_versions() {
        assert_eq!(
            artifact_key("org.ow2.asm:asm:9.8").as_deref(),
            Some("org.ow2.asm:asm")
        );
        assert_eq!(
            artifact_key("org.lwjgl:lwjgl:3.3.3:natives-linux").as_deref(),
            Some("org.lwjgl:lwjgl:natives-linux")
        );
        assert_eq!(artifact_key("strange"), None);
    }

    #[test]
    fn maven_names_become_paths() {
        assert_eq!(
            maven_path("net.fabricmc:fabric-loader:0.20.1").as_deref(),
            Some("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar")
        );
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux"), None);
    }

    #[test]
    fn loader_versions_are_checked() {
        for good in ["0.16.14", "47.3.0", "1.0.0+build.5", "21.1.77-beta"] {
            assert!(check_version(good).is_ok(), "{good}");
        }
        for bad in ["", "../../etc", "0.16 14", "a/b", &"9".repeat(65)] {
            assert!(check_version(bad).is_err(), "{bad:?}");
        }
    }

    #[tokio::test]
    #[ignore = "нужен интернет: meta.fabricmc.net"]
    async fn fabric_versions_and_profile_are_downloaded() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        let client = net::http_client().unwrap();
        let list = versions(&client, &dirs, LoaderKind::Fabric, "1.21.1")
            .await
            .unwrap();
        let stable = list
            .iter()
            .find(|version| version.stable)
            .expect("стабильная версия");
        let loader = Loader::Fabric {
            version: stable.version.clone(),
        };
        let profile = profile(&client, &dirs, &loader, "1.21.1")
            .await
            .unwrap()
            .unwrap();
        assert!(profile.main_class.contains("fabricmc"));
        assert!(
            profile
                .libraries
                .iter()
                .all(|library| library.url.is_some())
        );
        assert!(
            versions(&client, &dirs, LoaderKind::Fabric, "1.2.5")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    #[ignore = "нужен интернет: Mojang и meta.fabricmc.net"]
    async fn fabric_launch_is_assembled_from_real_data() {
        use crate::auth::Account;
        use crate::launch::args::{self, LaunchPaths};
        use crate::versions::{files, rules::Env};

        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        let client = net::http_client().unwrap();
        let vanilla = crate::versions::meta(&client, &dirs, "1.21.1")
            .await
            .unwrap();
        let stable = versions(&client, &dirs, LoaderKind::Fabric, "1.21.1")
            .await
            .unwrap()
            .into_iter()
            .find(|version| version.stable)
            .unwrap();
        let loader = Loader::Fabric {
            version: stable.version.clone(),
        };
        let profile = profile(&client, &dirs, &loader, "1.21.1")
            .await
            .unwrap()
            .unwrap();
        let merged = apply(vanilla, profile);

        let env = Env::current();
        let game = files::game_files(&merged, &env, &dirs).unwrap();
        let fabric_jar = game
            .downloads
            .iter()
            .find(|download| download.url.contains("fabric-loader"))
            .expect("fabric-loader среди загрузок");
        assert!(fabric_jar.url.starts_with("https://maven.fabricmc.net/"));
        assert!(
            fabric_jar.sha1.is_some(),
            "библиотеки Fabric проверяются по SHA-1"
        );
        assert!(
            game.classpath
                .iter()
                .any(|path| path.to_string_lossy().contains("fabric-loader"))
        );

        let account = Account {
            player_name: "Tester".into(),
            uuid: "0".repeat(32),
            access_token: "0".into(),
            user_type: "legacy".into(),
            demo: false,
            auth_server: None,
        };
        let paths = LaunchPaths {
            game_dir: "game".into(),
            assets_root: dirs.assets(),
            game_assets: "virtual".into(),
            natives_dir: "natives".into(),
            libraries_dir: dirs.libraries(),
            classpath: game.classpath.clone(),
            log_config: game.log_config.clone(),
            java_agent: None,
            extra_jvm_args: Vec::new(),
        };
        let built = args::build(&merged, &env, &account, &paths, 2048);
        assert!(built.contains(&"net.fabricmc.loader.impl.launch.knot.KnotClient".to_string()));
        assert!(built.iter().any(|arg| arg.starts_with("-DFabricMcEmu=")));
        assert!(!built.iter().any(|arg| arg.contains("${")), "{built:?}");
    }
}
