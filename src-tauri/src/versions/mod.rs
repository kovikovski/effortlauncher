//! Версии игры: список от Mojang и описание конкретной версии.
//!
//! Список версий со временем пополняется, поэтому каждый раз берётся из сети, а копия на
//! диске — запасной вариант на случай, если интернета нет. У описания версии в списке
//! указан SHA1, так что оно качается один раз и дальше читается с диска.

pub mod files;
pub mod installed;
pub mod installer;
pub mod loader;
pub mod meta;
pub mod rules;

#[cfg(test)]
pub(crate) mod fixtures;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::net;
use crate::paths::Dirs;

use meta::VersionMeta;

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    /// `release`, `snapshot`, `old_beta`, `old_alpha`.
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
    pub release_time: String,
}

pub async fn manifest(client: &reqwest::Client, dirs: &Dirs) -> Result<VersionManifest> {
    let cache = dirs.meta().join("version_manifest_v2.json");
    net::fresh_json(client, MANIFEST_URL, &cache).await
}

pub async fn meta(client: &reqwest::Client, dirs: &Dirs, version: &str) -> Result<VersionMeta> {
    let cache = dirs.version_json(version)?;
    let manifest = manifest(client, dirs).await?;
    let entry = manifest
        .versions
        .iter()
        .find(|entry| entry.id == version)
        .ok_or_else(|| AppError::VersionNotFound(version.to_string()))?;
    net::pinned_json(client, &entry.url, &entry.sha1, &cache).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_json_round_trips_to_frontend_shape() {
        let manifest: VersionManifest = serde_json::from_str(
            r#"{
                "latest": {"release": "1.21.4", "snapshot": "25w02a"},
                "versions": [{
                    "id": "1.21.4", "type": "release",
                    "url": "https://example.invalid/1.21.4.json",
                    "time": "2024-12-03T10:24:48+00:00",
                    "releaseTime": "2024-12-03T10:12:57+00:00",
                    "sha1": "a3bcba436caa849622fd7e1e5b89489ed6c9ac63",
                    "complianceLevel": 1
                }]
            }"#,
        )
        .unwrap();

        let json = serde_json::to_value(&manifest).unwrap();
        assert_eq!(json["latest"]["release"], "1.21.4");
        assert_eq!(json["versions"][0]["type"], "release");
        assert_eq!(
            json["versions"][0]["releaseTime"],
            "2024-12-03T10:12:57+00:00"
        );
    }

    /// Проверка на настоящих данных Mojang: каждое описание версии из списка должно
    /// разбираться, а из него — собираться список файлов и командная строка для всех ОС.
    /// Ходит в сеть сотни раз, поэтому обычным `cargo test` не запускается:
    /// `cargo test -- --ignored every_mojang_version`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "ходит в сеть за всеми версиями"]
    async fn every_mojang_version_parses_and_builds() {
        use crate::auth::Account;
        use crate::launch::args::{self, LaunchPaths};
        use rules::{Arch, Env, Os};
        use std::collections::HashMap;
        use std::path::PathBuf;

        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path());
        let client = net::http_client().unwrap();
        let manifest = manifest(&client, &dirs).await.unwrap();
        assert!(manifest.versions.len() > 700);

        let mut tasks = tokio::task::JoinSet::new();
        let limit = std::sync::Arc::new(tokio::sync::Semaphore::new(24));
        for entry in manifest.versions {
            let client = client.clone();
            let limit = limit.clone();
            tasks.spawn(async move {
                let _permit = limit.acquire().await.unwrap();
                let bytes = net::fetch_bytes(&client, &entry.url).await;
                (entry.id, bytes)
            });
        }

        let account = Account {
            player_name: "Tester".into(),
            uuid: "0".repeat(32),
            access_token: "0".into(),
            user_type: "legacy".into(),
            demo: false,
            auth_server: None,
        };
        let mut problems = Vec::new();
        let mut checked = 0;
        while let Some(done) = tasks.join_next().await {
            let (id, bytes) = done.unwrap();
            let meta: VersionMeta = match bytes
                .map_err(|err| err.to_string())
                .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|err| err.to_string()))
            {
                Ok(meta) => meta,
                Err(err) => {
                    problems.push(format!("{id}: {err}"));
                    continue;
                }
            };
            for (os, arch, version) in [
                (Os::Linux, Arch::X86_64, "6.1"),
                (Os::Windows, Arch::X86_64, "10.0.19045"),
                (Os::Windows, Arch::X86, "10.0.19045"),
                (Os::Osx, Arch::Arm64, "14.0"),
                (Os::Osx, Arch::X86_64, "10.15"),
            ] {
                let env = Env {
                    os,
                    arch,
                    os_version: version.to_string(),
                    features: HashMap::new(),
                };
                let game_files = match files::game_files(&meta, &env, &dirs) {
                    Ok(game_files) => game_files,
                    Err(err) => {
                        problems.push(format!("{id} ({os:?}/{arch:?}): файлы: {err}"));
                        continue;
                    }
                };
                let paths = LaunchPaths {
                    game_dir: PathBuf::from("game"),
                    assets_root: dirs.assets(),
                    game_assets: PathBuf::from("virtual"),
                    natives_dir: PathBuf::from("natives"),
                    libraries_dir: dirs.libraries(),
                    classpath: game_files.classpath.clone(),
                    log_config: game_files.log_config.clone(),
                    java_agent: None,
                    extra_jvm_args: Vec::new(),
                };
                let built = args::build(&meta, &env, &account, &paths, 2048);
                if built.iter().any(|arg| arg.contains("${")) {
                    let left: Vec<_> = built.iter().filter(|arg| arg.contains("${")).collect();
                    problems.push(format!(
                        "{id} ({os:?}/{arch:?}): остались плейсхолдеры: {left:?}"
                    ));
                }
                if !built.contains(&meta.main_class) {
                    problems.push(format!("{id} ({os:?}/{arch:?}): нет главного класса"));
                }
            }
            checked += 1;
        }

        println!("проверено версий: {checked}");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
