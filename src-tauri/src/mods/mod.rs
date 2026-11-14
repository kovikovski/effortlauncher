//! Моды: поиск и установка в сборку прямо из лаунчера.
//!
//! Источник — Modrinth ([`modrinth`]): открытый API без ключа. CurseForge — позже и только
//! со своим ключом разработчика (чужие ключи брать нельзя, см. CLAUDE.md).
//!
//! Установка: под версию игры и ядро сборки берётся свежий стабильный выпуск мода (нет
//! стабильных — самый свежий), к нему — обязательные зависимости, каждая один раз; уже
//! стоящие пропускаются. Всё качается с проверкой SHA1 в `mods/` папки игры. Что поставил
//! лаунчер, записано в `<инстанс>/mods.json` (рядом с instance.json, не в папке игры): так
//! видно «установлен» и можно убрать. Моды, положенные руками, лаунчер не трогает.

pub mod modrinth;

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::net::{self, Download};
use crate::paths::safe_name;

const INDEX_FILE: &str = "mods.json";
/// Больше за одну установку не ставим: значит, зависимости зациклились или сломаны.
const MAX_MODS_PER_INSTALL: usize = 40;
const PARALLEL_DOWNLOADS: usize = 4;

/// Мод, который поставил лаунчер.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub project_id: String,
    pub version_id: String,
    pub version_number: String,
    pub title: String,
    pub file_name: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Поставился сам — как обязательная зависимость другого мода.
    #[serde(default)]
    pub dependency: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    mods: Vec<InstalledMod>,
}

/// Куда и под что ставим.
pub struct Target<'a> {
    /// Папка инстанса (там лежит mods.json).
    pub instance_dir: &'a Path,
    /// Папка игры (там — mods/).
    pub game_dir: &'a Path,
    pub game_version: &'a str,
    /// Ядро так, как его зовёт Modrinth: `fabric`, `forge`, `neoforge`.
    pub loader: &'a str,
}

/// Что поставил лаунчер — из тех модов, файлы которых всё ещё на месте (человек мог
/// удалить файл руками).
pub fn installed(instance_dir: &Path, game_dir: &Path) -> Result<Vec<InstalledMod>> {
    Ok(read_index(instance_dir)?
        .mods
        .into_iter()
        .filter(|item| mods_dir(game_dir).join(&item.file_name).is_file())
        .collect())
}

/// Мод — что ставить в очереди: проект (любой подходящий выпуск) или точный выпуск.
enum Wanted {
    Project(String),
    Version(String),
}

/// Ставит мод с обязательными зависимостями. Возвращает всё, что теперь стоит.
pub async fn install(
    client: &reqwest::Client,
    api: &str,
    target: &Target<'_>,
    project_id: &str,
    title: &str,
    icon_url: Option<String>,
) -> Result<Vec<InstalledMod>> {
    let mut index = Index {
        mods: installed(target.instance_dir, target.game_dir)?,
    };
    let mut seen: HashSet<String> = index
        .mods
        .iter()
        .map(|item| item.project_id.clone())
        .collect();
    let mut queue = VecDeque::from([(Wanted::Project(project_id.to_string()), false)]);
    let mut planned: Vec<(modrinth::File, InstalledMod)> = Vec::new();

    while let Some((wanted, dependency)) = queue.pop_front() {
        if planned.len() >= MAX_MODS_PER_INSTALL {
            return Err(AppError::Invalid(
                "у мода слишком много зависимостей — похоже, они сломаны".to_string(),
            ));
        }
        let version = match wanted {
            Wanted::Project(id) => {
                if seen.contains(&id) {
                    continue;
                }
                let versions =
                    modrinth::versions(client, api, &id, target.game_version, target.loader)
                        .await?;
                match pick(versions) {
                    Some(version) => version,
                    None => {
                        return Err(AppError::ModUnavailable {
                            version: target.game_version.to_string(),
                            loader: target.loader.to_string(),
                        });
                    }
                }
            }
            Wanted::Version(id) => modrinth::version(client, api, &id).await?,
        };
        if !seen.insert(version.project_id.clone()) {
            continue;
        }
        let file = version
            .primary_file()
            .cloned()
            .ok_or_else(|| AppError::Invalid("у выпуска мода нет файла".to_string()))?;
        safe_name(&file.filename)?;
        for dependency in version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
        {
            if let Some(id) = &dependency.version_id {
                queue.push_back((Wanted::Version(id.clone()), true));
            } else if let Some(id) = &dependency.project_id {
                queue.push_back((Wanted::Project(id.clone()), true));
            }
        }
        let (title, icon_url) = if dependency {
            let project = modrinth::project(client, api, &version.project_id).await?;
            (project.title, project.icon_url)
        } else {
            (title.to_string(), icon_url.clone())
        };
        planned.push((
            file.clone(),
            InstalledMod {
                project_id: version.project_id.clone(),
                version_id: version.id.clone(),
                version_number: version.version_number.clone(),
                title,
                file_name: file.filename.clone(),
                icon_url,
                dependency,
            },
        ));
    }

    let downloads = planned
        .iter()
        .map(|(file, _)| Download {
            url: file.url.clone(),
            path: mods_dir(target.game_dir).join(&file.filename),
            sha1: Some(file.hashes.sha1.clone()),
            size: Some(file.size),
            executable: false,
        })
        .collect();
    net::download_all(client, downloads, PARALLEL_DOWNLOADS, |_| {}).await?;

    index.mods.extend(planned.into_iter().map(|(_, item)| item));
    write_index(target.instance_dir, &index)?;
    Ok(index.mods)
}

/// Убирает мод, который поставил лаунчер: файл из mods/ и запись из mods.json.
/// Зависимости остаются — ими могут пользоваться другие моды.
pub fn remove(instance_dir: &Path, game_dir: &Path, project_id: &str) -> Result<Vec<InstalledMod>> {
    let mut index = read_index(instance_dir)?;
    if let Some(item) = index.mods.iter().find(|item| item.project_id == project_id) {
        match fs::remove_file(mods_dir(game_dir).join(safe_name(&item.file_name)?)) {
            Ok(()) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    index.mods.retain(|item| item.project_id != project_id);
    write_index(instance_dir, &index)?;
    installed(instance_dir, game_dir)
}

/// Свежий стабильный выпуск; стабильных нет — самый свежий. Modrinth отдаёт от новых к старым.
fn pick(versions: Vec<modrinth::Version>) -> Option<modrinth::Version> {
    let release = versions
        .iter()
        .position(|version| version.version_type == "release");
    let mut versions = versions;
    match release {
        Some(at) => Some(versions.swap_remove(at)),
        None => versions.into_iter().next(),
    }
}

fn mods_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("mods")
}

fn read_index(instance_dir: &Path) -> Result<Index> {
    match fs::read(instance_dir.join(INDEX_FILE)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Index::default()),
        Err(err) => Err(err.into()),
    }
}

fn write_index(instance_dir: &Path, index: &Index) -> Result<()> {
    crate::settings::write_atomically(
        &instance_dir.join(INDEX_FILE),
        &serde_json::to_vec_pretty(index)?,
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::net::sha1_hex;
    use crate::net::test_server::serve;

    fn version_json(
        id: &str,
        project: &str,
        kind: &str,
        file: &str,
        body: &[u8],
        deps: &str,
    ) -> String {
        format!(
            r#"{{"id": "{id}", "project_id": "{project}", "version_number": "1.0-{id}",
               "version_type": "{kind}", "dependencies": {deps},
               "files": [{{"url": "BASE/files/{file}", "filename": "{file}", "primary": true,
                           "size": {size}, "hashes": {{"sha1": "{sha1}", "sha512": "x"}}}}]}}"#,
            size = body.len(),
            sha1 = sha1_hex(body),
        )
    }

    #[tokio::test]
    async fn mod_is_installed_with_required_dependency_and_removed() {
        let main_jar = b"main mod".to_vec();
        let lib_jar = b"library".to_vec();
        let beta_jar = b"beta".to_vec();
        let main = format!(
            "[{}, {}]",
            version_json("v2b", "P1", "beta", "main-beta.jar", &beta_jar, "[]"),
            version_json(
                "v1",
                "P1",
                "release",
                "main.jar",
                &main_jar,
                r#"[{"project_id": "P2", "version_id": null, "dependency_type": "required"},
                    {"project_id": "P3", "version_id": null, "dependency_type": "optional"}]"#,
            ),
        );
        let lib = format!(
            "[{}]",
            version_json("v9", "P2", "release", "lib.jar", &lib_jar, "[]")
        );
        // Файлы раздаёт отдельный сервер — как CDN у Modrinth; API ссылается на его адрес.
        let cdn = serve(HashMap::from([
            ("/files/main.jar", (200, main_jar.clone())),
            ("/files/lib.jar", (200, lib_jar.clone())),
        ]))
        .await;
        let fix = |text: &str| text.replace("BASE", &cdn.base).into_bytes();
        let server = serve(HashMap::from([
            ("/project/P1/version", (200, fix(&main))),
            ("/project/P2/version", (200, fix(&lib))),
            (
                "/project/P2",
                (200, br#"{"title": "Lib", "icon_url": null}"#.to_vec()),
            ),
        ]))
        .await;

        let tmp = tempfile::tempdir().unwrap();
        let instance = tmp.path();
        let game = instance.join("minecraft");
        let target = Target {
            instance_dir: instance,
            game_dir: &game,
            game_version: "1.21.1",
            loader: "fabric",
        };
        let client = net::http_client().unwrap();
        let installed_now = install(&client, &server.base, &target, "P1", "Main", None)
            .await
            .unwrap();

        // Стабильный выпуск, а не более свежая бета; обязательная зависимость — да,
        // необязательная — нет.
        let names: Vec<_> = installed_now
            .iter()
            .map(|m| (m.file_name.as_str(), m.dependency))
            .collect();
        assert_eq!(names, vec![("main.jar", false), ("lib.jar", true)]);
        assert_eq!(installed_now[1].title, "Lib");
        assert_eq!(fs::read(game.join("mods/main.jar")).unwrap(), main_jar);
        assert_eq!(fs::read(game.join("mods/lib.jar")).unwrap(), lib_jar);

        // Повторная установка ничего не дублирует.
        let again = install(&client, &server.base, &target, "P1", "Main", None)
            .await
            .unwrap();
        assert_eq!(again.len(), 2);

        let left = remove(instance, &game, "P1").unwrap();
        assert_eq!(left.len(), 1);
        assert!(!game.join("mods/main.jar").exists());
        assert!(game.join("mods/lib.jar").exists(), "зависимость остаётся");
    }

    #[tokio::test]
    async fn mod_without_a_fitting_version_says_so() {
        let server = serve(HashMap::from([(
            "/project/P1/version",
            (200, b"[]".to_vec()),
        )]))
        .await;
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        let target = Target {
            instance_dir: tmp.path(),
            game_dir: &game,
            game_version: "1.7.10",
            loader: "neoforge",
        };
        let client = net::http_client().unwrap();
        let result = install(&client, &server.base, &target, "P1", "Main", None).await;
        assert!(
            matches!(&result, Err(AppError::ModUnavailable { version, loader }) if version == "1.7.10" && loader == "neoforge"),
            "{result:?}"
        );
    }

    #[test]
    fn files_deleted_by_hand_are_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        fs::create_dir_all(game.join("mods")).unwrap();
        fs::write(game.join("mods/kept.jar"), "x").unwrap();
        let entry = |name: &str| InstalledMod {
            project_id: name.into(),
            version_id: "v".into(),
            version_number: "1".into(),
            title: name.into(),
            file_name: format!("{name}.jar"),
            icon_url: None,
            dependency: false,
        };
        write_index(
            tmp.path(),
            &Index {
                mods: vec![entry("kept"), entry("gone")],
            },
        )
        .unwrap();
        let list = installed(tmp.path(), &game).unwrap();
        assert_eq!(list, vec![entry("kept")]);
    }
}
