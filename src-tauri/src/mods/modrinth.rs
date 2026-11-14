//! Клиент Modrinth API v2 (<https://docs.modrinth.com>): открытый, без ключа.
//!
//! Адрес API — параметром: в обычной работе это [`API`], в тестах — локальный сервер.
//! Ответы Modrinth — в snake_case, интерфейсу отдаём camelCase, как везде в лаунчере.

use serde::{Deserialize, Serialize};

use super::Kind;
use crate::error::{AppError, Result};

pub const API: &str = "https://api.modrinth.com/v2";
/// Сколько модов на одной странице поиска.
pub const PAGE: u32 = 20;

/// Порядок результатов поиска (у Modrinth — `index`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    Relevance,
    Downloads,
    Follows,
    Newest,
    Updated,
}

impl Sort {
    fn index(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
            Sort::Updated => "updated",
        }
    }
}

/// Что искать.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Search {
    /// Что ищем: моды, ресурспаки или шейдеры.
    pub kind: Kind,
    pub query: String,
    /// Версия игры (`1.21.1`); пусто — любая.
    pub game_version: Option<String>,
    /// Ядро так, как его зовёт Modrinth: `fabric`, `forge`, `neoforge`, `quilt`.
    /// Только для модов: у ресурспаков и шейдеров ядра нет.
    pub loader: Option<String>,
    /// Категории («жанры»): мод должен быть во всех выбранных — как на сайте Modrinth.
    pub categories: Vec<String>,
    pub sort: Sort,
    pub offset: u32,
}

/// Мод в результатах поиска.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    #[serde(default)]
    pub display_categories: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SearchPage {
    pub hits: Vec<Hit>,
    pub offset: u32,
    pub limit: u32,
    pub total_hits: u32,
}

pub async fn search(client: &reqwest::Client, api: &str, search: &Search) -> Result<SearchPage> {
    let mut facets = vec![vec![format!(
        "project_type:{}",
        search.kind.modrinth_type()
    )]];
    if let Some(version) = search.game_version.as_deref().filter(|v| !v.is_empty()) {
        facets.push(vec![format!("versions:{version}")]);
    }
    if let Some(loader) = search
        .loader
        .as_deref()
        .filter(|l| !l.is_empty() && search.kind == Kind::Mod)
    {
        facets.push(vec![format!("categories:{loader}")]);
    }
    for category in &search.categories {
        facets.push(vec![format!("categories:{category}")]);
    }
    let facets = serde_json::to_string(&facets)?;
    let offset = search.offset.to_string();
    let limit = PAGE.to_string();
    let url = with_params(
        &format!("{api}/search"),
        &[
            ("query", search.query.trim()),
            ("facets", facets.as_str()),
            ("index", search.sort.index()),
            ("offset", offset.as_str()),
            ("limit", limit.as_str()),
        ],
    )?;
    json(client.get(url)).await
}

/// Категория Modrinth («жанр»): `adventure`, `optimization`… `icon` — SVG-картинка.
/// `header` — группа: `categories` (жанры), а у ресурспаков и шейдеров ещё `features`,
/// `resolutions`, `performance impact`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Category {
    pub name: String,
    pub icon: String,
    #[serde(default, skip_serializing)]
    project_type: String,
    #[serde(default)]
    pub header: String,
}

/// Жанры под тип: у модов — только `categories` (ядра и «клиент/сервер» — не жанры),
/// у ресурспаков и шейдеров — все группы.
pub async fn categories(client: &reqwest::Client, api: &str, kind: Kind) -> Result<Vec<Category>> {
    let all: Vec<Category> = json(client.get(format!("{api}/tag/category"))).await?;
    Ok(all
        .into_iter()
        .filter(|category| {
            category.project_type == kind.modrinth_type()
                && (kind != Kind::Mod || category.header == "categories")
        })
        .collect())
}

/// Версия мода (выпуск) — с файлами и зависимостями.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    /// `release`, `beta`, `alpha`.
    pub version_type: String,
    pub files: Vec<File>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct File {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub size: u64,
    pub hashes: Hashes,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hashes {
    pub sha1: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dependency {
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    /// `required`, `optional`, `incompatible`, `embedded`.
    pub dependency_type: String,
}

impl Version {
    /// Главный файл выпуска (обычно он один).
    pub fn primary_file(&self) -> Option<&File> {
        self.files
            .iter()
            .find(|file| file.primary)
            .or(self.files.first())
    }
}

/// Выпуски проекта от новых к старым — под версию игры и ядро, если они заданы
/// (у ресурспаков и шейдеров ядра нет).
pub async fn versions(
    client: &reqwest::Client,
    api: &str,
    project: &str,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<Version>> {
    let mut params = Vec::new();
    if let Some(loader) = loader {
        params.push(("loaders", serde_json::to_string(&[loader])?));
    }
    if let Some(game_version) = game_version {
        params.push(("game_versions", serde_json::to_string(&[game_version])?));
    }
    let params: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let url = with_params(
        &format!("{api}/project/{}/version", path_part(project)?),
        &params,
    )?;
    json(client.get(url)).await
}

/// Один выпуск по id — для зависимостей, указанных точной версией.
pub async fn version(client: &reqwest::Client, api: &str, id: &str) -> Result<Version> {
    json(client.get(format!("{api}/version/{}", path_part(id)?))).await
}

/// Название проекта — для зависимостей, которые ставятся сами.
#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub title: String,
    #[serde(default)]
    pub icon_url: Option<String>,
}

pub async fn project(client: &reqwest::Client, api: &str, id: &str) -> Result<Project> {
    json(client.get(format!("{api}/project/{}", path_part(id)?))).await
}

/// id и slug у Modrinth — латиница, цифры, `-` и `_`; всё прочее в адрес не пускаем.
fn path_part(id: &str) -> Result<&str> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if ok {
        Ok(id)
    } else {
        Err(AppError::Invalid(format!("непонятный id мода: {id:?}")))
    }
}

/// Адрес с параметрами запроса — они кодируются сами (пробелы, кавычки, скобки фасетов).
fn with_params(base: &str, params: &[(&str, &str)]) -> Result<reqwest::Url> {
    reqwest::Url::parse_with_params(base, params)
        .map_err(|err| AppError::Invalid(format!("адрес {base}: {err}")))
}

async fn json<T: serde::de::DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T> {
    let response = request.send().await?.error_for_status()?;
    Ok(serde_json::from_slice(&response.bytes().await?)?)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const SEARCH: &str = r#"{"hits": [{"project_id": "AANobbMI", "slug": "sodium",
        "title": "Sodium", "description": "Fast", "author": "jellysquid3",
        "display_categories": ["optimization", "fabric"], "downloads": 1000, "follows": 50,
        "icon_url": "https://cdn.modrinth.com/s.png", "project_type": "mod"}],
        "offset": 0, "limit": 20, "total_hits": 1}"#;

    #[test]
    fn search_page_is_read_and_given_to_the_interface_in_camel_case() {
        let page: SearchPage = serde_json::from_str(SEARCH).unwrap();
        assert_eq!(page.hits[0].title, "Sodium");
        let out = serde_json::to_value(&page).unwrap();
        assert_eq!(out["totalHits"], 1);
        assert_eq!(out["hits"][0]["projectId"], "AANobbMI");
        assert_eq!(out["hits"][0]["iconUrl"], "https://cdn.modrinth.com/s.png");
    }

    #[tokio::test]
    #[ignore = "нужен интернет: настоящий Modrinth"]
    async fn real_modrinth_answers_our_queries() {
        let client = crate::net::http_client().unwrap();
        let genres = categories(&client, API, Kind::Mod).await.unwrap();
        let names: Vec<_> = genres.iter().map(|c| c.name.as_str()).collect();
        assert!(
            names.contains(&"adventure") && names.contains(&"optimization"),
            "{names:?}"
        );
        assert!(!names.contains(&"fabric"), "ядра — не жанры");

        let page = search(
            &client,
            API,
            &Search {
                kind: Kind::Mod,
                query: "sodium".into(),
                game_version: Some("1.21.1".into()),
                loader: Some("fabric".into()),
                categories: vec!["optimization".into()],
                sort: Sort::Downloads,
                offset: 0,
            },
        )
        .await
        .unwrap();
        let sodium = page
            .hits
            .iter()
            .find(|hit| hit.slug == "sodium")
            .expect("sodium найден");

        let found = versions(
            &client,
            API,
            &sodium.project_id,
            Some("1.21.1"),
            Some("fabric"),
        )
        .await
        .unwrap();
        let file = found[0].primary_file().unwrap();
        assert!(file.filename.ends_with(".jar"), "{}", file.filename);
        assert_eq!(file.hashes.sha1.len(), 40);
    }

    #[test]
    fn strange_ids_do_not_get_into_urls() {
        assert!(path_part("AANobbMI").is_ok());
        assert!(path_part("fabric-api").is_ok());
        assert!(path_part("../../etc").is_err());
        assert!(path_part("a?b=c").is_err());
    }
}
