//! Какие файлы нужны версии игры и куда их класть: client.jar, библиотеки, нативные
//! библиотеки, ассеты, настройка логов. Здесь только расчёт — качает их `net`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::{AppError, Result};
use crate::net::{self, Download};
use crate::paths::{Dirs, safe_name, safe_relative};

use super::meta::{AssetIndex, Library, LibraryArtifact, VersionMeta};
use super::rules::Env;

const DEFAULT_LIBRARY_REPO: &str = "https://libraries.minecraft.net/";
const ASSET_HOST: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Default)]
pub struct GameFiles {
    pub downloads: Vec<Download>,
    /// Всё, что пойдёт в `-cp`: библиотеки по порядку и client.jar в конце.
    pub classpath: Vec<PathBuf>,
    /// Jar-ы с нативными библиотеками старого формата — их надо распаковать перед запуском.
    pub natives: Vec<NativeJar>,
    pub log_config: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeJar {
    pub path: PathBuf,
    /// Префиксы путей внутри jar, которые распаковывать не надо (обычно `META-INF/`).
    pub exclude: Vec<String>,
}

pub fn game_files(meta: &VersionMeta, env: &Env, dirs: &Dirs) -> Result<GameFiles> {
    let mut files = GameFiles::default();
    let mut on_classpath = HashSet::new();

    for library in &meta.libraries {
        if !env.allows(library.rules.as_deref()) {
            continue;
        }
        let coords = MavenCoords::parse(&library.name)?;

        if let Some(native) = native_artifact(library, &coords, env)? {
            let path = dirs.libraries().join(safe_relative(&native.relative)?);
            files.downloads.push(native.download(path.clone()));
            files.natives.push(NativeJar {
                path,
                exclude: library
                    .extract
                    .as_ref()
                    .map(|extract| extract.exclude.clone())
                    .unwrap_or_default(),
            });
        }

        if let Some(artifact) = main_artifact(library, &coords) {
            let path = dirs.libraries().join(safe_relative(&artifact.relative)?);
            // В некоторых версиях одна и та же библиотека указана дважды.
            if on_classpath.insert(path.clone()) {
                // Пустая ссылка — файл делает установщик ядра (Forge), качать его неоткуда.
                if !artifact.url.is_empty() {
                    files.downloads.push(artifact.download(path.clone()));
                }
                files.classpath.push(path);
            }
        }
    }

    let client = &meta.downloads.client;
    let client_jar = dirs.client_jar(&meta.id)?;
    files.downloads.push(Download {
        url: client.url.clone(),
        path: client_jar.clone(),
        sha1: Some(client.sha1.clone()),
        size: Some(client.size),
        executable: false,
    });
    files.classpath.push(client_jar);

    if let Some(logging) = meta
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
    {
        let path = dirs
            .assets()
            .join("log_configs")
            .join(safe_name(&logging.file.id)?);
        files.downloads.push(Download {
            url: logging.file.url.clone(),
            path: path.clone(),
            sha1: Some(logging.file.sha1.clone()),
            size: Some(logging.file.size),
            executable: false,
        });
        files.log_config = Some(path);
    }

    Ok(files)
}

/// Загрузки для списка библиотек без правил ОС и classpath — инструменты установщиков ядер
/// (NeoForge, Forge). Файлы с пустой ссылкой делает сам установщик — их не качаем.
pub fn library_downloads(libraries: &[Library], dirs: &Dirs) -> Result<Vec<Download>> {
    let mut downloads = Vec::new();
    for library in libraries {
        let coords = MavenCoords::parse(&library.name)?;
        if let Some(artifact) = main_artifact(library, &coords)
            && !artifact.url.is_empty()
        {
            let path = dirs.libraries().join(safe_relative(&artifact.relative)?);
            downloads.push(artifact.download(path));
        }
    }
    Ok(downloads)
}

/// Файл библиотеки: откуда качать и куда положить относительно папки библиотек.
struct Artifact {
    relative: String,
    url: String,
    sha1: Option<String>,
    size: Option<u64>,
}

impl Artifact {
    fn from_meta(artifact: &LibraryArtifact, fallback_path: String) -> Self {
        Self {
            relative: artifact.path.clone().unwrap_or(fallback_path),
            url: artifact.url.clone(),
            sha1: artifact.sha1.clone(),
            size: artifact.size,
        }
    }

    /// Для библиотек без блока `downloads`: путь и ссылка выводятся из Maven-координат.
    fn from_maven(library: &Library, coords: &MavenCoords) -> Self {
        let relative = coords.path();
        let url = match library.url.as_deref() {
            // Пустая ссылка, как и в `downloads`: файл кладёт установщик ядра (старый Forge).
            Some("") => String::new(),
            repo => format!(
                "{}/{relative}",
                repo.unwrap_or(DEFAULT_LIBRARY_REPO).trim_end_matches('/')
            ),
        };
        Self {
            url,
            relative,
            // Есть у библиотек ядер (Fabric) — тогда и они проверяются при загрузке.
            sha1: library.sha1.clone(),
            size: library.size,
        }
    }

    fn download(&self, path: PathBuf) -> Download {
        Download {
            url: self.url.clone(),
            path,
            sha1: self.sha1.clone(),
            size: self.size,
            executable: false,
        }
    }
}

fn main_artifact(library: &Library, coords: &MavenCoords) -> Option<Artifact> {
    match &library.downloads {
        Some(downloads) => downloads
            .artifact
            .as_ref()
            .map(|artifact| Artifact::from_meta(artifact, coords.path())),
        // Запись только с нативными библиотеками в classpath не идёт.
        None if library.natives.is_some() => None,
        None => Some(Artifact::from_maven(library, coords)),
    }
}

/// Старый формат (до 1.19): у библиотеки есть таблица «ОС → классификатор», а сами
/// нативные jar-ы лежат в `downloads.classifiers`.
fn native_artifact(library: &Library, coords: &MavenCoords, env: &Env) -> Result<Option<Artifact>> {
    let Some(template) = library
        .natives
        .as_ref()
        .and_then(|natives| natives.get(env.os.name()))
    else {
        return Ok(None);
    };
    let classifier = template.replace("${arch}", env.arch.bits());
    let coords = coords.with_classifier(&classifier);

    Ok(match &library.downloads {
        Some(downloads) => downloads
            .classifiers
            .as_ref()
            .and_then(|classifiers| classifiers.get(&classifier))
            .map(|artifact| Artifact::from_meta(artifact, coords.path())),
        None => Some(Artifact::from_maven(library, &coords)),
    })
}

/// `группа:артефакт:версия[:классификатор][@расширение]`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MavenCoords {
    group: String,
    artifact: String,
    version: String,
    classifier: Option<String>,
    extension: String,
}

impl MavenCoords {
    pub fn parse(name: &str) -> Result<Self> {
        let (name, extension) = name.split_once('@').unwrap_or((name, "jar"));
        let parts: Vec<&str> = name.split(':').collect();
        if !(3..=4).contains(&parts.len()) || parts.iter().any(|part| part.is_empty()) {
            return Err(AppError::Invalid(format!(
                "непонятное имя библиотеки: {name:?}"
            )));
        }
        Ok(Self {
            group: parts[0].to_string(),
            artifact: parts[1].to_string(),
            version: parts[2].to_string(),
            classifier: parts.get(3).map(|part| part.to_string()),
            extension: extension.to_string(),
        })
    }

    fn with_classifier(&self, classifier: &str) -> Self {
        Self {
            classifier: Some(classifier.to_string()),
            ..self.clone()
        }
    }

    /// Путь в Maven-репозитории, всегда через `/` (это часть ссылки, а не путь на диске).
    pub fn path(&self) -> String {
        let classifier = self
            .classifier
            .as_ref()
            .map(|classifier| format!("-{classifier}"))
            .unwrap_or_default();
        format!(
            "{}/{}/{}/{}-{}{}.{}",
            self.group.replace('.', "/"),
            self.artifact,
            self.version,
            self.artifact,
            self.version,
            classifier,
            self.extension
        )
    }
}

pub async fn asset_index(
    client: &reqwest::Client,
    dirs: &Dirs,
    meta: &VersionMeta,
) -> Result<AssetIndex> {
    let cache = dirs
        .assets()
        .join("indexes")
        .join(format!("{}.json", safe_name(&meta.asset_index.id)?));
    net::pinned_json(
        client,
        &meta.asset_index.url,
        &meta.asset_index.sha1,
        &cache,
    )
    .await
}

pub fn asset_downloads(index: &AssetIndex, dirs: &Dirs) -> Result<Vec<Download>> {
    index
        .objects
        .values()
        .map(|object| {
            // Сначала проверка хеша (она внутри `asset_object_path`), потом срез `[..2]`.
            let path = asset_object_path(dirs, &object.hash)?;
            Ok(Download {
                url: format!("{ASSET_HOST}/{}/{}", &object.hash[..2], object.hash),
                path,
                sha1: Some(object.hash.clone()),
                size: Some(object.size),
                executable: false,
            })
        })
        .collect()
}

fn asset_object_path(dirs: &Dirs, hash: &str) -> Result<PathBuf> {
    // Хеш становится частью пути и ссылки — пропускаем только настоящий SHA1.
    if hash.len() != 40 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(AppError::Invalid(format!("странный хеш ассета: {hash:?}")));
    }
    Ok(dirs.assets().join("objects").join(&hash[..2]).join(hash))
}

/// Старым версиям игры нужны ассеты под настоящими именами. Раскладывает их копиями и
/// возвращает папку для плейсхолдера `${game_assets}`. Новым версиям ничего не делает.
pub fn place_legacy_assets(
    index: &AssetIndex,
    index_id: &str,
    dirs: &Dirs,
    game_dir: &Path,
) -> Result<PathBuf> {
    let virtual_dir = dirs.assets().join("virtual").join(safe_name(index_id)?);
    let target = if index.map_to_resources {
        game_dir.join("resources")
    } else {
        virtual_dir
    };
    if !index.is_virtual && !index.map_to_resources {
        return Ok(target);
    }

    for (name, object) in &index.objects {
        let destination = target.join(safe_relative(name)?);
        let up_to_date = std::fs::metadata(&destination)
            .map(|metadata| metadata.len() == object.size)
            .unwrap_or(false);
        if up_to_date {
            continue;
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(asset_object_path(dirs, &object.hash)?, &destination)?;
    }
    Ok(target)
}

/// Распаковывает нативные библиотеки старого формата в `natives_dir`, начисто.
pub fn extract_natives(natives: &[NativeJar], natives_dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(natives_dir) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    std::fs::create_dir_all(natives_dir)?;

    for jar in natives {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&jar.path)?)?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name()?;
            if jar
                .exclude
                .iter()
                .any(|prefix| name.starts_with(prefix.as_str()))
            {
                continue;
            }
            // `enclosed_name` не даёт записи вида `../../что-то` вылезти из папки.
            let Some(relative) = entry.enclosed_name() else {
                continue;
            };
            let destination = natives_dir.join(relative);
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::io::copy(&mut entry, &mut std::fs::File::create(&destination)?)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::super::fixtures;
    use super::super::rules::tests::env;
    use super::super::rules::{Arch, Os};
    use super::*;

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn maven_coords_to_path() {
        let path = |name: &str| MavenCoords::parse(name).unwrap().path();
        assert_eq!(
            path("com.mojang:brigadier:1.0.18"),
            "com/mojang/brigadier/1.0.18/brigadier-1.0.18.jar"
        );
        assert_eq!(
            path("org.lwjgl:lwjgl:3.3.3:natives-linux"),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert_eq!(path("a.b:c:1@zip"), "a/b/c/1/c-1.zip");
        for bad in ["", "a:b", "a:b:c:d:e", "a::c"] {
            assert!(MavenCoords::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn modern_version_picks_libraries_for_each_os() {
        let meta = fixtures::modern();
        let dirs = Dirs::new("data");

        let linux = game_files(&meta, &env(Os::Linux, Arch::X86_64, "6.1"), &dirs).unwrap();
        assert_eq!(
            names(&linux.classpath),
            [
                "brigadier-1.0.18.jar",
                "lwjgl-3.3.3.jar",
                "lwjgl-3.3.3-natives-linux.jar",
                "1.21.4.jar"
            ]
        );
        // В новом формате нативные библиотеки игра достаёт из classpath сама.
        assert!(linux.natives.is_empty());
        assert_eq!(
            names(&[linux.log_config.clone().unwrap()]),
            ["client-1.12.xml"]
        );
        // Библиотеки + client.jar + настройка логов.
        assert_eq!(linux.downloads.len(), 5);
        assert!(
            linux
                .downloads
                .iter()
                .all(|download| download.sha1.is_some())
        );

        let windows = game_files(&meta, &env(Os::Windows, Arch::X86_64, "10.0"), &dirs).unwrap();
        assert_eq!(
            names(&windows.classpath),
            [
                "brigadier-1.0.18.jar",
                "lwjgl-3.3.3.jar",
                "lwjgl-3.3.3-natives-windows.jar",
                "1.21.4.jar"
            ]
        );

        let mac = game_files(&meta, &env(Os::Osx, Arch::Arm64, "14.0"), &dirs).unwrap();
        assert_eq!(
            names(&mac.classpath),
            [
                "brigadier-1.0.18.jar",
                "lwjgl-3.3.3.jar",
                "lwjgl-3.3.3-natives-macos-arm64.jar",
                "1.21.4.jar"
            ]
        );
    }

    #[test]
    fn legacy_version_separates_natives_from_classpath() {
        let meta = fixtures::legacy();
        let dirs = Dirs::new("data");

        let linux = game_files(&meta, &env(Os::Linux, Arch::X86_64, "6.1"), &dirs).unwrap();
        assert_eq!(
            names(&linux.classpath),
            ["launchwrapper-1.12.jar", "lwjgl-2.9.4.jar", "1.8.9.jar"]
        );
        assert_eq!(
            linux.natives,
            [NativeJar {
                path: dirs
                    .libraries()
                    .join("org")
                    .join("lwjgl")
                    .join("lwjgl-platform")
                    .join("2.9.4")
                    .join("lwjgl-platform-2.9.4-natives-linux.jar"),
                exclude: vec!["META-INF/".to_string()],
            }]
        );
        assert!(linux.log_config.is_none());

        // `${arch}` в имени классификатора раскрывается в разрядность.
        let win32 = game_files(&meta, &env(Os::Windows, Arch::X86, "10.0"), &dirs).unwrap();
        assert_eq!(
            names(&[win32.natives[0].path.clone()]),
            ["lwjgl-platform-2.9.4-natives-windows-32.jar"]
        );

        // Правило «всем, кроме macOS» убирает lwjgl 2.9.4 на маке целиком.
        let mac = game_files(&meta, &env(Os::Osx, Arch::X86_64, "10.15"), &dirs).unwrap();
        assert_eq!(
            names(&mac.classpath),
            ["launchwrapper-1.12.jar", "1.8.9.jar"]
        );
        assert!(mac.natives.is_empty());
    }

    #[test]
    fn library_without_downloads_uses_maven_layout() {
        let meta = fixtures::legacy();
        let dirs = Dirs::new("data");
        let files = game_files(&meta, &env(Os::Linux, Arch::X86_64, "6.1"), &dirs).unwrap();

        let wrapper = files
            .downloads
            .iter()
            .find(|download| download.url.contains("launchwrapper"))
            .unwrap();
        assert_eq!(
            wrapper.url,
            "https://libraries.minecraft.net/net/minecraft/launchwrapper/1.12/launchwrapper-1.12.jar"
        );
        assert_eq!(wrapper.sha1, None);
    }

    #[test]
    fn library_path_from_json_cannot_escape() {
        let mut meta = fixtures::modern();
        meta.libraries[0]
            .downloads
            .as_mut()
            .unwrap()
            .artifact
            .as_mut()
            .unwrap()
            .path = Some("../../../home/user/.bashrc".to_string());
        let dirs = Dirs::new("data");
        assert!(game_files(&meta, &env(Os::Linux, Arch::X86_64, "6.1"), &dirs).is_err());
    }

    fn index(json: &str) -> AssetIndex {
        serde_json::from_str(json).unwrap()
    }

    const HASH_A: &str = "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d";

    #[test]
    fn asset_downloads_use_hash_layout() {
        let dirs = Dirs::new("data");
        let index = index(&format!(
            r#"{{"objects": {{"minecraft/lang/ru_ru.json": {{"hash": "{HASH_A}", "size": 5}}}}}}"#
        ));
        let downloads = asset_downloads(&index, &dirs).unwrap();
        assert_eq!(downloads.len(), 1);
        assert_eq!(
            downloads[0].url,
            format!("https://resources.download.minecraft.net/aa/{HASH_A}")
        );
        assert_eq!(
            downloads[0].path,
            dirs.assets().join("objects").join("aa").join(HASH_A)
        );

        let evil = index_with_hash("../../../../etc/passwd/aaaaaaaaaaaaaaaaaaaaaaa");
        assert!(asset_downloads(&evil, &dirs).is_err());
    }

    fn index_with_hash(hash: &str) -> AssetIndex {
        index(&format!(
            r#"{{"objects": {{"x": {{"hash": "{hash}", "size": 1}}}}}}"#
        ))
    }

    #[test]
    fn legacy_assets_are_copied_under_real_names() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path());
        let object = asset_object_path(&dirs, HASH_A).unwrap();
        std::fs::create_dir_all(object.parent().unwrap()).unwrap();
        std::fs::write(&object, b"hello").unwrap();
        let game_dir = tmp.path().join("game");
        let objects =
            format!(r#""objects": {{"sound/step.ogg": {{"hash": "{HASH_A}", "size": 5}}}}"#);

        let modern = index(&format!("{{{objects}}}"));
        place_legacy_assets(&modern, "17", &dirs, &game_dir).unwrap();
        assert!(!dirs.assets().join("virtual").exists());

        let virtual_index = index(&format!(r#"{{{objects}, "virtual": true}}"#));
        let target = place_legacy_assets(&virtual_index, "legacy", &dirs, &game_dir).unwrap();
        assert_eq!(target, dirs.assets().join("virtual").join("legacy"));
        assert_eq!(
            std::fs::read(target.join("sound").join("step.ogg")).unwrap(),
            b"hello"
        );

        let resources = index(&format!(r#"{{{objects}, "map_to_resources": true}}"#));
        let target = place_legacy_assets(&resources, "pre-1.6", &dirs, &game_dir).unwrap();
        assert_eq!(target, game_dir.join("resources"));
        assert!(target.join("sound").join("step.ogg").is_file());

        let evil = index(&format!(
            r#"{{"objects": {{"../../escape.txt": {{"hash": "{HASH_A}", "size": 5}}}}, "virtual": true}}"#
        ));
        assert!(place_legacy_assets(&evil, "legacy", &dirs, &game_dir).is_err());
        assert!(!tmp.path().join("escape.txt").exists());
    }

    #[test]
    fn natives_are_extracted_without_excluded_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let jar_path = tmp.path().join("natives.jar");
        let mut jar = zip::ZipWriter::new(std::fs::File::create(&jar_path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("liblwjgl.so", &b"native code"[..]),
            ("META-INF/MANIFEST.MF", b"manifest"),
            ("sub/libopenal.so", b"more"),
        ] {
            jar.start_file(name, options).unwrap();
            jar.write_all(body).unwrap();
        }
        jar.finish().unwrap();

        let natives_dir = tmp.path().join("natives");
        std::fs::create_dir_all(&natives_dir).unwrap();
        std::fs::write(natives_dir.join("stale.so"), b"old").unwrap();

        let jars = [NativeJar {
            path: jar_path,
            exclude: vec!["META-INF/".to_string()],
        }];
        extract_natives(&jars, &natives_dir).unwrap();

        assert_eq!(
            std::fs::read(natives_dir.join("liblwjgl.so")).unwrap(),
            b"native code"
        );
        assert!(natives_dir.join("sub").join("libopenal.so").is_file());
        assert!(!natives_dir.join("META-INF").exists());
        assert!(!natives_dir.join("stale.so").exists(), "папка чистится");
    }
}
