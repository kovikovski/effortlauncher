//! Моды, ресурспаки и шейдеры ([`Kind`]): поиск и установка в сборку прямо из лаунчера —
//! из Modrinth ([`modrinth`], открытый API без ключа) и CurseForge ([`curseforge`], только со
//! своим ключом разработчика).
//!
//! Ответы источников переводятся в единый вид для интерфейса ([`ModHit`], [`ModCategory`]).
//! Установка: под версию игры (и ядро — у модов) берётся свежий стабильный выпуск (нет
//! стабильных — самый свежий), к моду — обязательные зависимости, каждая один раз; уже
//! стоящие пропускаются. Всё качается с проверкой SHA1 в папку типа ([`Kind::folder`]).
//! Что поставил лаунчер, записано в `<инстанс>/mods.json` (рядом с instance.json, не в папке
//! игры): так видно «установлен» и можно убрать. Всё содержимое папок сборки, и положенное
//! руками тоже, — в [`content`]: там же включение и выключение.

pub mod content;
pub mod curseforge;
pub mod modrinth;

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::net::{self, Download};
use crate::paths::safe_name;

pub use modrinth::Search;

const INDEX_FILE: &str = "mods.json";
/// Больше за одну установку не ставим: значит, зависимости зациклились или сломаны.
const MAX_MODS_PER_INSTALL: usize = 40;
const PARALLEL_DOWNLOADS: usize = 4;

/// Откуда мод.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Modrinth,
    Curseforge,
}

/// Что лежит в сборке и ищется в каталогах.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Mod,
    Resourcepack,
    Shader,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Mod, Kind::Resourcepack, Kind::Shader];

    /// Папка в папке игры, откуда это берут игра и ядро.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Resourcepack => "resourcepacks",
            Kind::Shader => "shaderpacks",
        }
    }

    /// `project_type` у Modrinth — он же кусок адреса страницы на сайте.
    pub fn modrinth_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Resourcepack => "resourcepack",
            Kind::Shader => "shader",
        }
    }

    /// Номер «класса» у CurseForge.
    pub fn curseforge_class(self) -> u32 {
        match self {
            Kind::Mod => 6,
            Kind::Resourcepack => 12,
            Kind::Shader => 6552,
        }
    }

    /// Раздел в адресе страницы на CurseForge.
    fn curseforge_section(self) -> &'static str {
        match self {
            Kind::Mod => "mc-mods",
            Kind::Resourcepack => "texture-packs",
            Kind::Shader => "shaders",
        }
    }
}

/// Где API источника. Настоящие адреса — [`Api::real`]; в тестах — локальный сервер.
pub enum Api {
    Modrinth { base: String },
    CurseForge { base: String, key: String },
}

impl Api {
    pub fn real(source: Source) -> Result<Self> {
        Ok(match source {
            Source::Modrinth => Api::Modrinth {
                base: modrinth::API.to_string(),
            },
            Source::Curseforge => Api::CurseForge {
                base: curseforge::API.to_string(),
                key: curseforge::key().ok_or(AppError::CurseForgeKeyMissing)?,
            },
        })
    }

    fn source(&self) -> Source {
        match self {
            Api::Modrinth { .. } => Source::Modrinth,
            Api::CurseForge { .. } => Source::Curseforge,
        }
    }
}

/// Мод в результатах поиска — одинаково для обоих источников.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModHit {
    pub source: Source,
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    /// id категорий — те же, что у [`ModCategory::id`].
    pub categories: Vec<String>,
    pub downloads: u64,
    pub icon_url: Option<String>,
    /// Страница мода на сайте источника.
    pub page_url: String,
    /// `false` — автор запретил скачивание из лаунчеров: только «открыть на сайте».
    pub can_install: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPage {
    pub hits: Vec<ModHit>,
    pub total_hits: u32,
}

/// Жанр: у Modrinth значок — SVG-разметка, у CurseForge — адрес картинки.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModCategory {
    pub id: String,
    pub name: String,
    /// Группа, если источник их делит (Modrinth: `categories`, `features`, `resolutions`,
    /// `performance impact`); нет — все в одной.
    pub group: Option<String>,
    pub icon_svg: Option<String>,
    pub icon_url: Option<String>,
}

pub async fn categories(
    client: &reqwest::Client,
    api: &Api,
    kind: Kind,
) -> Result<Vec<ModCategory>> {
    Ok(match api {
        Api::Modrinth { base } => modrinth::categories(client, base, kind)
            .await?
            .into_iter()
            .map(|category| ModCategory {
                id: category.name.clone(),
                name: category.name,
                group: Some(category.header),
                icon_svg: Some(category.icon),
                icon_url: None,
            })
            .collect(),
        Api::CurseForge { base, key } => {
            let mut list: Vec<ModCategory> =
                curseforge::categories(client, base, key, kind.curseforge_class())
                    .await?
                    .into_iter()
                    .map(|category| ModCategory {
                        id: category.id.to_string(),
                        name: category.name,
                        group: None,
                        icon_svg: None,
                        icon_url: category.icon_url,
                    })
                    .collect();
            list.sort_by(|a, b| a.name.cmp(&b.name));
            list
        }
    })
}

pub async fn search(client: &reqwest::Client, api: &Api, search: &Search) -> Result<ModPage> {
    match api {
        Api::Modrinth { base } => {
            let page = modrinth::search(client, base, search).await?;
            Ok(ModPage {
                total_hits: page.total_hits,
                hits: page
                    .hits
                    .into_iter()
                    .map(|hit| ModHit {
                        source: Source::Modrinth,
                        page_url: format!(
                            "https://modrinth.com/{}/{}",
                            search.kind.modrinth_type(),
                            hit.slug
                        ),
                        project_id: hit.project_id,
                        slug: hit.slug,
                        title: hit.title,
                        description: hit.description,
                        author: hit.author,
                        categories: hit.display_categories,
                        downloads: hit.downloads,
                        icon_url: hit.icon_url,
                        can_install: true,
                    })
                    .collect(),
            })
        }
        Api::CurseForge { base, key } => {
            if search.offset >= curseforge::MAX_RESULTS {
                return Ok(ModPage {
                    hits: Vec::new(),
                    total_hits: curseforge::MAX_RESULTS,
                });
            }
            let sort_field = match search.sort {
                modrinth::Sort::Relevance => "2",
                modrinth::Sort::Downloads => "6",
                modrinth::Sort::Follows => "12",
                modrinth::Sort::Newest => "11",
                modrinth::Sort::Updated => "3",
            };
            let query = curseforge::Search {
                class_id: search.kind.curseforge_class(),
                query: &search.query,
                game_version: search.game_version.as_deref(),
                loader: search.loader.as_deref(),
                categories: &search.categories,
                sort_field,
                offset: search.offset,
                page_size: modrinth::PAGE,
            };
            let (mods, pagination) = curseforge::search(client, base, key, &query).await?;
            Ok(ModPage {
                total_hits: pagination.total_count.min(curseforge::MAX_RESULTS),
                hits: mods
                    .into_iter()
                    .map(|item| curseforge_hit(item, search.kind))
                    .collect(),
            })
        }
    }
}

fn curseforge_hit(item: curseforge::Mod, kind: Kind) -> ModHit {
    ModHit {
        source: Source::Curseforge,
        project_id: item.id.to_string(),
        page_url: curseforge_page(&item, kind),
        title: item.name,
        description: item.summary,
        author: item
            .authors
            .first()
            .map(|author| author.name.clone())
            .unwrap_or_default(),
        categories: item
            .categories
            .iter()
            .map(|category| category.id.to_string())
            .collect(),
        downloads: item.download_count.max(0.0) as u64,
        icon_url: item.logo.and_then(|logo| logo.thumbnail_url),
        can_install: item.allow_mod_distribution != Some(false),
        slug: item.slug,
    }
}

fn curseforge_page(item: &curseforge::Mod, kind: Kind) -> String {
    item.links
        .as_ref()
        .and_then(|links| links.website_url.clone())
        .unwrap_or_else(|| {
            format!(
                "https://www.curseforge.com/minecraft/{}/{}",
                kind.curseforge_section(),
                item.slug
            )
        })
}

/// Мод (ресурспак, шейдер), который поставил лаунчер.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    /// У записей до ресурспаков и шейдеров поля нет — значит, мод.
    #[serde(default)]
    pub kind: Kind,
    /// Откуда; у записей до появления CurseForge поля нет — значит, Modrinth.
    #[serde(default)]
    pub source: Source,
    pub project_id: String,
    pub version_id: String,
    pub version_number: String,
    pub title: String,
    /// Имя файла во включённом виде (выключенный лежит как `<имя>.disabled`).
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
    /// Папка игры (там — mods/, resourcepacks/, shaderpacks/).
    pub game_dir: &'a Path,
    pub game_version: &'a str,
    /// Ядро: `fabric`, `forge`, `neoforge`; у ванильной сборки — `None`, и туда ставятся
    /// только ресурспаки и шейдеры.
    pub loader: Option<&'a str>,
}

/// Что поставил лаунчер — из того, что всё ещё на месте, включённым или выключенным
/// (человек мог удалить файл руками).
pub fn installed(instance_dir: &Path, game_dir: &Path) -> Result<Vec<InstalledMod>> {
    Ok(read_index(instance_dir)?
        .mods
        .into_iter()
        .filter(|item| content::locate(game_dir, item.kind, &item.file_name).is_some())
        .collect())
}

/// Мод — что ставить в очереди: проект (любой подходящий выпуск) или точный выпуск
/// (так зависимости указывает только Modrinth).
enum Wanted {
    Project(String),
    Version(String),
}

/// Выпуск мода, который ставим: файл и что ему нужно.
struct Release {
    project_id: String,
    version_id: String,
    version_number: String,
    file_name: String,
    url: String,
    sha1: Option<String>,
    size: u64,
    needs: Vec<Wanted>,
}

/// Свежий подходящий выпуск под сборку; `None` — подходящего нет.
///
/// Мод — строго под версию игры и ядро. Ресурспаки и шейдеры авторы помечают версиями
/// игры небрежно, а работают они обычно и на соседних: нет выпуска под версию сборки —
/// берём самый свежий вообще (игра сама предупредит, если пак для другой версии).
async fn latest(
    client: &reqwest::Client,
    api: &Api,
    id: &str,
    kind: Kind,
    target: &Target<'_>,
) -> Result<Option<Release>> {
    let loader = if kind == Kind::Mod {
        target.loader
    } else {
        None
    };
    let fallback = kind != Kind::Mod;
    match api {
        Api::Modrinth { base } => {
            let mut versions =
                modrinth::versions(client, base, id, Some(target.game_version), loader).await?;
            if versions.is_empty() && fallback {
                versions = modrinth::versions(client, base, id, None, None).await?;
            }
            pick(versions, |v| v.version_type == "release")
                .map(|version| modrinth_release(version, kind))
                .transpose()
        }
        Api::CurseForge { base, key } => {
            let mut files =
                curseforge::files(client, base, key, id, Some(target.game_version), loader).await?;
            if files.is_empty() && fallback {
                files = curseforge::files(client, base, key, id, None, None).await?;
            }
            let Some(file) = pick(files, |file| file.release_type == 1) else {
                return Ok(None);
            };
            let Some(url) = file.download_url.clone() else {
                // Автор запретил скачивание из лаунчеров — даём ссылку на страницу.
                let info = curseforge::mod_info(client, base, key, id).await?;
                return Err(AppError::ModDownloadBlocked {
                    url: curseforge_page(&info, kind),
                });
            };
            Ok(Some(Release {
                project_id: file.mod_id.to_string(),
                version_id: file.id.to_string(),
                version_number: file.display_name.clone(),
                file_name: file.file_name.clone(),
                url,
                sha1: file.sha1().map(str::to_string),
                size: file.file_length,
                // Зависимости бывают только у модов: «зависимость» ресурспака — это обычно
                // мод (OptiFine, CIT), его в папку ресурспаков класть нельзя.
                needs: file
                    .dependencies
                    .iter()
                    .filter(|dependency| kind == Kind::Mod && dependency.relation_type == 3)
                    .map(|dependency| Wanted::Project(dependency.mod_id.to_string()))
                    .collect(),
            }))
        }
    }
}

/// Точный выпуск по id — только у Modrinth (CurseForge указывает зависимости проектами).
async fn exact(client: &reqwest::Client, api: &Api, id: &str) -> Result<Release> {
    match api {
        Api::Modrinth { base } => {
            modrinth_release(modrinth::version(client, base, id).await?, Kind::Mod)
        }
        Api::CurseForge { .. } => Err(AppError::Invalid(
            "CurseForge не указывает зависимости выпусками".to_string(),
        )),
    }
}

fn modrinth_release(version: modrinth::Version, kind: Kind) -> Result<Release> {
    let file = version
        .primary_file()
        .cloned()
        .ok_or_else(|| AppError::Invalid("у выпуска мода нет файла".to_string()))?;
    let needs = version
        .dependencies
        .iter()
        .filter(|dependency| kind == Kind::Mod && dependency.dependency_type == "required")
        .filter_map(|dependency| {
            dependency
                .version_id
                .clone()
                .map(Wanted::Version)
                .or_else(|| dependency.project_id.clone().map(Wanted::Project))
        })
        .collect();
    Ok(Release {
        project_id: version.project_id,
        version_id: version.id,
        version_number: version.version_number,
        file_name: file.filename,
        url: file.url,
        sha1: Some(file.hashes.sha1),
        size: file.size,
        needs,
    })
}

/// Название и иконка проекта — для зависимостей, которые ставятся сами.
async fn project_info(
    client: &reqwest::Client,
    api: &Api,
    id: &str,
) -> Result<(String, Option<String>)> {
    match api {
        Api::Modrinth { base } => {
            let project = modrinth::project(client, base, id).await?;
            Ok((project.title, project.icon_url))
        }
        Api::CurseForge { base, key } => {
            let info = curseforge::mod_info(client, base, key, id).await?;
            Ok((info.name, info.logo.and_then(|logo| logo.thumbnail_url)))
        }
    }
}

/// Ставит мод с обязательными зависимостями (ресурспак, шейдер — без них). Возвращает
/// всё, что теперь стоит.
pub async fn install(
    client: &reqwest::Client,
    api: &Api,
    target: &Target<'_>,
    kind: Kind,
    project_id: &str,
    title: &str,
    icon_url: Option<String>,
) -> Result<Vec<InstalledMod>> {
    let source = api.source();
    let mut index = Index {
        mods: installed(target.instance_dir, target.game_dir)?,
    };
    if kind == Kind::Mod && target.loader.is_none() {
        return Err(AppError::Invalid(
            "в ванильную сборку моды не ставятся".to_string(),
        ));
    }
    let mut seen: HashSet<(Source, String)> = index
        .mods
        .iter()
        .filter(|item| item.kind == kind)
        .map(|item| (item.source, item.project_id.clone()))
        .collect();
    let mut queue = VecDeque::from([(Wanted::Project(project_id.to_string()), false)]);
    let mut planned: Vec<(Release, InstalledMod)> = Vec::new();

    while let Some((wanted, dependency)) = queue.pop_front() {
        if planned.len() >= MAX_MODS_PER_INSTALL {
            return Err(AppError::Invalid(
                "у мода слишком много зависимостей — похоже, они сломаны".to_string(),
            ));
        }
        let mut release = match wanted {
            Wanted::Project(id) => {
                if seen.contains(&(source, id.clone())) {
                    continue;
                }
                latest(client, api, &id, kind, target)
                    .await?
                    .ok_or_else(|| AppError::ModUnavailable {
                        version: target.game_version.to_string(),
                        loader: target.loader.unwrap_or("vanilla").to_string(),
                    })?
            }
            Wanted::Version(id) => exact(client, api, &id).await?,
        };
        if !seen.insert((source, release.project_id.clone())) {
            continue;
        }
        safe_name(&release.file_name)?;
        let (title, icon_url) = if dependency {
            project_info(client, api, &release.project_id).await?
        } else {
            (title.to_string(), icon_url.clone())
        };
        let item = InstalledMod {
            kind,
            source,
            project_id: release.project_id.clone(),
            version_id: release.version_id.clone(),
            version_number: release.version_number.clone(),
            title,
            file_name: release.file_name.clone(),
            icon_url,
            dependency,
        };
        queue.extend(
            std::mem::take(&mut release.needs)
                .into_iter()
                .map(|need| (need, true)),
        );
        planned.push((release, item));
    }

    let downloads = planned
        .iter()
        .map(|(release, _)| Download {
            url: release.url.clone(),
            path: target.game_dir.join(kind.folder()).join(&release.file_name),
            sha1: release.sha1.clone(),
            size: Some(release.size),
            executable: false,
        })
        .collect();
    net::download_all(client, downloads, PARALLEL_DOWNLOADS, |_| {}).await?;

    index.mods.extend(planned.into_iter().map(|(_, item)| item));
    write_index(target.instance_dir, &index)?;
    Ok(index.mods)
}

/// Убирает то, что поставил лаунчер: файл (включённый или выключенный) и запись из
/// mods.json. Зависимости остаются — ими могут пользоваться другие моды.
pub fn remove(
    instance_dir: &Path,
    game_dir: &Path,
    kind: Kind,
    source: Source,
    project_id: &str,
) -> Result<Vec<InstalledMod>> {
    let mut index = read_index(instance_dir)?;
    let mine = |item: &InstalledMod| {
        item.kind == kind && item.source == source && item.project_id == project_id
    };
    if let Some(item) = index.mods.iter().find(|item| mine(item)) {
        safe_name(&item.file_name)?;
        if let Some(path) = content::locate(game_dir, kind, &item.file_name) {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
    index.mods.retain(|item| !mine(item));
    write_index(instance_dir, &index)?;
    installed(instance_dir, game_dir)
}

/// Свежий стабильный выпуск; стабильных нет — самый свежий. Списки — от новых к старым.
fn pick<T>(items: Vec<T>, stable: impl Fn(&T) -> bool) -> Option<T> {
    let at = items.iter().position(stable).unwrap_or(0);
    items.into_iter().nth(at)
}

fn read_index(instance_dir: &Path) -> Result<Index> {
    match fs::read(instance_dir.join(INDEX_FILE)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(Index::default()),
        Err(err) => Err(err.into()),
    }
}

/// Забыть запись о файле: человек удалил его из сборки.
pub fn forget(instance_dir: &Path, kind: Kind, file_name: &str) -> Result<()> {
    let mut index = read_index(instance_dir)?;
    let before = index.mods.len();
    index
        .mods
        .retain(|item| !(item.kind == kind && item.file_name == file_name));
    if index.mods.len() != before {
        write_index(instance_dir, &index)?;
    }
    Ok(())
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
            loader: Some("fabric"),
        };
        let client = net::http_client().unwrap();
        let installed_now = install(
            &client,
            &Api::Modrinth {
                base: server.base.clone(),
            },
            &target,
            Kind::Mod,
            "P1",
            "Main",
            None,
        )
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
        let again = install(
            &client,
            &Api::Modrinth {
                base: server.base.clone(),
            },
            &target,
            Kind::Mod,
            "P1",
            "Main",
            None,
        )
        .await
        .unwrap();
        assert_eq!(again.len(), 2);

        let left = remove(instance, &game, Kind::Mod, Source::Modrinth, "P1").unwrap();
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
            loader: Some("neoforge"),
        };
        let client = net::http_client().unwrap();
        let result = install(
            &client,
            &Api::Modrinth {
                base: server.base.clone(),
            },
            &target,
            Kind::Mod,
            "P1",
            "Main",
            None,
        )
        .await;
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
            kind: Kind::Mod,
            source: Source::Modrinth,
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

    fn curseforge_file(
        id: u64,
        mod_id: u64,
        name: &str,
        body: &[u8],
        url: Option<&str>,
        deps: &str,
    ) -> String {
        let url = url.map_or("null".to_string(), |url| format!("\"{url}\""));
        format!(
            r#"{{"id": {id}, "modId": {mod_id}, "displayName": "{name}", "fileName": "{name}",
               "releaseType": 1, "fileDate": "2026-01-0{id}T00:00:00Z", "fileLength": {size},
               "downloadUrl": {url}, "hashes": [{{"value": "{sha1}", "algo": 1}}],
               "dependencies": {deps}}}"#,
            size = body.len(),
            sha1 = sha1_hex(body),
        )
    }

    #[tokio::test]
    async fn curseforge_mod_is_installed_with_its_required_dependency() {
        let main_jar = b"cf main".to_vec();
        let lib_jar = b"cf lib".to_vec();
        let cdn = serve(HashMap::from([
            ("/main.jar", (200, main_jar.clone())),
            ("/lib.jar", (200, lib_jar.clone())),
        ]))
        .await;
        let main = curseforge_file(
            1,
            10,
            "main.jar",
            &main_jar,
            Some(&format!("{}/main.jar", cdn.base)),
            r#"[{"modId": 20, "relationType": 3}, {"modId": 30, "relationType": 2}]"#,
        );
        let lib = curseforge_file(
            2,
            20,
            "lib.jar",
            &lib_jar,
            Some(&format!("{}/lib.jar", cdn.base)),
            "[]",
        );
        let server = serve(HashMap::from([
            (
                "/v1/mods/10/files",
                (200, format!(r#"{{"data": [{main}]}}"#).into_bytes()),
            ),
            (
                "/v1/mods/20/files",
                (200, format!(r#"{{"data": [{lib}]}}"#).into_bytes()),
            ),
            (
                "/v1/mods/20",
                (
                    200,
                    br#"{"data": {"id": 20, "name": "CF Lib", "slug": "cf-lib"}}"#.to_vec(),
                ),
            ),
        ]))
        .await;
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        let target = Target {
            instance_dir: tmp.path(),
            game_dir: &game,
            game_version: "1.21.1",
            loader: Some("neoforge"),
        };
        let api = Api::CurseForge {
            base: server.base.clone(),
            key: "test".into(),
        };
        let client = net::http_client().unwrap();
        let list = install(&client, &api, &target, Kind::Mod, "10", "CF Main", None)
            .await
            .unwrap();
        let got: Vec<_> = list
            .iter()
            .map(|m| (m.source, m.title.as_str(), m.dependency))
            .collect();
        assert_eq!(
            got,
            vec![
                (Source::Curseforge, "CF Main", false),
                (Source::Curseforge, "CF Lib", true)
            ]
        );
        assert_eq!(fs::read(game.join("mods/lib.jar")).unwrap(), lib_jar);

        // У Modrinth может быть проект с тем же id — это другой мод, его не путаем.
        let left = remove(tmp.path(), &game, Kind::Mod, Source::Modrinth, "10").unwrap();
        assert_eq!(left.len(), 2);
        let left = remove(tmp.path(), &game, Kind::Mod, Source::Curseforge, "10").unwrap();
        assert_eq!(left.len(), 1);
    }

    #[tokio::test]
    async fn curseforge_mod_without_download_points_to_the_site() {
        let blocked = curseforge_file(1, 10, "main.jar", b"x", None, "[]");
        let server = serve(HashMap::from([
            ("/v1/mods/10/files", (200, format!(r#"{{"data": [{blocked}]}}"#).into_bytes())),
            (
                "/v1/mods/10",
                (
                    200,
                    br#"{"data": {"id": 10, "name": "Closed", "slug": "closed",
                        "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/closed"}}}"#
                        .to_vec(),
                ),
            ),
        ]))
        .await;
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        let target = Target {
            instance_dir: tmp.path(),
            game_dir: &game,
            game_version: "1.21.1",
            loader: Some("fabric"),
        };
        let api = Api::CurseForge {
            base: server.base.clone(),
            key: "test".into(),
        };
        let client = net::http_client().unwrap();
        let result = install(&client, &api, &target, Kind::Mod, "10", "Closed", None).await;
        assert!(
            matches!(&result, Err(AppError::ModDownloadBlocked { url }) if url.ends_with("/closed")),
            "{result:?}"
        );
    }

    #[test]
    fn old_index_entries_are_modrinth() {
        let item: InstalledMod = serde_json::from_str(
            r#"{"projectId": "P", "versionId": "v", "versionNumber": "1", "title": "T",
                "fileName": "t.jar"}"#,
        )
        .unwrap();
        assert_eq!(item.source, Source::Modrinth);
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    /// Шейдер и ресурспак — в ванильную сборку, из обоих каталогов, в свои папки.
    #[tokio::test]
    #[ignore = "нужен интернет и ключ: EFFORTLAUNCHER_CURSEFORGE_KEY"]
    async fn real_packs_and_shaders_install_into_their_folders() {
        let client = net::http_client().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("minecraft");
        let target = Target {
            instance_dir: tmp.path(),
            game_dir: &game,
            game_version: "1.21.1",
            loader: None,
        };
        let modrinth = Api::real(Source::Modrinth).unwrap();
        let curseforge = Api::real(Source::Curseforge).unwrap();
        for (api, kind, query) in [
            (&modrinth, Kind::Shader, "complementary"),
            (&modrinth, Kind::Resourcepack, "faithful"),
            (&curseforge, Kind::Shader, "bsl"),
            (&curseforge, Kind::Resourcepack, "faithful"),
        ] {
            let genres = categories(&client, api, kind).await.unwrap();
            assert!(!genres.is_empty(), "{kind:?}");
            let page = search(
                &client,
                api,
                &Search {
                    kind,
                    query: query.into(),
                    game_version: Some("1.21.1".into()),
                    ..Search::default()
                },
            )
            .await
            .unwrap();
            let hit = page
                .hits
                .iter()
                .find(|hit| hit.can_install)
                .unwrap_or_else(|| panic!("{kind:?} {query}: ничего"));
            println!(
                "{:?} {kind:?}: {} → {}",
                hit.source, hit.title, hit.page_url
            );
            install(
                &client,
                api,
                &target,
                kind,
                &hit.project_id,
                &hit.title,
                None,
            )
            .await
            .unwrap();
        }
        let items = content::list(tmp.path(), &game).unwrap();
        for item in &items {
            println!("{:?} {} {:?}", item.kind, item.name, item.size);
        }
        assert_eq!(items.iter().filter(|i| i.kind == Kind::Shader).count(), 2);
        assert_eq!(
            items
                .iter()
                .filter(|i| i.kind == Kind::Resourcepack)
                .count(),
            2
        );
        assert!(items.iter().all(|i| i.installed.is_some() && i.enabled));
        // Мод в ванильную сборку — нельзя.
        assert!(
            install(
                &client,
                &modrinth,
                &target,
                Kind::Mod,
                "AANobbMI",
                "Sodium",
                None
            )
            .await
            .is_err()
        );
    }
}
