//! Версии игры: манифест piston-meta, скачивание client.jar, библиотек, ассетов и natives.
//!
//! Манифест — список всех версий Minecraft, который публикует Mojang. У каждой версии в нём
//! есть ссылка на её собственный JSON и SHA1 этого JSON. Манифест кэшируется на диск:
//! без сети лаунчер покажет последний удачно скачанный список.
//!
//! [`VersionStore::prepare`] докачивает файлы выбранной версии: её JSON, `client.jar`
//! библиотеки под текущую ОС и ассеты. Распаковка natives старых версий — отдельный шаг.
//!
//! Всё скачанное общее для инстансов: десять инстансов на одной версии не хранят десять
//! копий игры.

mod meta;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::download::{self, FileDownload};
use crate::error::{AppError, Result};
use meta::{AssetIndex, Os, VersionMeta, safe_relative_path};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Отсюда качаются ассеты: `<адрес>/<первые две буквы хеша>/<хеш>`.
const ASSETS_URL: &str = "https://resources.download.minecraft.net";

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

/// Что происходит во время [`VersionStore::prepare`] — чтобы показать это пользователю.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrepareEvent {
    /// Проверка закончилась, начинается скачивание недостающего.
    Downloading { files: usize, bytes: u64 },
    /// Скачан ещё один файл.
    Progress { done: usize, total: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prepared {
    /// Сколько файлов нужно версии всего.
    pub total: usize,
    /// Сколько из них пришлось скачать в этот раз.
    pub downloaded: usize,
}

/// Знает, откуда брать версии и где они лежат на диске. Лежит в состоянии приложения.
pub struct VersionStore {
    client: reqwest::Client,
    manifest_url: String,
    manifest_file: PathBuf,
    /// JSON отдельных версий: `<data>/meta/versions/<id>.json`.
    version_meta_dir: PathBuf,
    /// Библиотеки: `<data>/libraries/<путь из JSON>`.
    libraries_dir: PathBuf,
    /// `client.jar`: `<data>/versions/<id>/<id>.jar`.
    versions_dir: PathBuf,
    /// Ассеты: `<data>/assets/indexes/<id>.json` и `<data>/assets/objects/<ab>/<хеш>`.
    assets_dir: PathBuf,
    assets_url: String,
    /// Два скачивания сразу (двойной клик по «Играть») писали бы в одни и те же файлы.
    /// Замок пропускает их по очереди; второе увидит, что всё уже на месте.
    prepare_lock: tokio::sync::Mutex<()>,
}

impl VersionStore {
    pub fn new(client: reqwest::Client, data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let meta_dir = data_dir.join("meta");
        Self {
            client,
            manifest_url: MANIFEST_URL.to_string(),
            manifest_file: meta_dir.join(MANIFEST_FILE),
            version_meta_dir: meta_dir.join("versions"),
            libraries_dir: data_dir.join("libraries"),
            versions_dir: data_dir.join("versions"),
            assets_dir: data_dir.join("assets"),
            assets_url: ASSETS_URL.to_string(),
            prepare_lock: tokio::sync::Mutex::new(()),
        }
    }

    /// Свежий манифест из сети; если сеть недоступна — последний сохранённый.
    pub async fn manifest(&self) -> Result<VersionManifest> {
        let fetched = fetch_text(&self.client, &self.manifest_url).await;
        resolve_manifest(&self.manifest_file, fetched)
    }

    /// Докачивает всё, чего версии `id` не хватает на диске. Целые файлы не трогает,
    /// поэтому второй запуск той же версии проходит без скачивания (и без сети вообще).
    pub async fn prepare(
        &self,
        id: &str,
        on_event: impl Fn(PrepareEvent) + Sync,
    ) -> Result<Prepared> {
        let _one_at_a_time = self.prepare_lock.lock().await;

        let manifest = self.manifest().await?;
        let entry = manifest
            .versions
            .iter()
            .find(|version| version.id == id)
            .ok_or_else(|| AppError::VersionNotFound(id.to_string()))?;
        // id станет именем папки и файла — убеждаемся, что это обычное имя.
        let id_path = safe_relative_path(id)?;

        // 1. JSON версии. Его SHA1 записан в манифесте.
        let meta_file = FileDownload {
            url: entry.url.clone(),
            sha1: entry.sha1.clone(),
            size: 0,
            dest: self
                .version_meta_dir
                .join(safe_relative_path(&format!("{id}.json"))?),
        };
        if !meta_file.is_ready() {
            download::download(&self.client, &meta_file).await?;
        }
        let meta: VersionMeta = serde_json::from_str(&fs::read_to_string(&meta_file.dest)?)?;

        // 2. Список файлов: сама игра и библиотеки под эту ОС.
        let mut files = vec![FileDownload {
            url: meta.downloads.client.url.clone(),
            sha1: meta.downloads.client.sha1.clone(),
            size: meta.downloads.client.size,
            dest: self
                .versions_dir
                .join(&id_path)
                .join(safe_relative_path(&format!("{id}.jar"))?),
        }];
        files.extend(meta.library_downloads(&Os::current(), &self.libraries_dir)?);

        // 3. Ассеты: сначала их индекс, по нему — список файлов.
        let mut assets = Vec::new();
        if let Some(index_ref) = &meta.asset_index {
            let index_file = FileDownload {
                url: index_ref.url.clone(),
                sha1: index_ref.sha1.clone(),
                size: 0,
                dest: self
                    .assets_dir
                    .join("indexes")
                    .join(safe_relative_path(&format!("{}.json", index_ref.id))?),
            };
            if !index_file.is_ready() {
                download::download(&self.client, &index_file).await?;
            }
            let index: AssetIndex = serde_json::from_str(&fs::read_to_string(&index_file.dest)?)?;
            assets = index.downloads(&self.assets_url, &self.assets_dir.join("objects"))?;
        }
        let total = files.len() + assets.len();

        // 4. Качаем только то, чего нет или что повреждено. Игру и библиотеки сверяем по SHA1,
        //    ассеты — по размеру (см. `has_expected_size`).
        let mut missing: Vec<FileDownload> =
            files.into_iter().filter(|file| !file.is_ready()).collect();
        missing.extend(assets.into_iter().filter(|file| !file.has_expected_size()));
        if !missing.is_empty() {
            on_event(PrepareEvent::Downloading {
                files: missing.len(),
                bytes: missing.iter().map(|file| file.size).sum(),
            });
            download::download_all(&self.client, &missing, |done, total| {
                on_event(PrepareEvent::Progress { done, total })
            })
            .await?;
        }

        Ok(Prepared {
            total,
            downloaded: missing.len(),
        })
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
        assert!(cache_file(&dir).is_file());
        println!(
            "версий: {}, последний релиз: {latest}",
            manifest.versions.len()
        );
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    /// Качает с серверов Mojang настоящую версию целиком, с ассетами (несколько сотен МБ).
    /// 1.16.5 — потому что у неё natives ещё в старом формате. Запуск: `cargo test -- --ignored`.
    #[test]
    #[ignore = "нужна сеть, качает несколько сотен МБ"]
    fn real_version_is_downloaded() {
        let dir = tempfile::tempdir().unwrap();
        let store = VersionStore::new(crate::net::client().unwrap(), dir.path());
        let id = "1.16.5";

        let first = run(store.prepare(id, |_| {})).unwrap();
        let second = run(store.prepare(id, |_| {})).unwrap();

        println!("{id}: файлов {}, скачано {}", first.total, first.downloaded);
        assert!(first.total > 1000);
        assert_eq!(first.downloaded, first.total);
        assert_eq!((second.total, second.downloaded), (first.total, 0));
        let jar = dir
            .path()
            .join("versions")
            .join(id)
            .join(format!("{id}.jar"));
        assert!(jar.is_file());
        assert!(
            dir.path()
                .join("assets")
                .join("indexes")
                .join("1.16.json")
                .is_file()
        );
    }

    /// Весь путь `prepare` без интернета: манифест, JSON версии, client.jar, библиотеки
    /// и ассеты отдаёт локальный тестовый сервер.
    #[test]
    fn prepare_downloads_what_is_missing_and_only_once() {
        use std::collections::HashMap;
        use std::sync::Mutex;

        use crate::download::test_server::{serve, sha1_hex};

        let os = Os::current();
        let other_os = if os.name == "linux" {
            "windows"
        } else {
            "linux"
        };
        let client_jar = b"client jar".to_vec();
        let lib = b"library".to_vec();
        let native = b"native library".to_vec();
        let sound = b"sound".to_vec();
        let lang = b"language".to_vec();
        let (sound_hash, lang_hash) = (sha1_hex(&sound), sha1_hex(&lang));
        // Два имени на один и тот же файл — скачаться он должен один раз.
        let asset_index = format!(
            r#"{{"objects": {{
                "sounds/a.ogg": {{"hash": "{sound_hash}", "size": {}}},
                "sounds/same.ogg": {{"hash": "{sound_hash}", "size": {}}},
                "lang/ru_ru.json": {{"hash": "{lang_hash}", "size": {}}}
            }}}}"#,
            sound.len(),
            sound.len(),
            lang.len(),
        );

        // Серверов три, по цепочке: адрес сервера известен только после его старта,
        // а JSON версии ссылается на файлы, манифест — на JSON версии.
        let files = serve(HashMap::from([
            ("/client.jar".to_string(), client_jar.clone()),
            ("/lib.jar".to_string(), lib.clone()),
            ("/native.jar".to_string(), native.clone()),
            ("/index.json".to_string(), asset_index.clone().into_bytes()),
            (
                format!("/assets/{}/{sound_hash}", &sound_hash[..2]),
                sound.clone(),
            ),
            (
                format!("/assets/{}/{lang_hash}", &lang_hash[..2]),
                lang.clone(),
            ),
        ]));
        let base = &files.base;
        let version_json = format!(
            r#"{{
                "assetIndex": {{"id": "5", "sha1": "{}", "url": "{base}/index.json"}},
                "downloads": {{"client": {{"sha1": "{}", "size": {}, "url": "{base}/client.jar"}}}},
                "libraries": [
                    {{"name": "a:lib:1", "downloads": {{"artifact":
                        {{"path": "a/lib/1/lib-1.jar", "sha1": "{}", "size": {}, "url": "{base}/lib.jar"}}}}}},
                    {{"name": "a:native:1", "rules": [{{"action": "allow", "os": {{"name": "{}"}}}}],
                      "downloads": {{"artifact":
                        {{"path": "a/native/1/native-1.jar", "sha1": "{}", "size": {}, "url": "{base}/native.jar"}}}}}},
                    {{"name": "a:foreign:1", "rules": [{{"action": "allow", "os": {{"name": "{other_os}"}}}}],
                      "downloads": {{"artifact":
                        {{"path": "a/foreign/1/foreign-1.jar", "sha1": "00", "size": 1, "url": "{base}/foreign.jar"}}}}}}
                ]
            }}"#,
            sha1_hex(asset_index.as_bytes()),
            sha1_hex(&client_jar),
            client_jar.len(),
            sha1_hex(&lib),
            lib.len(),
            os.name,
            sha1_hex(&native),
            native.len(),
        );
        let meta = serve(HashMap::from([(
            "/1.0.json".to_string(),
            version_json.clone().into_bytes(),
        )]));
        let manifest_json = format!(
            r#"{{"latest": {{"release": "1.0", "snapshot": "1.0"}}, "versions": [
                {{"id": "1.0", "type": "release", "url": "{}/1.0.json", "sha1": "{}",
                  "releaseTime": "2024-01-01T00:00:00+00:00"}}]}}"#,
            meta.base,
            sha1_hex(version_json.as_bytes()),
        );
        let manifest = serve(HashMap::from([(
            "/manifest.json".to_string(),
            manifest_json.into_bytes(),
        )]));

        let dir = tempfile::tempdir().unwrap();
        let mut store = VersionStore::new(crate::net::test_client(), dir.path());
        store.manifest_url = format!("{}/manifest.json", manifest.base);
        store.assets_url = format!("{base}/assets");
        let events = Mutex::new(Vec::new());
        let libraries = dir.path().join("libraries").join("a");
        let lib_file = libraries.join("lib").join("1").join("lib-1.jar");
        let native_file = libraries.join("native").join("1").join("native-1.jar");
        let objects = dir.path().join("assets").join("objects");
        let sound_file = objects.join(&sound_hash[..2]).join(&sound_hash);

        let first = run(store.prepare("1.0", |event| events.lock().unwrap().push(event))).unwrap();

        // client.jar + общая библиотека + библиотека для этой ОС + два разных ассета;
        // библиотека для чужой ОС пропущена.
        assert_eq!((first.total, first.downloaded), (5, 5));
        let jar = dir.path().join("versions").join("1.0").join("1.0.jar");
        assert_eq!(fs::read(jar).unwrap(), client_jar);
        assert_eq!(fs::read(&lib_file).unwrap(), lib);
        assert_eq!(fs::read(&native_file).unwrap(), native);
        assert!(!libraries.join("foreign").exists());
        assert_eq!(fs::read(&sound_file).unwrap(), sound);
        assert!(objects.join(&lang_hash[..2]).join(&lang_hash).is_file());
        assert!(
            dir.path()
                .join("meta")
                .join("versions")
                .join("1.0.json")
                .is_file()
        );
        assert!(
            dir.path()
                .join("assets")
                .join("indexes")
                .join("5.json")
                .is_file()
        );
        let events = events.into_inner().unwrap();
        let bytes = (client_jar.len() + lib.len() + native.len() + sound.len() + lang.len()) as u64;
        assert_eq!(events[0], PrepareEvent::Downloading { files: 5, bytes });
        assert_eq!(events.len(), 6);
        // Пять файлов и индекс ассетов.
        assert_eq!(files.hits(), 6);

        // Второй раз всё на месте — к серверу с файлами не ходим вообще.
        let second = run(store.prepare("1.0", |_| {})).unwrap();
        assert_eq!((second.total, second.downloaded), (5, 0));
        assert_eq!((files.hits(), meta.hits()), (6, 1));

        // Испортили библиотеку и удалили ассет — докачиваются только они.
        fs::write(&lib_file, b"broken").unwrap();
        fs::remove_file(&sound_file).unwrap();
        let third = run(store.prepare("1.0", |_| {})).unwrap();
        assert_eq!((third.total, third.downloaded), (5, 2));
        assert_eq!(fs::read(&lib_file).unwrap(), lib);
        assert_eq!(fs::read(&sound_file).unwrap(), sound);

        let err = run(store.prepare("9.9", |_| {})).unwrap_err();
        assert!(matches!(err, AppError::VersionNotFound(_)), "{err}");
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
