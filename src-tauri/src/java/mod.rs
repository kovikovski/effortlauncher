//! Java для игры.
//!
//! Разным версиям Minecraft нужна разная Java (8, 17, 21…). Mojang для каждой версии игры
//! указывает имя своей сборки (`jre-legacy`, `java-runtime-delta`…) и раздаёт эти сборки
//! под все ОС. Лаунчер качает ровно её в `<data>/java/<component>/` — системная Java
//! не нужна, и ошибиться версией нельзя.
//!
//! Можно указать и свою Java (настройки → java): тогда эта не качается, а `probe` проверяет,
//! что по пути действительно Java.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::net::{self, Download, Progress};
use crate::paths::{Dirs, safe_name, safe_relative};
use crate::versions::meta::RemoteFile;
use crate::versions::rules::{Arch, Env, Os};

const ALL_RUNTIMES_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
/// Версиям без `javaVersion` в описании (совсем старым) подходит Java 8.
pub const LEGACY_COMPONENT: &str = "jre-legacy";
/// Файл-отметка: сборка скачана целиком, в нём её версия.
const READY_MARKER: &str = ".effortlauncher-ready";

/// платформа → имя сборки → варианты (берём первый).
type AllRuntimes = HashMap<String, HashMap<String, Vec<RuntimeEntry>>>;

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: RemoteFile,
    version: RuntimeVersion,
}

#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeFile>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeFile {
    File {
        downloads: FileDownloads,
        #[serde(default)]
        executable: bool,
    },
    Directory,
    Link {
        target: String,
    },
}

#[derive(Debug, Deserialize)]
struct FileDownloads {
    raw: RemoteFile,
}

/// Имя платформы в списке сборок Mojang.
pub fn platform_key(env: &Env) -> Result<&'static str> {
    match (env.os, env.arch) {
        (Os::Linux, Arch::X86_64) => Ok("linux"),
        (Os::Linux, Arch::X86) => Ok("linux-i386"),
        (Os::Windows, Arch::X86_64) => Ok("windows-x64"),
        (Os::Windows, Arch::X86) => Ok("windows-x86"),
        (Os::Windows, Arch::Arm64) => Ok("windows-arm64"),
        (Os::Osx, Arch::X86_64) => Ok("mac-os"),
        (Os::Osx, Arch::Arm64) => Ok("mac-os-arm64"),
        (Os::Linux, Arch::Arm64) => Err(AppError::Unsupported(
            "Mojang не выпускает Java для Linux на ARM".to_string(),
        )),
        (Os::Osx, Arch::X86) => Err(AppError::Unsupported("32-битный macOS".to_string())),
    }
}

/// Где внутри сборки лежит исполняемый файл Java.
pub fn java_executable(runtime_dir: &Path, os: Os) -> PathBuf {
    match os {
        Os::Linux => runtime_dir.join("bin").join("java"),
        // `javaw.exe` — та же Java, но без чёрного консольного окна.
        Os::Windows => runtime_dir.join("bin").join("javaw.exe"),
        Os::Osx => runtime_dir
            .join("jre.bundle")
            .join("Contents")
            .join("Home")
            .join("bin")
            .join("java"),
    }
}

/// Своя Java из настроек: что это за Java — строка версии из `java -version`
/// (`openjdk version "21.0.5" 2024-10-15`). Заодно проверка, что по пути вообще Java.
pub async fn probe(path: &Path) -> Result<String> {
    let mut command = tokio::process::Command::new(path);
    command
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Без чёрного окна консоли на Windows.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .map_err(|_| AppError::Invalid("Java не ответила за 10 секунд".to_string()))?
        .map_err(|err| AppError::Invalid(format!("{}: {err}", path.display())))?;
    let text = String::from_utf8_lossy(&output.stderr);
    match version_line(&text) {
        Some(line) if output.status.success() => Ok(line.to_string()),
        _ => Err(AppError::Invalid(format!(
            "{} — это не Java",
            path.display()
        ))),
    }
}

/// Строка с версией из вывода `java -version` (перед ней бывает «Picked up …»).
fn version_line(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| line.contains(" version \""))
}

/// На Windows `java.exe` открывает рядом с игрой окно консоли, а `javaw.exe` — нет.
/// Указали `java.exe` — берём `javaw.exe` из той же папки, если он там есть.
pub fn game_java(path: &Path) -> PathBuf {
    let is_console_java = path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("java.exe"));
    if cfg!(windows) && is_console_java {
        let javaw = path.with_file_name("javaw.exe");
        if javaw.is_file() {
            return javaw;
        }
    }
    path.to_path_buf()
}

/// Гарантирует, что сборка `component` лежит на диске, и возвращает путь к `java`.
pub async fn ensure(
    client: &reqwest::Client,
    dirs: &Dirs,
    env: &Env,
    component: &str,
    on_progress: impl FnMut(Progress),
) -> Result<PathBuf> {
    let runtime_dir = dirs.java().join(safe_name(component)?);
    let java = java_executable(&runtime_dir, env.os);
    let marker = runtime_dir.join(READY_MARKER);

    // Уже скачана целиком — в сеть не ходим: быстрый старт и игра без интернета.
    if tokio::fs::try_exists(&marker).await? && tokio::fs::try_exists(&java).await? {
        return Ok(java);
    }

    let platform = platform_key(env)?;
    let all: AllRuntimes = net::fresh_json(
        client,
        ALL_RUNTIMES_URL,
        &dirs.meta().join("java-runtimes.json"),
    )
    .await?;
    let entry = all
        .get(platform)
        .and_then(|components| components.get(component))
        .and_then(|variants| variants.first())
        .ok_or_else(|| {
            AppError::Unsupported(format!("у Mojang нет Java «{component}» для {platform}"))
        })?;

    let manifest: RuntimeManifest = net::pinned_json(
        client,
        &entry.manifest.url,
        &entry.manifest.sha1,
        &dirs
            .meta()
            .join("java")
            .join(format!("{component}-{platform}.json")),
    )
    .await?;

    let plan = plan(&manifest, &runtime_dir)?;
    for dir in &plan.directories {
        tokio::fs::create_dir_all(dir).await?;
    }
    net::download_all(client, plan.downloads, 16, on_progress).await?;
    make_links(&plan.links).await?;

    net::write_file(&marker, entry.version.name.as_bytes()).await?;
    Ok(java)
}

#[derive(Debug, Default)]
struct Plan {
    directories: Vec<PathBuf>,
    downloads: Vec<Download>,
    /// (где создать ссылку, на что она указывает)
    links: Vec<(PathBuf, PathBuf)>,
}

fn plan(manifest: &RuntimeManifest, runtime_dir: &Path) -> Result<Plan> {
    let mut plan = Plan::default();
    for (name, file) in &manifest.files {
        let relative = safe_relative(name)?;
        let path = runtime_dir.join(&relative);
        match file {
            RuntimeFile::Directory => plan.directories.push(path),
            RuntimeFile::File {
                downloads,
                executable,
            } => plan.downloads.push(Download {
                url: downloads.raw.url.clone(),
                path,
                sha1: Some(downloads.raw.sha1.clone()),
                size: Some(downloads.raw.size),
                executable: *executable,
            }),
            RuntimeFile::Link { target } => {
                // Ссылка, которая ведёт за пределы сборки, нам не нужна.
                if link_stays_inside(&relative, target) {
                    plan.links.push((path, PathBuf::from(target)));
                }
            }
        }
    }
    Ok(plan)
}

/// Проверяет по тексту пути, что `target`, отсчитанный от папки ссылки, не выходит
/// выше корня сборки.
fn link_stays_inside(link: &Path, target: &str) -> bool {
    let mut depth = link.components().count() as i64 - 1;
    for component in Path::new(target).components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => depth -= 1,
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return false,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

#[cfg(unix)]
async fn make_links(links: &[(PathBuf, PathBuf)]) -> Result<()> {
    for (path, target) in links {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        match tokio::fs::remove_file(path).await {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
        tokio::fs::symlink(target, path).await?;
    }
    Ok(())
}

// В сборках для Windows ссылок нет; если появятся — пропускаем: без прав администратора
// символические ссылки там всё равно не создать.
#[cfg(not(unix))]
async fn make_links(_links: &[(PathBuf, PathBuf)]) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::rules::tests::env;

    #[test]
    fn platform_keys() {
        let key = |os, arch| platform_key(&env(os, arch, "1")).ok();
        assert_eq!(key(Os::Linux, Arch::X86_64), Some("linux"));
        assert_eq!(key(Os::Windows, Arch::X86_64), Some("windows-x64"));
        assert_eq!(key(Os::Windows, Arch::X86), Some("windows-x86"));
        assert_eq!(key(Os::Windows, Arch::Arm64), Some("windows-arm64"));
        assert_eq!(key(Os::Osx, Arch::Arm64), Some("mac-os-arm64"));
        assert_eq!(key(Os::Linux, Arch::Arm64), None);
    }

    #[test]
    fn java_executable_per_os() {
        let dir = Path::new("java").join("java-runtime-delta");
        assert_eq!(
            java_executable(&dir, Os::Linux),
            dir.join("bin").join("java")
        );
        assert_eq!(
            java_executable(&dir, Os::Windows),
            dir.join("bin").join("javaw.exe")
        );
        assert!(java_executable(&dir, Os::Osx).starts_with(dir.join("jre.bundle")));
    }

    fn manifest(json: &str) -> RuntimeManifest {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn plan_sorts_entries_by_kind() {
        let manifest = manifest(
            r#"{"files": {
                "bin": {"type": "directory"},
                "bin/java": {"type": "file", "executable": true, "downloads": {
                    "lzma": {"sha1": "x", "size": 1, "url": "https://example.invalid/lzma"},
                    "raw": {"sha1": "abc", "size": 12345, "url": "https://example.invalid/java"}}},
                "lib/modules": {"type": "file", "executable": false, "downloads": {
                    "raw": {"sha1": "def", "size": 99, "url": "https://example.invalid/modules"}}},
                "legal/java.sql/LICENSE": {"type": "link", "target": "../java.base/LICENSE"},
                "legal/evil": {"type": "link", "target": "../../../etc/passwd"},
                "abs": {"type": "link", "target": "/etc/passwd"}
            }}"#,
        );
        let root = Path::new("rt");
        let mut plan = plan(&manifest, root).unwrap();
        plan.downloads.sort_by(|a, b| a.path.cmp(&b.path));

        assert_eq!(plan.directories, [root.join("bin")]);
        assert_eq!(plan.downloads.len(), 2);
        let java = &plan.downloads[0];
        assert_eq!(java.path, root.join("bin").join("java"));
        assert_eq!(java.url, "https://example.invalid/java");
        assert_eq!(java.size, Some(12345));
        assert!(java.executable);
        assert!(!plan.downloads[1].executable);
        assert_eq!(
            plan.links,
            [(
                root.join("legal").join("java.sql").join("LICENSE"),
                PathBuf::from("../java.base/LICENSE")
            )]
        );
    }

    #[test]
    fn plan_rejects_paths_outside_runtime() {
        let manifest = manifest(r#"{"files": {"../../outside": {"type": "directory"}}}"#);
        assert!(plan(&manifest, Path::new("rt")).is_err());
    }

    #[test]
    fn link_escape_check() {
        let link = Path::new("legal").join("java.sql").join("LICENSE");
        assert!(link_stays_inside(&link, "../java.base/LICENSE"));
        assert!(link_stays_inside(&link, "../../bin/java"));
        assert!(!link_stays_inside(&link, "../../../outside"));
        assert!(!link_stays_inside(&link, "/etc/passwd"));
        assert!(link_stays_inside(Path::new("a"), "b"));
        assert!(!link_stays_inside(Path::new("a"), "../b"));
    }

    #[test]
    fn java_version_line_is_found() {
        let openjdk = "openjdk version \"21.0.5\" 2024-10-15\nOpenJDK Runtime Environment (build 21.0.5+11)\n";
        assert_eq!(
            version_line(openjdk),
            Some("openjdk version \"21.0.5\" 2024-10-15")
        );
        let picked = "Picked up _JAVA_OPTIONS: -Xmx1g\njava version \"1.8.0_51\"\n";
        assert_eq!(version_line(picked), Some("java version \"1.8.0_51\""));
        assert_eq!(version_line("bash: java: command not found"), None);
    }

    #[tokio::test]
    async fn missing_java_is_reported() {
        let err = probe(Path::new("/нет/такой/java")).await.unwrap_err();
        assert!(matches!(err, AppError::Invalid(_)), "{err:?}");
    }
}
