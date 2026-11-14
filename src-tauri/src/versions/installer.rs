//! Ядра с установщиком — NeoForge и Forge (1.13+). В отличие от Fabric, им мало скачать
//! библиотеки: установщик на компьютере игрока готовит саму игру — разрезает client.jar,
//! переименовывает классы по маппингам и накладывает свой бинарный патч. Эти шаги
//! («процессоры») — Java-программы, описанные в `install_profile.json` внутри установщика;
//! лаунчер выполняет их сам, той же Java, что и игру. Один раз — дальше стоит отметка.
//!
//! Внутри установщика (обычный jar):
//! - `version.json` — профиль запуска, как у Fabric (главный класс, библиотеки, аргументы);
//! - `install_profile.json` — инструменты (библиотеки с SHA-1), данные для подстановки и
//!   процессоры для клиента и сервера (нам — только клиентские);
//! - `data/…` — файлы для процессоров (бинарный патч `client.lzma`);
//! - `maven/…` — библиотеки, которых нет в репозиториях (сам Forge для 1.12.2) — кладутся
//!   в папку библиотек как есть.
//!
//! У Forge для 1.7.10–1.12.2 (кроме поздних сборок) установщик ещё старее: `version.json`
//! нет, а в `install_profile.json` — `versionInfo` (главный класс, аргументы, библиотеки) и
//! `install` (где внутри установщика лежит jar Forge). Процессоров там нет — такой Forge
//! патчит игру сам при запуске.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Deserialize;

use super::files::{self, MavenCoords};
use super::loader::LoaderProfile;
use super::meta::Library;
use crate::error::{AppError, Result};
use crate::net::{self, Download};
use crate::paths::{Dirs, safe_relative};

/// Сколько инструментов установщика качать одновременно.
const PARALLEL_DOWNLOADS: usize = 8;

#[derive(Debug, Deserialize)]
struct InstallProfile {
    #[serde(default)]
    data: HashMap<String, Sided>,
    #[serde(default)]
    processors: Vec<Processor>,
    #[serde(default)]
    libraries: Vec<Library>,
}

/// Значение для клиента и для сервера — нам нужно клиентское.
#[derive(Debug, Deserialize)]
struct Sided {
    client: String,
}

#[derive(Debug, Deserialize)]
struct Processor {
    /// Нет — для обеих сторон.
    sides: Option<Vec<String>>,
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
    /// Файл → его SHA-1 после работы процессора (обе стороны — с подстановками).
    #[serde(default)]
    outputs: HashMap<String, String>,
}

impl Processor {
    fn for_client(&self) -> bool {
        self.sides
            .as_ref()
            .is_none_or(|sides| sides.iter().any(|side| side == "client"))
    }
}

/// Установщик ядра — в папке библиотек по его Maven-пути. SHA-1 — из `.jar.sha1` рядом в
/// репозитории. Нет сети, а файл уже есть — берём его: ядро уже ставилось.
pub async fn ensure(
    client: &reqwest::Client,
    dirs: &Dirs,
    repo: &str,
    name: &str,
) -> Result<PathBuf> {
    let relative = MavenCoords::parse(name)?.path();
    let path = dirs.libraries().join(safe_relative(&relative)?);
    let url = format!("{}/{relative}", repo.trim_end_matches('/'));
    let sha1 = match net::fetch_bytes(client, &format!("{url}.sha1")).await {
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .split_whitespace()
            .next()
            .map(str::to_ascii_lowercase),
        Err(err) if tokio::fs::try_exists(&path).await? => {
            eprintln!(
                "нет сети ({err}) — беру уже скачанный установщик {}",
                path.display()
            );
            return Ok(path);
        }
        Err(err) => return Err(err),
    };
    net::download_all(
        client,
        vec![Download {
            url,
            path: path.clone(),
            sha1,
            size: None,
            executable: false,
        }],
        1,
        |_| {},
    )
    .await?;
    Ok(path)
}

/// Профиль запуска ядра — `version.json` из установщика (у старого Forge — `versionInfo`).
pub fn profile(installer: &Path) -> Result<LoaderProfile> {
    match legacy(installer)? {
        Some(legacy) => Ok(legacy.into_profile()),
        None => Ok(serde_json::from_slice(&read_entry(
            installer,
            "version.json",
        )?)?),
    }
}

/// Установщик старого Forge (1.7.10–1.12.2): `install` + `versionInfo`.
#[derive(Debug, Deserialize)]
struct LegacyProfile {
    install: LegacyInstall,
    #[serde(rename = "versionInfo")]
    version_info: LegacyVersion,
}

#[derive(Debug, Deserialize)]
struct LegacyInstall {
    /// Maven-координаты самого Forge — где ему лежать в папке библиотек.
    path: String,
    /// Где jar Forge лежит внутри установщика.
    #[serde(rename = "filePath")]
    file_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyVersion {
    main_class: String,
    minecraft_arguments: Option<String>,
    libraries: Vec<LegacyLibrary>,
}

#[derive(Debug, Deserialize)]
struct LegacyLibrary {
    name: String,
    /// База Maven-репозитория; нет — библиотека с серверов Mojang.
    url: Option<String>,
    /// Допустимые SHA-1 (бывает несколько — под разные упаковки).
    #[serde(default)]
    checksums: Vec<String>,
    /// `false` — нужна только серверу.
    clientreq: Option<bool>,
}

impl LegacyProfile {
    fn into_profile(self) -> LoaderProfile {
        let forge = self.install.path;
        let libraries = self
            .version_info
            .libraries
            .into_iter()
            .filter(|library| library.clientreq != Some(false))
            .map(|library| {
                // Jar самого Forge берётся из установщика: качать его неоткуда (в репозитории
                // он лежит под другим именем, «-universal»).
                let url = if library.name == forge {
                    Some(String::new())
                } else {
                    library.url
                };
                // Одну сумму проверяем; несколько вариантов — не знаем, какой придёт.
                let sha1 = match library.checksums.as_slice() {
                    [single] => Some(single.clone()),
                    _ => None,
                };
                serde_json::from_value::<Library>(serde_json::json!({
                    "name": library.name,
                    "url": url,
                    "sha1": sha1,
                }))
                .expect("библиотека из name/url/sha1 всегда собирается")
            })
            .collect();
        LoaderProfile {
            main_class: self.version_info.main_class,
            libraries,
            arguments: None,
            minecraft_arguments: self.version_info.minecraft_arguments,
        }
    }
}

/// Старый формат установщика? Тогда его профиль.
fn legacy(installer: &Path) -> Result<Option<LegacyProfile>> {
    let profile: serde_json::Value =
        serde_json::from_slice(&read_entry(installer, "install_profile.json")?)?;
    if profile.get("install").is_none() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_value(profile)?))
}

/// Готовит игру для ядра: качает инструменты и выполняет клиентские процессоры. Уже
/// сделано (стоит отметка) — сразу выходит. `on_step(шаг, всего)` — для интерфейса.
pub async fn install(
    client: &reqwest::Client,
    dirs: &Dirs,
    installer: &Path,
    java: &Path,
    minecraft_jar: &Path,
    mc_version: &str,
    on_step: impl Fn(usize, usize),
) -> Result<()> {
    let marker = installer.with_extension("installed");
    if tokio::fs::try_exists(&marker).await? {
        return Ok(());
    }

    // Старый Forge: достаточно положить jar Forge из установщика на его место.
    if let Some(legacy) = legacy(installer)? {
        let target = library_path(dirs, &legacy.install.path)?;
        let bytes = read_entry(installer, &legacy.install.file_path)?;
        crate::settings::write_atomically(&target, &bytes)?;
        crate::settings::write_atomically(&marker, b"ok")?;
        return Ok(());
    }

    let profile: InstallProfile =
        serde_json::from_slice(&read_entry(installer, "install_profile.json")?)?;
    extract_maven(installer, dirs)?;

    let tools = files::library_downloads(&profile.libraries, dirs)?;
    net::download_all(client, tools, PARALLEL_DOWNLOADS, |_| {}).await?;

    // Рабочая папка для файлов, которые процессоры берут прямо из установщика.
    let work = installer.with_extension("work");
    let mut data = HashMap::new();
    for (key, value) in &profile.data {
        data.insert(
            key.clone(),
            resolve_data(&value.client, dirs, installer, &work)?,
        );
    }
    data.insert("SIDE".to_string(), "client".to_string());
    data.insert("MINECRAFT_JAR".to_string(), text(minecraft_jar));
    data.insert("MINECRAFT_VERSION".to_string(), mc_version.to_string());
    data.insert("ROOT".to_string(), text(dirs.root()));
    data.insert("INSTALLER".to_string(), text(installer));
    data.insert("LIBRARY_DIR".to_string(), text(&dirs.libraries()));

    let steps: Vec<&Processor> = profile
        .processors
        .iter()
        .filter(|processor| processor.for_client())
        .collect();
    for (index, processor) in steps.iter().enumerate() {
        on_step(index + 1, steps.len());
        run(processor, dirs, java, &data).await?;
    }

    crate::settings::write_atomically(&marker, b"ok")?;
    let _ = tokio::fs::remove_dir_all(&work).await;
    Ok(())
}

/// Один процессор: Java-программа из jar с его classpath. Если у процессора записаны
/// выходные файлы и они уже такие, как надо, — не запускаем.
async fn run(
    processor: &Processor,
    dirs: &Dirs,
    java: &Path,
    data: &HashMap<String, String>,
) -> Result<()> {
    let outputs = processor
        .outputs
        .iter()
        .map(|(file, sha1)| Ok((substitute(file, data, dirs)?, substitute(sha1, data, dirs)?)))
        .collect::<Result<Vec<_>>>()?;
    if !outputs.is_empty() && outputs_match(&outputs).await {
        return Ok(());
    }

    let jar = library_path(dirs, &processor.jar)?;
    let main_class = main_class(&jar)?;
    let mut classpath = vec![jar];
    for entry in &processor.classpath {
        classpath.push(library_path(dirs, entry)?);
    }
    let separator = if cfg!(windows) { ";" } else { ":" };
    let classpath = classpath
        .iter()
        .map(|path| text(path))
        .collect::<Vec<_>>()
        .join(separator);
    let args = processor
        .args
        .iter()
        .map(|arg| substitute(arg, data, dirs))
        .collect::<Result<Vec<_>>>()?;

    let mut command = tokio::process::Command::new(java);
    command
        .arg("-cp")
        .arg(&classpath)
        .arg(&main_class)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = command
        .output()
        .await
        .map_err(|err| AppError::Launch(format!("установка ядра: {main_class}: {err}")))?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        let log = if log.trim().is_empty() {
            String::from_utf8_lossy(&output.stdout)
        } else {
            log
        };
        let tail: Vec<&str> = log.lines().rev().take(6).collect();
        return Err(AppError::Launch(format!(
            "установка ядра: шаг {main_class} завершился с ошибкой: {}",
            tail.into_iter().rev().collect::<Vec<_>>().join(" / ")
        )));
    }
    if !outputs.is_empty() && !outputs_match(&outputs).await {
        return Err(AppError::Launch(format!(
            "установка ядра: шаг {main_class} дал не те файлы (не сошлась SHA-1)"
        )));
    }
    Ok(())
}

async fn outputs_match(outputs: &[(String, String)]) -> bool {
    for (file, expected) in outputs {
        match net::file_sha1(Path::new(file)).await {
            Ok(actual) if actual.eq_ignore_ascii_case(expected) => {}
            _ => return false,
        }
    }
    true
}

/// Значение из `data`: `[maven]` — путь в папке библиотек, `'текст'` — как есть,
/// `/путь` — файл из установщика (извлекается в рабочую папку).
fn resolve_data(value: &str, dirs: &Dirs, installer: &Path, work: &Path) -> Result<String> {
    if let Some(name) = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return Ok(text(&library_path(dirs, name)?));
    }
    if let Some(literal) = value
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return Ok(literal.to_string());
    }
    if let Some(inner) = value.strip_prefix('/') {
        let target = work.join(safe_relative(inner)?);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, read_entry(installer, inner)?)?;
        return Ok(text(&target));
    }
    Ok(value.to_string())
}

/// Аргумент процессора: `{КЛЮЧ}` — из данных, `[maven]` — путь библиотеки, иначе как есть
/// (с подстановкой `{КЛЮЧ}` внутри строки, если такие есть).
fn substitute(arg: &str, data: &HashMap<String, String>, dirs: &Dirs) -> Result<String> {
    if let Some(name) = arg
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return Ok(text(&library_path(dirs, name)?));
    }
    if let Some(key) = arg
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
    {
        return data
            .get(key)
            .cloned()
            .ok_or_else(|| AppError::Launch(format!("установка ядра: нет данных {key}")));
    }
    let mut result = arg.to_string();
    for (key, value) in data {
        result = result.replace(&format!("{{{key}}}"), value);
    }
    Ok(result)
}

fn library_path(dirs: &Dirs, name: &str) -> Result<PathBuf> {
    Ok(dirs
        .libraries()
        .join(safe_relative(&MavenCoords::parse(name)?.path())?))
}

/// Главный класс jar-а — строка `Main-Class:` из `META-INF/MANIFEST.MF`.
fn main_class(jar: &Path) -> Result<String> {
    let manifest = read_entry(jar, "META-INF/MANIFEST.MF")?;
    String::from_utf8_lossy(&manifest)
        .lines()
        .find_map(|line| line.strip_prefix("Main-Class:"))
        .map(|class| class.trim().to_string())
        .ok_or_else(|| AppError::Launch(format!("у {} нет Main-Class", jar.display())))
}

/// Библиотеки из папки `maven/` установщика — в папку библиотек (то, чего там ещё нет).
fn extract_maven(installer: &Path, dirs: &Dirs) -> Result<()> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(installer)?)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = entry.name()?.strip_prefix("maven/").map(str::to_string) else {
            continue;
        };
        if entry.is_dir() || relative.is_empty() {
            continue;
        }
        let target = dirs.libraries().join(safe_relative(&relative)?);
        if target.is_file() {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        crate::settings::write_atomically(&target, &bytes)?;
    }
    Ok(())
}

fn read_entry(jar: &Path, name: &str) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    let mut entry = archive.by_name(name)?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> (tempfile::TempDir, Dirs) {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        (tmp, dirs)
    }

    #[test]
    fn data_values_are_resolved() {
        let (tmp, dirs) = dirs();
        let installer = tmp.path().join("installer.jar");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&installer).unwrap());
            zip.start_file("data/client.lzma", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, b"patch").unwrap();
            zip.finish().unwrap();
        }
        let work = tmp.path().join("work");

        let mappings = resolve_data(
            "[net.neoforged:neoform:1.21.1-20240808.144430:mappings@txt]",
            &dirs,
            &installer,
            &work,
        )
        .unwrap();
        assert!(
            mappings.ends_with(
                &[
                    "net",
                    "neoforged",
                    "neoform",
                    "1.21.1-20240808.144430",
                    "neoform-1.21.1-20240808.144430-mappings.txt"
                ]
                .iter()
                .collect::<PathBuf>()
                .display()
                .to_string()
            )
        );
        assert_eq!(
            resolve_data("'1.21.1-20240808.144430'", &dirs, &installer, &work).unwrap(),
            "1.21.1-20240808.144430"
        );
        let patch = resolve_data("/data/client.lzma", &dirs, &installer, &work).unwrap();
        assert_eq!(std::fs::read(&patch).unwrap(), b"patch");
        assert!(resolve_data("/../escape", &dirs, &installer, &work).is_err());
    }

    #[test]
    fn processor_arguments_are_substituted() {
        let (_tmp, dirs) = dirs();
        let data: HashMap<String, String> = [
            ("SIDE".to_string(), "client".to_string()),
            ("MC_SLIM".to_string(), "/lib/slim.jar".to_string()),
        ]
        .into();
        assert_eq!(substitute("{SIDE}", &data, &dirs).unwrap(), "client");
        assert_eq!(substitute("--slim", &data, &dirs).unwrap(), "--slim");
        assert_eq!(
            substitute("x={MC_SLIM}", &data, &dirs).unwrap(),
            "x=/lib/slim.jar"
        );
        assert!(
            substitute("[net.neoforged:neoforge:21.1.77:client]", &data, &dirs)
                .unwrap()
                .ends_with("neoforge-21.1.77-client.jar")
        );
        assert!(substitute("{MISSING}", &data, &dirs).is_err());
    }

    #[test]
    fn server_only_processors_are_skipped() {
        let processor = |sides: Option<Vec<&str>>| Processor {
            sides: sides.map(|sides| sides.into_iter().map(str::to_string).collect()),
            jar: "a:b:1".to_string(),
            classpath: Vec::new(),
            args: Vec::new(),
            outputs: HashMap::new(),
        };
        assert!(processor(None).for_client());
        assert!(processor(Some(vec!["client"])).for_client());
        assert!(!processor(Some(vec!["server"])).for_client());
    }

    #[test]
    fn main_class_comes_from_the_manifest() {
        let (tmp, _dirs) = dirs();
        let jar = tmp.path().join("tool.jar");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
            zip.start_file(
                "META-INF/MANIFEST.MF",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::Write::write_all(
                &mut zip,
                b"Manifest-Version: 1.0\r\nMain-Class: net.neoforged.binarypatcher.ConsoleTool\r\n",
            )
            .unwrap();
            zip.finish().unwrap();
        }
        assert_eq!(
            main_class(&jar).unwrap(),
            "net.neoforged.binarypatcher.ConsoleTool"
        );
    }

    /// Установщик-заглушка: zip с нужными файлами.
    fn installer_with(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn old_forge_installer_becomes_a_profile() {
        let (tmp, _dirs) = dirs();
        let installer = tmp.path().join("forge-installer.jar");
        let profile = br#"{
            "install": {"path": "net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9",
                        "filePath": "forge-1.8.9-11.15.1.2318-1.8.9-universal.jar"},
            "versionInfo": {
                "mainClass": "net.minecraft.launchwrapper.Launch",
                "minecraftArguments": "--username ${auth_player_name} --tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker",
                "libraries": [
                    {"name": "net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9", "url": "https://maven.minecraftforge.net/"},
                    {"name": "net.minecraft:launchwrapper:1.12", "serverreq": true},
                    {"name": "jline:jline:2.13", "url": "https://maven.minecraftforge.net/",
                     "checksums": ["2d9530d0a25daffaffda7c35037b046b627bb171"], "clientreq": false},
                    {"name": "com.typesafe:config:1.2.1", "url": "https://maven.minecraftforge.net/",
                     "checksums": ["f771f71fdae3df231bcd54d5ca2d57f0bf93f467"]}
                ]
            }
        }"#;
        installer_with(&installer, &[("install_profile.json", profile)]);
        let loaded = super::profile(&installer).unwrap();
        assert_eq!(loaded.main_class, "net.minecraft.launchwrapper.Launch");
        assert!(loaded.minecraft_arguments.unwrap().contains("FMLTweaker"));
        let names: Vec<&str> = loaded.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "net.minecraftforge:forge:1.8.9-11.15.1.2318-1.8.9",
                "net.minecraft:launchwrapper:1.12",
                "com.typesafe:config:1.2.1"
            ],
            "серверные библиотеки пропущены"
        );
        assert_eq!(
            loaded.libraries[0].url.as_deref(),
            Some(""),
            "Forge не качается"
        );
        assert_eq!(
            loaded.libraries[2].sha1.as_deref(),
            Some("f771f71fdae3df231bcd54d5ca2d57f0bf93f467")
        );
    }

    #[tokio::test]
    async fn old_forge_install_puts_the_universal_jar_in_place() {
        let (tmp, dirs) = dirs();
        let installer = tmp.path().join("forge-installer.jar");
        let profile = br#"{
            "install": {"path": "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10",
                        "filePath": "forge-universal.jar"},
            "versionInfo": {"mainClass": "net.minecraft.launchwrapper.Launch", "libraries": []}
        }"#;
        installer_with(
            &installer,
            &[
                ("install_profile.json", profile),
                ("forge-universal.jar", b"forge"),
            ],
        );
        let client = net::http_client().unwrap();
        install(
            &client,
            &dirs,
            &installer,
            Path::new("java"),
            Path::new("mc.jar"),
            "1.7.10",
            |_, _| panic!("у старого Forge процессоров нет"),
        )
        .await
        .unwrap();
        let forge =
            library_path(&dirs, "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10").unwrap();
        assert_eq!(std::fs::read(forge).unwrap(), b"forge");
    }

    #[test]
    fn maven_folder_of_the_installer_goes_to_libraries() {
        let (tmp, dirs) = dirs();
        let installer = tmp.path().join("installer.jar");
        installer_with(
            &installer,
            &[
                (
                    "maven/net/minecraftforge/forge/1.12.2-14.23.5.2860/forge-1.12.2-14.23.5.2860.jar",
                    b"forge",
                ),
                ("install_profile.json", b"{}"),
            ],
        );
        extract_maven(&installer, &dirs).unwrap();
        let forge = library_path(&dirs, "net.minecraftforge:forge:1.12.2-14.23.5.2860").unwrap();
        assert_eq!(std::fs::read(forge).unwrap(), b"forge");
    }
}
