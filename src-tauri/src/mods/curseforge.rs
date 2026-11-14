//! Клиент CurseForge API v1 (<https://docs.curseforge.com>). Работает только с ключом
//! разработчика (заголовок `x-api-key`); ключ — свой, чужие брать нельзя (см. CLAUDE.md).
//! Ключ не хранится в коде: его дают при сборке или запуске ([`key`]).
//!
//! У Minecraft в CurseForge номер игры 432; раздел — «класс»: моды 6, ресурспаки 12,
//! шейдеры 6552 ([`super::Kind::curseforge_class`]). Ядра — числами
//! (`modLoaderType`): Forge 1, Fabric 4, Quilt 5, NeoForge 6. Часть авторов запрещает
//! скачивание из сторонних лаунчеров — тогда у файла нет `downloadUrl`, и такой мод
//! можно только открыть на сайте.

use serde::Deserialize;

use crate::error::{AppError, Result};

pub const API: &str = "https://api.curseforge.com";
const GAME_MINECRAFT: &str = "432";
/// CurseForge не отдаёт дальше 10 000-го результата.
pub const MAX_RESULTS: u32 = 10_000;

/// Ключ CurseForge: вшитый при сборке (CI берёт его из секрета репозитория) или из
/// переменной окружения при запуске (`install-local.sh` берёт его из файла вне репозитория).
pub fn key() -> Option<String> {
    option_env!("EFFORTLAUNCHER_CURSEFORGE_KEY")
        .map(str::to_string)
        .or_else(|| std::env::var("EFFORTLAUNCHER_CURSEFORGE_KEY").ok())
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

/// Ядро так, как его зовёт CurseForge.
pub fn loader_type(loader: &str) -> Option<&'static str> {
    match loader {
        "forge" => Some("1"),
        "fabric" => Some("4"),
        "quilt" => Some("5"),
        "neoforge" => Some("6"),
        _ => None,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mod {
    pub id: u64,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub download_count: f64,
    #[serde(default)]
    pub authors: Vec<Author>,
    pub logo: Option<Logo>,
    #[serde(default)]
    pub categories: Vec<Category>,
    pub links: Option<Links>,
    /// `false` — автор запретил скачивание из сторонних лаунчеров.
    pub allow_mod_distribution: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Author {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Logo {
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Links {
    pub website_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub parent_category_id: Option<u32>,
    #[serde(default)]
    pub is_class: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pagination {
    pub total_count: u32,
}

#[derive(Debug, Deserialize)]
struct Page<T> {
    data: T,
    pagination: Option<Pagination>,
}

#[derive(Debug, Deserialize)]
struct One<T> {
    data: T,
}

/// Что искать — те же поля, что у Modrinth, только жанры здесь — номера категорий.
pub struct Search<'a> {
    /// Раздел: моды, ресурспаки, шейдеры.
    pub class_id: u32,
    pub query: &'a str,
    pub game_version: Option<&'a str>,
    pub loader: Option<&'a str>,
    pub categories: &'a [String],
    /// `sortField` CurseForge: 2 — популярность, 3 — обновлены, 6 — скачивания,
    /// 11 — дата выхода, 12 — рейтинг.
    pub sort_field: &'a str,
    pub offset: u32,
    pub page_size: u32,
}

pub async fn search(
    client: &reqwest::Client,
    api: &str,
    key: &str,
    search: &Search<'_>,
) -> Result<(Vec<Mod>, Pagination)> {
    let mut params = vec![
        ("gameId", GAME_MINECRAFT.to_string()),
        ("classId", search.class_id.to_string()),
        ("sortField", search.sort_field.to_string()),
        ("sortOrder", "desc".to_string()),
        ("index", search.offset.to_string()),
        ("pageSize", search.page_size.to_string()),
    ];
    let query = search.query.trim();
    if !query.is_empty() {
        params.push(("searchFilter", query.to_string()));
    }
    if let Some(version) = search.game_version.filter(|v| !v.is_empty()) {
        params.push(("gameVersion", version.to_string()));
    }
    if let Some(loader) = search.loader.and_then(loader_type) {
        params.push(("modLoaderType", loader.to_string()));
    }
    if !search.categories.is_empty() {
        let ids: Vec<u64> = search
            .categories
            .iter()
            .filter_map(|id| id.parse().ok())
            .collect();
        params.push(("categoryIds", serde_json::to_string(&ids)?));
    }
    let page: Page<Vec<Mod>> = get(client, key, &format!("{api}/v1/mods/search"), &params).await?;
    let pagination = page.pagination.unwrap_or(Pagination {
        total_count: search.offset + page.data.len() as u32,
    });
    Ok((page.data, pagination))
}

/// Категории раздела верхнего уровня («Технологии», «Магия»…).
pub async fn categories(
    client: &reqwest::Client,
    api: &str,
    key: &str,
    class_id: u32,
) -> Result<Vec<Category>> {
    let page: One<Vec<Category>> = get(
        client,
        key,
        &format!("{api}/v1/categories"),
        &[
            ("gameId", GAME_MINECRAFT.to_string()),
            ("classId", class_id.to_string()),
        ],
    )
    .await?;
    Ok(page
        .data
        .into_iter()
        .filter(|category| {
            category.is_class != Some(true) && category.parent_category_id == Some(class_id)
        })
        .collect())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub id: u64,
    pub mod_id: u64,
    pub display_name: String,
    pub file_name: String,
    /// 1 — выпуск, 2 — бета, 3 — альфа.
    pub release_type: u32,
    pub file_date: String,
    pub file_length: u64,
    /// `None` — автор запретил скачивание из сторонних лаунчеров.
    pub download_url: Option<String>,
    #[serde(default)]
    pub hashes: Vec<Hash>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Hash {
    pub value: String,
    /// 1 — SHA1, 2 — MD5.
    pub algo: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub mod_id: u64,
    /// 3 — обязательная (1 встроена, 2 необязательная, 5 несовместима…).
    pub relation_type: u32,
}

impl File {
    pub fn sha1(&self) -> Option<&str> {
        self.hashes
            .iter()
            .find(|hash| hash.algo == 1)
            .map(|hash| hash.value.as_str())
    }
}

/// Файлы проекта — под версию игры и ядро, если они заданы; свежие первыми.
pub async fn files(
    client: &reqwest::Client,
    api: &str,
    key: &str,
    mod_id: &str,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<File>> {
    let mut params = vec![("pageSize", "50".to_string())];
    if let Some(game_version) = game_version {
        params.push(("gameVersion", game_version.to_string()));
    }
    if let Some(loader) = loader.and_then(loader_type) {
        params.push(("modLoaderType", loader.to_string()));
    }
    let url = format!("{api}/v1/mods/{}/files", number(mod_id)?);
    let page: Page<Vec<File>> = get(client, key, &url, &params).await?;
    let mut files = page.data;
    // Даты — в ISO 8601, их можно сравнивать как строки.
    files.sort_by(|a, b| b.file_date.cmp(&a.file_date));
    Ok(files)
}

pub async fn mod_info(client: &reqwest::Client, api: &str, key: &str, mod_id: &str) -> Result<Mod> {
    let url = format!("{api}/v1/mods/{}", number(mod_id)?);
    let one: One<Mod> = get(client, key, &url, &[]).await?;
    Ok(one.data)
}

/// id у CurseForge — числа; всё прочее в адрес не пускаем.
fn number(id: &str) -> Result<&str> {
    if !id.is_empty() && id.len() <= 12 && id.bytes().all(|b| b.is_ascii_digit()) {
        Ok(id)
    } else {
        Err(AppError::Invalid(format!(
            "непонятный id мода CurseForge: {id:?}"
        )))
    }
}

async fn get<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    key: &str,
    url: &str,
    params: &[(&str, String)],
) -> Result<T> {
    let url = reqwest::Url::parse_with_params(url, params)
        .map_err(|err| AppError::Invalid(format!("адрес {url}: {err}")))?;
    let response = client
        .get(url)
        .header("x-api-key", key)
        .header("Accept", "application/json")
        .send()
        .await?;
    // 403 — ключ не пустили к этому разделу API (так бывает с поиском у новых ключей):
    // это не «нет сети», а вопрос доступа в консоли CurseForge.
    if response.status() == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::CurseForgeForbidden);
    }
    let response = response.error_for_status()?;
    Ok(serde_json::from_slice(&response.bytes().await?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_read_with_hashes_and_dependencies() {
        let json = r#"{"data": [{"id": 5, "modId": 238222, "displayName": "JEI 19.21",
            "fileName": "jei-1.21.1-neoforge-19.21.0.247.jar", "releaseType": 1,
            "fileDate": "2024-11-02T10:00:00Z", "fileLength": 1234,
            "downloadUrl": "https://edge.forgecdn.net/files/5/jei.jar",
            "hashes": [{"value": "md5md5", "algo": 2}, {"value": "a1b2", "algo": 1}],
            "dependencies": [{"modId": 1, "relationType": 3}, {"modId": 2, "relationType": 2}]}],
            "pagination": {"index": 0, "pageSize": 50, "resultCount": 1, "totalCount": 1}}"#;
        let page: Page<Vec<File>> = serde_json::from_str(json).unwrap();
        let file = &page.data[0];
        assert_eq!(file.sha1(), Some("a1b2"));
        assert_eq!(file.dependencies[0].relation_type, 3);
        assert_eq!(page.pagination.unwrap().total_count, 1);
    }

    #[tokio::test]
    #[ignore = "нужен интернет и ключ: EFFORTLAUNCHER_CURSEFORGE_KEY"]
    async fn real_curseforge_gives_mod_files_and_info() {
        let key = key().expect("нужен ключ CurseForge");
        let client = crate::net::http_client().unwrap();
        let genres = categories(&client, API, &key, 6).await.unwrap();
        assert!(genres.len() > 5, "{genres:?}");
        // JEI — 238222: файлы под NeoForge 1.21.1, с адресом скачивания и SHA1.
        let info = mod_info(&client, API, &key, "238222").await.unwrap();
        assert_eq!(info.slug, "jei");
        let found = files(
            &client,
            API,
            &key,
            "238222",
            Some("1.21.1"),
            Some("neoforge"),
        )
        .await
        .unwrap();
        let file = &found[0];
        assert!(file.file_name.ends_with(".jar"), "{}", file.file_name);
        assert!(file.download_url.is_some(), "JEI разрешает скачивание");
        assert_eq!(file.sha1().map(str::len), Some(40));
    }

    #[tokio::test]
    #[ignore = "нужен интернет и ключ: EFFORTLAUNCHER_CURSEFORGE_KEY"]
    async fn real_curseforge_search_finds_jei() {
        let key = key().expect("нужен ключ CurseForge");
        let client = crate::net::http_client().unwrap();
        let (mods, pagination) = search(
            &client,
            API,
            &key,
            &Search {
                class_id: 6,
                query: "jei",
                game_version: Some("1.21.1"),
                loader: Some("neoforge"),
                categories: &[],
                sort_field: "2",
                offset: 0,
                page_size: 20,
            },
        )
        .await
        .unwrap();
        assert!(pagination.total_count > 0);
        assert!(mods.iter().any(|m| m.slug == "jei"));
    }

    #[test]
    fn loaders_and_ids_are_checked() {
        assert_eq!(loader_type("neoforge"), Some("6"));
        assert_eq!(loader_type("vanilla"), None);
        assert!(number("238222").is_ok());
        assert!(number("../1").is_err());
    }
}
