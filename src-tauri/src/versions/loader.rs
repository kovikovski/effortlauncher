//! Ядра — загрузчики модов поверх обычной игры: Fabric, NeoForge и Forge.
//!
//! Fabric раздаёт для каждой пары «версия игры + версия загрузчика» готовый профиль запуска:
//! свой главный класс, аргументы и библиотеки (с SHA-1 и размером — проверяются, как файлы
//! Mojang). Профиль накладывается на описание ванильной версии (`apply`), и дальше запуск
//! идёт как обычно: те же загрузки, та же сборка командной строки.
//!
//! NeoForge и Forge устроены сложнее: профиль лежит внутри их установщика, а после загрузок
//! нужно ещё подготовить саму игру его процессорами (`install`, модуль `installer`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::files::MavenCoords;
use super::installer;
use super::meta::{Arguments, Library, VersionMeta};
use crate::error::{AppError, Result};
use crate::instances::Loader;
use crate::net;
use crate::paths::{Dirs, safe_name};

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
const NEOFORGE_VERSIONS: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
const FORGE_METADATA: &str =
    "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
/// «Рекомендуемая» версия Forge для каждой версии игры — её и предлагаем по умолчанию.
const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

/// Какое ядро — для списка версий в интерфейсе.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoaderKind {
    Fabric,
    NeoForge,
    Forge,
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
            // Флаг `stable` у Fabric значит «самая свежая»: у всех прошлых релизов он false.
            // Бета ли версия — смотрим по ней самой.
            #[derive(Deserialize)]
            struct FabricLoader {
                version: String,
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
                    stable: is_release(&entry.loader.version),
                    version: entry.loader.version,
                })
                .collect())
        }
        LoaderKind::NeoForge => {
            #[derive(Deserialize)]
            struct Versions {
                versions: Vec<String>,
            }

            let Some(prefix) = neoforge_prefix(mc_version) else {
                return Ok(Vec::new());
            };
            let cache = cache_path(dirs, "neoforge", "versions")?;
            let all: Versions = net::fresh_json(client, NEOFORGE_VERSIONS, &cache).await?;
            // В списке — от старых к новым; нам — от новых.
            Ok(all
                .versions
                .into_iter()
                .rev()
                .filter(|version| version.starts_with(&prefix))
                .map(|version| LoaderVersion {
                    stable: !version.contains("beta") && !version.contains("alpha"),
                    version,
                })
                .collect())
        }
        LoaderKind::Forge => {
            #[derive(Deserialize)]
            struct Promotions {
                promos: HashMap<String, String>,
            }

            if !forge_supported(mc_version) {
                return Ok(Vec::new());
            }
            let cache = dirs
                .meta()
                .join("loaders")
                .join("forge")
                .join("maven-metadata.xml");
            let metadata = fresh_text(client, FORGE_METADATA, &cache).await?;
            // Без «рекомендуемой» версии (нет сети, её ещё не назначили) всё считаем стабильным.
            let recommended = net::fresh_json::<Promotions>(
                client,
                FORGE_PROMOTIONS,
                &cache_path(dirs, "forge", "promotions")?,
            )
            .await
            .ok()
            .and_then(|promotions| {
                promotions
                    .promos
                    .get(&format!("{mc_version}-recommended"))
                    .cloned()
            });
            Ok(forge_versions(
                &metadata,
                mc_version,
                recommended.as_deref(),
            ))
        }
    }
}

/// Версии Forge для версии игры из `maven-metadata.xml` (там они вида `1.20.1-47.4.28`),
/// от новых к старым. Стабильные — не новее «рекомендуемой».
fn forge_versions(
    metadata: &str,
    mc_version: &str,
    recommended: Option<&str>,
) -> Vec<LoaderVersion> {
    let prefix = format!("{mc_version}-");
    // У старого Forge к версии приписана версия игры (`10.13.4.1614-1.7.10`), а в списке
    // рекомендуемых — нет: сравниваем без хвоста.
    let suffix = format!("-{mc_version}");
    let mut versions: Vec<String> = metadata
        .split("<version>")
        .skip(1)
        .filter_map(|chunk| chunk.split_once("</version>"))
        .filter_map(|(version, _)| version.trim().strip_prefix(&prefix))
        .map(str::to_string)
        .collect();
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    versions
        .into_iter()
        .map(|version| LoaderVersion {
            // Нет рекомендуемой (как у 1.20) — Forge сам считает все сборки бетой.
            stable: recommended.is_some_and(|recommended| {
                let bare = version.strip_suffix(&suffix).unwrap_or(&version);
                compare_versions(bare, recommended) != Ordering::Greater
            }),
            version,
        })
        .collect()
}

/// Релиз, а не бета: по semver пре-релиз пишется через `-` (`0.17.0-beta.1`), а `+build.N` —
/// просто номер сборки.
fn is_release(version: &str) -> bool {
    !version.split('+').next().unwrap_or(version).contains('-')
}

/// Сравнение версий по частям: числа — как числа (`47.4.5` < `47.4.28`), остальное — как текст.
fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts =
        |version: &str| -> Vec<String> { version.split(['.', '-']).map(str::to_string).collect() };
    let (a, b) = (parts(a), parts(b));
    for (left, right) in a.iter().zip(&b) {
        let order = match (left.parse::<u64>(), right.parse::<u64>()) {
            (Ok(left), Ok(right)) => left.cmp(&right),
            _ => left.cmp(right),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Forge — с 1.7.10: для 1.13 и новее установщик того же устройства, что у NeoForge, для
/// старых — свой (`installer::LegacyProfile`). Ещё более ранние версии — не предлагаем.
fn forge_supported(mc_version: &str) -> bool {
    let parts: Vec<&str> = mc_version.split('.').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    match parts.as_slice() {
        ["1", minor, rest @ ..] => match minor.parse::<u32>() {
            Ok(minor) if minor >= 8 => true,
            Ok(7) => rest.first().is_some_and(|patch| *patch == "10"),
            _ => false,
        },
        [_year, _release, ..] => true,
        _ => false,
    }
}

/// Текст по ссылке с копией на диске: без сети — последняя скачанная копия.
async fn fresh_text(client: &reqwest::Client, url: &str, cache: &Path) -> Result<String> {
    match net::fetch_bytes(client, url).await {
        Ok(bytes) => {
            crate::settings::write_atomically(cache, &bytes)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        Err(err) => tokio::fs::read_to_string(cache).await.map_err(|_| err),
    }
}

/// С какой строки начинаются версии NeoForge для этой версии игры: 1.21.1 → `21.1.`,
/// 1.21 → `21.0.`, 26.3 → `26.3.0.`, 26.3.1 → `26.3.1.`. Для 1.20.1 и старше NeoForge
/// выходил под другим именем — их не предлагаем (там будет Forge).
fn neoforge_prefix(mc_version: &str) -> Option<String> {
    let parts: Vec<&str> = mc_version.split('.').collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    match parts.as_slice() {
        ["1", minor, rest @ ..] => {
            let minor: u32 = minor.parse().ok()?;
            let patch = rest.first().copied().unwrap_or("0");
            (minor > 20 || (minor == 20 && patch != "1" && patch != "0"))
                .then(|| format!("{minor}.{patch}."))
        }
        [year, release] => Some(format!("{year}.{release}.0.")),
        [year, release, patch] => Some(format!("{year}.{release}.{patch}.")),
        _ => None,
    }
}

/// Профиль запуска ядра: что поменять в описании ванильной версии.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderProfile {
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub arguments: Option<Arguments>,
    /// Старый формат (Forge до 1.13): строка аргументов игры целиком — заменяет ванильную.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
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
        Loader::NeoForge { .. } | Loader::Forge { .. } => {
            let installer = installer_for(client, dirs, loader, mc_version).await?;
            Ok(Some(installer::profile(&installer)?))
        }
    }
}

/// Готовит игру для ядра после загрузок — у NeoForge и Forge это процессоры установщика
/// (один раз).
/// У ванилы и Fabric делать нечего. `on_step(шаг, всего)` — для интерфейса.
pub async fn install(
    client: &reqwest::Client,
    dirs: &Dirs,
    loader: &Loader,
    mc_version: &str,
    java: &Path,
    minecraft_jar: &Path,
    on_step: impl Fn(usize, usize),
) -> Result<()> {
    match loader {
        Loader::Vanilla | Loader::Fabric { .. } => Ok(()),
        Loader::NeoForge { .. } | Loader::Forge { .. } => {
            let installer = installer_for(client, dirs, loader, mc_version).await?;
            installer::install(
                client,
                dirs,
                &installer,
                java,
                minecraft_jar,
                mc_version,
                on_step,
            )
            .await
        }
    }
}

/// Установщик ядра (NeoForge, Forge) — скачан и проверен.
async fn installer_for(
    client: &reqwest::Client,
    dirs: &Dirs,
    loader: &Loader,
    mc_version: &str,
) -> Result<PathBuf> {
    let (repo, name) = match loader {
        Loader::NeoForge { version } => (
            NEOFORGE_MAVEN,
            format!("net.neoforged:neoforge:{version}:installer"),
        ),
        Loader::Forge { version } => (
            FORGE_MAVEN,
            format!("net.minecraftforge:forge:{mc_version}-{version}:installer"),
        ),
        Loader::Vanilla | Loader::Fabric { .. } => {
            return Err(AppError::Invalid(
                "у этого ядра нет установщика".to_string(),
            ));
        }
    };
    installer::ensure(client, dirs, repo, &name).await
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
        let (Some(repo), Ok(coords)) = (&library.url, MavenCoords::parse(&library.name)) else {
            continue;
        };
        let path = coords.path();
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
    if let Some(line) = profile.minecraft_arguments {
        vanilla.minecraft_arguments = Some(line);
    }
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
    fn forge_versions_are_sorted_and_marked() {
        let metadata = "<metadata><versioning><versions>
            <version>1.20.1-47.4.5</version>
            <version>1.20.1-47.4.29</version>
            <version>1.20.1-47.4.28</version>
            <version>1.20.10-99.0.0</version>
            <version>1.19.4-45.0.0</version>
        </versions></versioning></metadata>";
        let versions = forge_versions(metadata, "1.20.1", Some("47.4.28"));
        let names: Vec<&str> = versions.iter().map(|v| v.version.as_str()).collect();
        assert_eq!(names, ["47.4.29", "47.4.28", "47.4.5"]);
        let stable: Vec<bool> = versions.iter().map(|v| v.stable).collect();
        assert_eq!(stable, [false, true, true], "новее рекомендуемой — бета");
        assert!(
            forge_versions(metadata, "1.20.1", None)
                .iter()
                .all(|v| !v.stable),
            "без рекомендуемой все — беты, как у Forge для 1.20"
        );
        assert!(forge_versions(metadata, "1.18.2", None).is_empty());

        let old = "<version>1.7.10-10.13.4.1614-1.7.10</version>
            <version>1.7.10-10.13.4.1558-1.7.10</version>
            <version>1.7.10_pre4-10.12.2.1149-prerelease</version>";
        let versions = forge_versions(old, "1.7.10", Some("10.13.4.1614"));
        let names: Vec<&str> = versions.iter().map(|v| v.version.as_str()).collect();
        assert_eq!(names, ["10.13.4.1614-1.7.10", "10.13.4.1558-1.7.10"]);
        assert!(versions.iter().all(|v| v.stable), "рекомендуемая — не бета");
    }

    #[test]
    fn fabric_betas_are_told_by_the_version() {
        assert!(is_release("0.20.1"));
        assert!(is_release("0.10.6+build.214"));
        assert!(!is_release("0.17.0-beta.1"));
        assert!(!is_release("0.17.0-rc.2+build.5"));
    }

    #[test]
    fn versions_compare_by_numbers() {
        assert_eq!(compare_versions("47.4.5", "47.4.28"), Ordering::Less);
        assert_eq!(compare_versions("52.1.20", "52.1.20"), Ordering::Equal);
        assert_eq!(compare_versions("1.0.0", "1.0"), Ordering::Greater);
    }

    #[test]
    fn forge_is_offered_from_1_7_10() {
        assert!(forge_supported("1.20.1"));
        assert!(forge_supported("1.13"));
        assert!(forge_supported("26.3"));
        assert!(forge_supported("1.12.2"));
        assert!(forge_supported("1.8.9"));
        assert!(forge_supported("1.7.10"));
        assert!(!forge_supported("1.7.2"));
        assert!(!forge_supported("1.6.4"));
        assert!(!forge_supported("25w14craftmine"));
    }

    #[test]
    fn neoforge_versions_match_the_game_version() {
        assert_eq!(neoforge_prefix("1.21.1").as_deref(), Some("21.1."));
        assert_eq!(neoforge_prefix("1.21").as_deref(), Some("21.0."));
        assert_eq!(neoforge_prefix("1.20.4").as_deref(), Some("20.4."));
        assert_eq!(neoforge_prefix("26.3").as_deref(), Some("26.3.0."));
        assert_eq!(neoforge_prefix("26.3.1").as_deref(), Some("26.3.1."));
        // NeoForge для 1.20.1 выходил под другим именем, старее — его нет.
        assert_eq!(neoforge_prefix("1.20.1"), None);
        assert_eq!(neoforge_prefix("1.16.5"), None);
        assert_eq!(neoforge_prefix("25w14craftmine"), None);
        assert_eq!(neoforge_prefix("1.21-pre1"), None);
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

    /// Полная установка NeoForge во временную папку: загрузки, все клиентские процессоры на
    /// настоящей Java. Java — путь в EFFORTLAUNCHER_TEST_JAVA (нужна 21 для 1.21.1).
    #[tokio::test]
    #[ignore = "нужны интернет и Java 21 в EFFORTLAUNCHER_TEST_JAVA; качает ~150 МБ"]
    async fn neoforge_installs_for_real() {
        use crate::versions::{files, rules::Env};

        let java = std::path::PathBuf::from(
            std::env::var("EFFORTLAUNCHER_TEST_JAVA").expect("EFFORTLAUNCHER_TEST_JAVA"),
        );
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        let client = net::http_client().unwrap();
        let mc = "1.21.1";

        let list = versions(&client, &dirs, LoaderKind::NeoForge, mc)
            .await
            .unwrap();
        let stable = list
            .iter()
            .find(|version| version.stable)
            .expect("стабильный NeoForge");
        assert!(stable.version.starts_with("21.1."), "{}", stable.version);
        let loader = Loader::NeoForge {
            version: stable.version.clone(),
        };

        let vanilla = crate::versions::meta(&client, &dirs, mc).await.unwrap();
        let profile = profile(&client, &dirs, &loader, mc).await.unwrap().unwrap();
        assert_eq!(
            profile.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        let merged = apply(vanilla, profile);
        let game = files::game_files(&merged, &Env::current(), &dirs).unwrap();
        net::download_all(&client, game.downloads, 16, |_| {})
            .await
            .unwrap();

        let client_jar = dirs.client_jar(mc).unwrap();
        let steps = std::sync::Mutex::new(Vec::new());
        install(
            &client,
            &dirs,
            &loader,
            mc,
            &java,
            &client_jar,
            |step, total| {
                eprintln!("NeoForge: шаг {step} из {total}");
                steps.lock().unwrap().push((step, total));
            },
        )
        .await
        .unwrap();
        let steps = steps.into_inner().unwrap();
        assert!(!steps.is_empty() && steps.iter().all(|(step, total)| step <= total));

        let patched = dirs.libraries().join(format!(
            "net/neoforged/neoforge/{v}/neoforge-{v}-client.jar",
            v = stable.version
        ));
        assert!(
            patched.is_file(),
            "нет пропатченной игры: {}",
            patched.display()
        );

        // Второй раз — сразу: стоит отметка.
        let again = std::time::Instant::now();
        install(&client, &dirs, &loader, mc, &java, &client_jar, |_, _| {
            panic!("второй раз процессоры не нужны")
        })
        .await
        .unwrap();
        assert!(again.elapsed() < std::time::Duration::from_secs(10));
    }

    /// Полная установка Forge для 1.20.1 во временную папку — как `neoforge_installs_for_real`.
    #[tokio::test]
    #[ignore = "нужны интернет и Java 17+ в EFFORTLAUNCHER_TEST_JAVA; качает ~150 МБ"]
    async fn forge_installs_for_real() {
        use crate::versions::{files, rules::Env};

        let java = PathBuf::from(
            std::env::var("EFFORTLAUNCHER_TEST_JAVA").expect("EFFORTLAUNCHER_TEST_JAVA"),
        );
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        let client = net::http_client().unwrap();
        let mc = "1.20.1";

        let list = versions(&client, &dirs, LoaderKind::Forge, mc)
            .await
            .unwrap();
        let stable = list
            .iter()
            .find(|version| version.stable)
            .expect("рекомендуемый Forge");
        assert!(stable.version.starts_with("47."), "{}", stable.version);
        let loader = Loader::Forge {
            version: stable.version.clone(),
        };

        let vanilla = crate::versions::meta(&client, &dirs, mc).await.unwrap();
        let profile = profile(&client, &dirs, &loader, mc).await.unwrap().unwrap();
        let merged = apply(vanilla, profile);
        let game = files::game_files(&merged, &Env::current(), &dirs).unwrap();
        net::download_all(&client, game.downloads, 16, |_| {})
            .await
            .unwrap();

        let client_jar = dirs.client_jar(mc).unwrap();
        install(
            &client,
            &dirs,
            &loader,
            mc,
            &java,
            &client_jar,
            |step, total| {
                eprintln!("Forge: шаг {step} из {total}");
            },
        )
        .await
        .unwrap();
        let patched = dirs.libraries().join(format!(
            "net/minecraftforge/forge/{mc}-{v}/forge-{mc}-{v}-client.jar",
            v = stable.version
        ));
        assert!(
            patched.is_file(),
            "нет пропатченной игры: {}",
            patched.display()
        );
        // Всё, что в classpath, теперь на месте — в том числе то, что сделал установщик.
        for path in &game.classpath {
            assert!(path.is_file(), "нет {}", path.display());
        }
    }

    /// Старый Forge по-настоящему: профиль и установка для 1.12.2 (поздняя сборка, формат с
    /// maven/), 1.8.9 и 1.7.10 (совсем старый установщик) — все файлы classpath на месте,
    /// командная строка собрана целиком. С Java 8 в EFFORTLAUNCHER_TEST_JAVA8 игра ещё и
    /// запускается — до загрузки FML.
    #[tokio::test]
    #[ignore = "нужен интернет; качает ~100 МБ"]
    async fn old_forge_installs_for_real() {
        use crate::auth::Account;
        use crate::launch::args::{self, LaunchPaths};
        use crate::versions::{files, rules::Env};

        for (mc, version) in [
            ("1.12.2", "14.23.5.2860"),
            ("1.8.9", "11.15.1.2318-1.8.9"),
            ("1.7.10", "10.13.4.1614-1.7.10"),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let dirs = Dirs::new(tmp.path().to_path_buf());
            let client = net::http_client().unwrap();
            let loader = Loader::Forge {
                version: version.to_string(),
            };
            let vanilla = crate::versions::meta(&client, &dirs, mc).await.unwrap();
            let profile = profile(&client, &dirs, &loader, mc).await.unwrap().unwrap();
            assert_eq!(
                profile.main_class, "net.minecraft.launchwrapper.Launch",
                "{mc}"
            );
            let merged = apply(vanilla, profile);
            assert!(
                merged
                    .minecraft_arguments
                    .as_deref()
                    .is_some_and(|line| line.contains("--tweakClass")),
                "{mc}"
            );
            let game = files::game_files(&merged, &Env::current(), &dirs).unwrap();
            net::download_all(&client, game.downloads, 16, |_| {})
                .await
                .unwrap();
            install(
                &client,
                &dirs,
                &loader,
                mc,
                Path::new("java"),
                &dirs.client_jar(mc).unwrap(),
                |_, _| {},
            )
            .await
            .unwrap();
            for path in &game.classpath {
                assert!(path.is_file(), "{mc}: нет {}", path.display());
            }

            let account = Account {
                player_name: "Tester".into(),
                uuid: "0".repeat(32),
                access_token: "0".into(),
                user_type: "legacy".into(),
                demo: false,
                auth_server: None,
            };
            let game_dir = tmp.path().join("game");
            let paths = LaunchPaths {
                game_dir: game_dir.clone(),
                assets_root: dirs.assets(),
                game_assets: dirs.assets(),
                natives_dir: tmp.path().join("natives"),
                libraries_dir: dirs.libraries(),
                classpath: game.classpath.clone(),
                log_config: game.log_config.clone(),
                java_agent: None,
                extra_jvm_args: Vec::new(),
            };
            let built = args::build(&merged, &Env::current(), &account, &paths, 1024);
            assert!(
                !built.iter().any(|arg| arg.contains("${")),
                "{mc}: {built:?}"
            );
            assert!(built.iter().any(|arg| arg == "--tweakClass"), "{mc}");
            if let Some(java) = std::env::var_os("EFFORTLAUNCHER_TEST_JAVA8") {
                assert!(
                    forge_boots(Path::new(&java), &built, &game_dir, mc).await,
                    "{mc}: FML не загрузился"
                );
            }
        }
    }

    /// Доходит ли Forge до своей загрузки. Игра запускается без дисплея: окно не откроется —
    /// она упадёт, когда попробует его создать, но FML к этому моменту уже напишет о себе.
    async fn forge_boots(java: &Path, args: &[String], game_dir: &Path, mc: &str) -> bool {
        use tokio::io::{AsyncBufReadExt, BufReader};

        std::fs::create_dir_all(game_dir).unwrap();
        let mut child = tokio::process::Command::new(java)
            .args(args)
            .current_dir(game_dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut err = BufReader::new(child.stderr.take().unwrap()).lines();
        let needle = format!("for Minecraft {mc} loading");
        let found = tokio::time::timeout(std::time::Duration::from_secs(120), async {
            loop {
                let line = tokio::select! {
                    line = out.next_line() => line,
                    line = err.next_line() => line,
                };
                match line.unwrap() {
                    Some(line) if line.contains(&needle) => return true,
                    Some(_) => {}
                    None => return false,
                }
            }
        })
        .await
        .unwrap_or(false);
        let _ = child.kill().await;
        found
    }
}
