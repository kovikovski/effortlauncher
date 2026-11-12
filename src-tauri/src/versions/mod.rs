//! Версии игры: манифест piston-meta, скачивание client.jar, библиотек, ассетов и natives.
//!
//! Сейчас здесь только манифест — список всех версий Minecraft, который публикует Mojang.
//! У каждой версии в нём есть ссылка на её собственный JSON (библиотеки, ассеты, аргументы
//! запуска) и SHA1 этого JSON; скачивание по ним — следующий шаг этапа 2.
//!
//! Манифест кэшируется на диск: без сети лаунчер покажет последний удачно скачанный список.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

const MANIFEST_FILE: &str = "version_manifest_v2.json";
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Тип версии, как его называет Mojang: `release`, `snapshot`, `old_beta`, `old_alpha`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionKind {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
    /// Mojang может завести новый тип — из-за него не должен ломаться разбор всего списка.
    #[serde(other)]
    Unknown,
}

/// Одна строка манифеста. Лишние поля из JSON (`time`, `complianceLevel`) serde пропускает.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionKind,
    /// Ссылка на JSON этой версии.
    pub url: String,
    /// SHA1 того JSON — по нему проверяется, что файл скачался целым.
    pub sha1: String,
    /// Дата выхода в формате ISO 8601, например `2024-12-03T10:12:57+00:00`.
    pub release_time: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

/// Версии идут в том порядке, в каком их отдаёт Mojang: от новых к старым.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

/// Знает, откуда брать манифест и куда его кэшировать. Лежит в состоянии приложения.
pub struct VersionStore {
    client: reqwest::Client,
    manifest_file: PathBuf,
}

impl VersionStore {
    pub fn new(client: reqwest::Client, meta_dir: impl Into<PathBuf>) -> Self {
        Self {
            client,
            manifest_file: meta_dir.into().join(MANIFEST_FILE),
        }
    }

    /// Свежий манифест из сети; если сеть недоступна — последний сохранённый.
    pub async fn manifest(&self) -> Result<VersionManifest> {
        let fetched = fetch_text(&self.client, MANIFEST_URL).await;
        resolve_manifest(&self.manifest_file, fetched)
    }
}

async fn fetch_text(client: &reqwest::Client, url: &str) -> Result<String> {
    let response = client
        .get(url)
        .timeout(MANIFEST_TIMEOUT)
        .send()
        .await?
        // Без этого ответ «404» или «503» считался бы удачным, а его тело — манифестом.
        .error_for_status()?;
    Ok(response.text().await?)
}

/// Решает, какой манифест отдать: скачанный или из кэша.
///
/// Сеть сюда не заходит — результат скачивания приходит параметром, поэтому все варианты
/// («сеть есть», «сети нет», «пришла ерунда») проверяются обычными тестами.
fn resolve_manifest(cache_file: &Path, fetched: Result<String>) -> Result<VersionManifest> {
    let fresh = fetched.and_then(|text| Ok((parse_manifest(&text)?, text)));
    match fresh {
        Ok((manifest, text)) => {
            // Не смогли сохранить кэш — не повод прятать уже скачанный список.
            if let Err(err) = write_cache(cache_file, &text) {
                eprintln!("не удалось сохранить манифест версий: {err}");
            }
            Ok(manifest)
        }
        Err(err) => {
            let cached = fs::read_to_string(cache_file)
                .map_err(AppError::from)
                .and_then(|text| parse_manifest(&text));
            match cached {
                Ok(manifest) => {
                    eprintln!("манифест версий взят из кэша: {err}");
                    Ok(manifest)
                }
                // Кэша нет или он битый — пользователю важнее исходная причина (например, нет сети).
                Err(_) => Err(err),
            }
        }
    }
}

fn parse_manifest(text: &str) -> Result<VersionManifest> {
    let manifest: VersionManifest = serde_json::from_str(text)?;
    if manifest.versions.is_empty() {
        return Err(AppError::Invalid(
            "в манифесте версий нет ни одной версии".to_string(),
        ));
    }
    Ok(manifest)
}

/// Пишем во временный файл и переименовываем: если лаунчер убьют посреди записи,
/// старый кэш останется целым, а не обрезанным наполовину.
fn write_cache(cache_file: &Path, text: &str) -> Result<()> {
    if let Some(dir) = cache_file.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = cache_file.with_extension("json.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, cache_file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Урезанный настоящий манифест; `pending` — выдуманный тип, которого лаунчер не знает.
    const SAMPLE: &str = r#"{
        "latest": {"release": "1.21.4", "snapshot": "25w02a"},
        "versions": [
            {"id": "25w02a", "type": "snapshot",
             "url": "https://piston-meta.mojang.com/v1/packages/aaa/25w02a.json",
             "time": "2025-01-08T13:50:12+00:00", "releaseTime": "2025-01-08T13:42:18+00:00",
             "sha1": "aaa", "complianceLevel": 1},
            {"id": "1.21.4", "type": "release",
             "url": "https://piston-meta.mojang.com/v1/packages/bbb/1.21.4.json",
             "time": "2024-12-03T10:24:48+00:00", "releaseTime": "2024-12-03T10:12:57+00:00",
             "sha1": "bbb", "complianceLevel": 1},
            {"id": "future", "type": "pending",
             "url": "https://piston-meta.mojang.com/v1/packages/ccc/future.json",
             "time": "2024-01-01T00:00:00+00:00", "releaseTime": "2024-01-01T00:00:00+00:00",
             "sha1": "ccc", "complianceLevel": 1},
            {"id": "b1.7.3", "type": "old_beta",
             "url": "https://piston-meta.mojang.com/v1/packages/ddd/b1.7.3.json",
             "time": "2011-07-07T22:00:00+00:00", "releaseTime": "2011-07-07T22:00:00+00:00",
             "sha1": "ddd", "complianceLevel": 0}
        ]
    }"#;

    fn no_network() -> Result<String> {
        Err(AppError::Invalid("нет сети".to_string()))
    }

    fn cache_file(dir: &tempfile::TempDir) -> PathBuf {
        // Папки `meta` ещё нет — заодно проверяется, что она создаётся сама.
        dir.path().join("meta").join(MANIFEST_FILE)
    }

    #[test]
    fn parses_the_manifest() {
        let manifest = parse_manifest(SAMPLE).unwrap();

        assert_eq!(manifest.latest.release, "1.21.4");
        assert_eq!(manifest.latest.snapshot, "25w02a");
        let kinds: Vec<_> = manifest.versions.iter().map(|v| v.kind).collect();
        assert_eq!(
            kinds,
            [
                VersionKind::Snapshot,
                VersionKind::Release,
                VersionKind::Unknown,
                VersionKind::OldBeta
            ]
        );
        assert_eq!(manifest.versions[1].sha1, "bbb");
        assert_eq!(
            manifest.versions[1].release_time,
            "2024-12-03T10:12:57+00:00"
        );
    }

    #[test]
    fn fresh_manifest_is_saved_to_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = cache_file(&dir);

        let manifest = resolve_manifest(&cache, Ok(SAMPLE.to_string())).unwrap();

        assert_eq!(manifest.versions.len(), 4);
        assert_eq!(fs::read_to_string(&cache).unwrap(), SAMPLE);
        assert!(!cache.with_extension("json.tmp").exists());
    }

    #[test]
    fn without_network_the_cache_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let cache = cache_file(&dir);
        resolve_manifest(&cache, Ok(SAMPLE.to_string())).unwrap();

        let manifest = resolve_manifest(&cache, no_network()).unwrap();

        assert_eq!(manifest.latest.release, "1.21.4");
    }

    #[test]
    fn without_network_and_cache_the_network_error_is_returned() {
        let dir = tempfile::tempdir().unwrap();

        let err = resolve_manifest(&cache_file(&dir), no_network()).unwrap_err();

        assert_eq!(err.to_string(), "нет сети");
    }

    /// Вместо манифеста может прийти что угодно — например, страница входа в гостиничный Wi-Fi.
    #[test]
    fn garbage_from_the_network_does_not_replace_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = cache_file(&dir);
        resolve_manifest(&cache, Ok(SAMPLE.to_string())).unwrap();

        for garbage in [
            "<html>войдите в сеть</html>",
            r#"{"latest":{"release":"x","snapshot":"y"},"versions":[]}"#,
        ] {
            let manifest = resolve_manifest(&cache, Ok(garbage.to_string())).unwrap();
            assert_eq!(manifest.versions.len(), 4);
            assert_eq!(fs::read_to_string(&cache).unwrap(), SAMPLE);
        }
    }

    /// Ходит в настоящую сеть, поэтому обычный `cargo test` его пропускает.
    /// Запуск: `cargo test -- --ignored`.
    #[test]
    #[ignore = "нужна сеть"]
    fn real_manifest_is_downloaded_and_parsed() {
        let dir = tempfile::tempdir().unwrap();
        let store = VersionStore::new(crate::net::client().unwrap(), dir.path());

        // В пустой папке кэша нет, так что удачный результат — это именно ответ сети.
        let manifest = tauri::async_runtime::block_on(store.manifest()).unwrap();

        let latest = &manifest.latest.release;
        assert!(manifest.versions.iter().any(|v| &v.id == latest));
        assert!(
            manifest
                .versions
                .iter()
                .all(|v| v.url.starts_with("https://"))
        );
        assert!(dir.path().join(MANIFEST_FILE).is_file());
        println!(
            "версий: {}, последний релиз: {latest}",
            manifest.versions.len()
        );
    }

    #[test]
    fn version_json_matches_the_frontend_types() {
        let manifest = parse_manifest(SAMPLE).unwrap();
        assert_eq!(
            serde_json::to_string(&manifest.versions[3]).unwrap(),
            concat!(
                r#"{"id":"b1.7.3","type":"old_beta","#,
                r#""url":"https://piston-meta.mojang.com/v1/packages/ddd/b1.7.3.json","#,
                r#""sha1":"ddd","releaseTime":"2011-07-07T22:00:00+00:00"}"#
            )
        );
        assert_eq!(
            serde_json::to_string(&manifest.latest).unwrap(),
            r#"{"release":"1.21.4","snapshot":"25w02a"}"#
        );
    }
}
