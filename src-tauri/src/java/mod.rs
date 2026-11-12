//! Java для игры.
//!
//! Minecraft — программа на Java, и разным версиям игры нужны разные версии Java (8, 17, 21, 25…).
//! Чтобы не зависеть от того, что стоит в системе, лаунчер делает как официальный: качает
//! готовую сборку Java, которую Mojang публикует под каждую версию игры, в свою папку данных.
//! Системную Java он не трогает и ничего в систему не ставит.
//!
//! Если нужна своя Java (или Mojang не публикует сборку для этой системы) — путь к ней
//! задаётся в настройках инстанса, и тогда ничего не качается.
//!
//! Устроено так: общий список (`all.json`: система → сборка → ссылка на манифест) и манифест
//! сборки — перечень файлов, папок и ссылок с SHA1.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;

use crate::download::{Downloader, FileDownload, PrepareEvent};
use crate::error::{AppError, Result};
use crate::net;
use crate::versions::safe_relative_path;

const RUNTIMES_URL: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const RUNTIMES_FILE: &str = "all.json";
const RUNTIMES_TIMEOUT: Duration = Duration::from_secs(30);

/// `all.json`: система → имя сборки → варианты (берём первый; обычно он один).
type RuntimeIndex = HashMap<String, HashMap<String, Vec<RuntimeEntry>>>;

#[derive(Debug, Clone, Deserialize)]
struct RuntimeEntry {
    manifest: ManifestRef,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestRef {
    sha1: String,
    url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RuntimeManifest {
    /// Путь внутри папки Java (через `/`) → что там должно лежать.
    files: HashMap<String, RuntimeEntryKind>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeEntryKind {
    File {
        /// Файл надо пометить исполняемым (сам `java`, например). Имеет смысл на Linux/macOS.
        #[serde(default)]
        executable: bool,
        downloads: RuntimeDownloads,
    },
    Directory,
    /// Символическая ссылка. В сборках для Windows их нет.
    Link {
        target: String,
    },
    /// Тип, которого лаунчер не знает, — пропускаем, а не падаем.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
struct RuntimeDownloads {
    /// Файл как есть. Рядом бывает `lzma` (сжатый) — им не пользуемся, чтобы не тянуть распаковщик.
    raw: RawDownload,
}

#[derive(Debug, Clone, Deserialize)]
struct RawDownload {
    sha1: String,
    size: u64,
    url: String,
}

/// Готовая к работе Java в папке лаунчера.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRuntime {
    /// Чем запускать игру: на Windows это `javaw.exe` — он не открывает чёрное окно консоли.
    pub game_executable: PathBuf,
    /// Чем спрашивать версию (`java -version`): обычный `java`, его вывод можно прочитать.
    pub console_executable: PathBuf,
    pub total: usize,
    pub downloaded: usize,
}

/// Что удалось узнать у Java командой `-version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaInfo {
    /// Как сама Java себя называет: `21.0.7`, `1.8.0_202`.
    pub version: String,
    /// Главный номер: 21, 8.
    pub major: u32,
}

/// Знает, откуда брать сборки Java и где они лежат: `<data>/java/<имя сборки>/`.
pub struct JavaStore {
    downloader: Downloader,
    runtimes_url: String,
    java_dir: PathBuf,
}

impl JavaStore {
    pub fn new(downloader: Downloader, data_dir: impl Into<PathBuf>) -> Self {
        Self {
            downloader,
            runtimes_url: RUNTIMES_URL.to_string(),
            java_dir: data_dir.into().join("java"),
        }
    }

    /// Докачивает сборку Java `component` (имя берётся из JSON версии игры) и доводит её до
    /// рабочего состояния: папки, права на запуск, ссылки. Повторный вызов ничего не качает.
    pub async fn prepare(
        &self,
        component: &str,
        on_event: impl Fn(PrepareEvent) + Sync,
    ) -> Result<JavaRuntime> {
        let unavailable = || {
            AppError::Invalid(format!(
                "Mojang не публикует Java «{component}» для этой системы — \
                 укажи путь к своей Java в настройках инстанса"
            ))
        };
        let platform = platform_key().ok_or_else(unavailable)?;
        let meta_dir = self.java_dir.join("meta");

        // 1. Общий список сборок. Кэшируется, как манифест версий: без сети берётся прошлый.
        let fetched = net::fetch_text(
            self.downloader.client(),
            &self.runtimes_url,
            RUNTIMES_TIMEOUT,
        )
        .await;
        let index: RuntimeIndex =
            net::resolve_cached(&meta_dir.join(RUNTIMES_FILE), fetched, |text| {
                Ok(serde_json::from_str(text)?)
            })?;
        let entry = index
            .get(platform)
            .and_then(|components| components.get(component))
            .and_then(|variants| variants.first())
            .ok_or_else(unavailable)?;

        // 2. Манифест сборки: какие файлы в ней должны быть.
        let manifest_file = FileDownload {
            url: entry.manifest.url.clone(),
            sha1: entry.manifest.sha1.clone(),
            size: 0,
            dest: meta_dir.join(safe_relative_path(&format!("{component}.json"))?),
        };
        if !manifest_file.is_ready() {
            self.downloader.download(&manifest_file).await?;
        }
        let manifest: RuntimeManifest =
            serde_json::from_str(&fs::read_to_string(&manifest_file.dest)?)?;
        let home = self.java_dir.join(safe_relative_path(component)?);
        let plan = plan_runtime(&manifest, &home)?;

        // 3. Файлы. Рядом лежит отметка «установлена сборка с таким-то манифестом».
        //    Отметка совпала — хватает быстрой проверки по размеру. Не совпала (первая установка
        //    или Mojang обновил Java) — сверяем каждый файл по SHA1, чтобы не получить смесь
        //    старых и новых файлов.
        let marker = meta_dir.join(safe_relative_path(&format!("{component}.installed"))?);
        let up_to_date =
            fs::read_to_string(&marker).is_ok_and(|text| text.trim() == entry.manifest.sha1);
        let (strict, quick) = if up_to_date {
            (Vec::new(), plan.files)
        } else {
            (plan.files, Vec::new())
        };
        let prepared = self.downloader.ensure_all(strict, quick, on_event).await?;

        // 4. То, чего в виде файлов не скачать: пустые папки, права на запуск, ссылки.
        for dir in &plan.dirs {
            fs::create_dir_all(dir)?;
        }
        for file in &plan.executables {
            make_executable(file)?;
        }
        for (link, target) in &plan.links {
            make_link(link, target)?;
        }
        fs::write(&marker, &entry.manifest.sha1)?;

        let bin = home.join("bin");
        Ok(JavaRuntime {
            game_executable: bin.join(if cfg!(windows) { "javaw.exe" } else { "java" }),
            console_executable: bin.join(if cfg!(windows) { "java.exe" } else { "java" }),
            total: prepared.total,
            downloaded: prepared.downloaded,
        })
    }
}

/// Как Mojang называет нашу систему в `all.json`. `None` — сборок для неё нет
/// (например, Linux на ARM).
fn platform_key() -> Option<&'static str> {
    let key = if cfg!(target_os = "windows") {
        if cfg!(target_arch = "x86_64") {
            "windows-x64"
        } else if cfg!(target_arch = "x86") {
            "windows-x86"
        } else if cfg!(target_arch = "aarch64") {
            "windows-arm64"
        } else {
            return None;
        }
    } else if cfg!(target_os = "macos") {
        // У macOS другая раскладка папок внутри сборки; дойдём до неё вместе с поддержкой macOS.
        return None;
    } else if cfg!(target_arch = "x86_64") {
        "linux"
    } else if cfg!(target_arch = "x86") {
        "linux-i386"
    } else {
        return None;
    };
    Some(key)
}

#[derive(Debug, Default)]
struct RuntimePlan {
    files: Vec<FileDownload>,
    dirs: Vec<PathBuf>,
    executables: Vec<PathBuf>,
    /// (где создать ссылку, на что она указывает — как записано в манифесте).
    links: Vec<(PathBuf, String)>,
}

/// Раскладывает манифест сборки на «скачать», «создать папку», «сделать исполняемым» и
/// «создать ссылку». Все пути проверяются: ничто не должно выйти за пределы папки `home`.
fn plan_runtime(manifest: &RuntimeManifest, home: &Path) -> Result<RuntimePlan> {
    let mut plan = RuntimePlan::default();
    for (path, entry) in &manifest.files {
        let relative = safe_relative_path(path)?;
        let dest = home.join(&relative);
        match entry {
            RuntimeEntryKind::File {
                executable,
                downloads,
            } => {
                if *executable {
                    plan.executables.push(dest.clone());
                }
                plan.files.push(FileDownload {
                    url: downloads.raw.url.clone(),
                    sha1: downloads.raw.sha1.clone(),
                    size: downloads.raw.size,
                    dest,
                });
            }
            RuntimeEntryKind::Directory => plan.dirs.push(dest),
            RuntimeEntryKind::Link { target } => {
                if !link_stays_inside(&relative, target) {
                    return Err(AppError::Invalid(format!(
                        "ссылка «{path}» в сборке Java указывает наружу: «{target}»"
                    )));
                }
                plan.links.push((dest, target.clone()));
            }
            RuntimeEntryKind::Unknown => {}
        }
    }
    // У HashMap случайный порядок обхода; сортируем, чтобы список был одинаковым от запуска к запуску.
    plan.files.sort_by(|a, b| a.dest.cmp(&b.dest));
    Ok(plan)
}

/// Ссылка `link` (путь внутри сборки) с целью `target` (относительно папки ссылки, бывает с `..`)
/// не выводит за пределы сборки. Считаем «глубину»: каждый `..` поднимает на уровень,
/// каждое имя опускает; уйти выше корня сборки нельзя.
fn link_stays_inside(link: &Path, target: &str) -> bool {
    let mut depth = link.components().count().saturating_sub(1);
    if target.is_empty() {
        return false;
    }
    for part in Path::new(target).components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return false,
            },
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

/// На Linux и macOS у файла есть отметка «можно запускать»; скачанный файл её не имеет.
#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(permissions.mode() | 0o755);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

/// На Windows запускаемость определяется расширением (`.exe`), отметок нет.
#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn make_link(link: &Path, target: &str) -> Result<()> {
    if fs::read_link(link).is_ok_and(|existing| existing == Path::new(target)) {
        return Ok(());
    }
    if let Some(dir) = link.parent() {
        fs::create_dir_all(dir)?;
    }
    // Могла остаться ссылка на что-то другое от прошлой версии сборки.
    let _ = fs::remove_file(link);
    std::os::unix::fs::symlink(target, link)?;
    Ok(())
}

/// В сборках для Windows ссылок нет. Если появятся — кладём копию файла: создание
/// символических ссылок на Windows требует особых прав.
#[cfg(not(unix))]
fn make_link(link: &Path, target: &str) -> Result<()> {
    if let Some(dir) = link.parent() {
        fs::create_dir_all(dir)?;
        fs::copy(dir.join(target), link)?;
    }
    Ok(())
}

/// Спрашивает у Java её версию (`java -version`). Заодно это проверка, что файл вообще
/// запускается на этой системе.
pub fn probe(executable: &Path) -> Result<JavaInfo> {
    let mut command = Command::new(executable);
    command.arg("-version");
    hide_console(&mut command);
    let output = command.output().map_err(|err| {
        AppError::Invalid(format!(
            "не удалось запустить Java ({}): {err}",
            executable.display()
        ))
    })?;
    // Версию Java печатает в stderr, но на всякий случай смотрим оба потока.
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_java_version(&text).ok_or_else(|| {
        AppError::Invalid(format!(
            "{} не похожа на Java: непонятный ответ на -version",
            executable.display()
        ))
    })
}

/// На Windows запуск консольной программы из оконной на миг открывает чёрное окно — прячем его.
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

/// Достаёт версию из строки вида `openjdk version "21.0.7" 2025-04-15`.
/// У Java 8 и старше номер записан как `1.8.0_202` — главный номер там второй.
fn parse_java_version(output: &str) -> Option<JavaInfo> {
    let line = output.lines().find(|line| line.contains("version"))?;
    let version = line.split('"').nth(1)?;
    let mut numbers = version.split(['.', '_', '-', '+']);
    let first: u32 = numbers.next()?.parse().ok()?;
    let major = if first == 1 {
        numbers.next()?.parse().ok()?
    } else {
        first
    };
    Some(JavaInfo {
        version: version.to_string(),
        major,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::download::test_server::{serve, sha1_hex};
    use crate::net::test_client;

    fn run<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    #[test]
    fn java_version_is_parsed() {
        let cases = [
            (
                "openjdk version \"21.0.7\" 2025-04-15 LTS\nOpenJDK Runtime Environment",
                "21.0.7",
                21,
            ),
            (
                "java version \"1.8.0_202\"\nJava(TM) SE Runtime Environment",
                "1.8.0_202",
                8,
            ),
            ("openjdk version \"25\" 2025-09-16", "25", 25),
            (
                "Picked up _JAVA_OPTIONS: -Xmx1G\nopenjdk version \"17.0.15\" 2025-04-15",
                "17.0.15",
                17,
            ),
            (
                "openjdk version \"16.0.1-internal+9\"",
                "16.0.1-internal+9",
                16,
            ),
        ];
        for (output, version, major) in cases {
            let info = parse_java_version(output).unwrap();
            assert_eq!((info.version.as_str(), info.major), (version, major));
        }
        for garbage in [
            "",
            "bash: java: command not found",
            "version",
            "version \"abc\"",
        ] {
            assert_eq!(parse_java_version(garbage), None, "{garbage}");
        }
    }

    #[test]
    fn links_must_stay_inside_the_runtime() {
        let link = Path::new("legal").join("java.compiler").join("LICENSE");
        assert!(link_stays_inside(&link, "../java.base/LICENSE"));
        assert!(link_stays_inside(&link, "../../lib/x"));
        assert!(link_stays_inside(
            Path::new("lib/libjsig.so"),
            "server/../libjsig.so"
        ));
        assert!(!link_stays_inside(&link, "../../../outside"));
        assert!(!link_stays_inside(Path::new("java"), "../java"));
        assert!(!link_stays_inside(&link, "/etc/passwd"));
        assert!(!link_stays_inside(&link, ""));
    }

    #[test]
    fn manifest_with_unsafe_paths_is_rejected() {
        let escaping_file: RuntimeManifest = serde_json::from_str(
            r#"{"files": {"../evil": {"type": "file", "downloads":
                {"raw": {"sha1": "a", "size": 1, "url": "u"}}}}}"#,
        )
        .unwrap();
        assert!(plan_runtime(&escaping_file, Path::new("java")).is_err());

        let escaping_link: RuntimeManifest =
            serde_json::from_str(r#"{"files": {"bin/x": {"type": "link", "target": "../../x"}}}"#)
                .unwrap();
        assert!(plan_runtime(&escaping_link, Path::new("java")).is_err());

        // Незнакомый тип записи не ломает разбор.
        let unknown: RuntimeManifest =
            serde_json::from_str(r#"{"files": {"x": {"type": "hologram"}}}"#).unwrap();
        assert!(
            plan_runtime(&unknown, Path::new("java"))
                .unwrap()
                .files
                .is_empty()
        );
    }

    /// Весь путь `prepare` без интернета. Вместо настоящей Java — скрипт, который отвечает
    /// на `-version`; так заодно проверяется, что файл стал исполняемым и `probe` его понимает.
    #[cfg(unix)]
    #[test]
    fn prepare_installs_a_working_runtime_once() {
        let Some(platform) = platform_key() else {
            return;
        };
        let fake_java = b"#!/bin/sh\necho 'openjdk version \"21.0.7\" 2025-04-15' >&2\n".to_vec();
        let lib = b"libjvm".to_vec();

        let files = serve(HashMap::from([
            ("/java".to_string(), fake_java.clone()),
            ("/libjvm.so".to_string(), lib.clone()),
        ]));
        let manifest = format!(
            r#"{{"files": {{
                "bin": {{"type": "directory"}},
                "empty/dir": {{"type": "directory"}},
                "bin/java": {{"type": "file", "executable": true, "downloads": {{
                    "lzma": {{"sha1": "00", "size": 1, "url": "{base}/java.lzma"}},
                    "raw": {{"sha1": "{}", "size": {}, "url": "{base}/java"}}}}}},
                "lib/libjvm.so": {{"type": "file", "executable": false, "downloads": {{
                    "raw": {{"sha1": "{}", "size": {}, "url": "{base}/libjvm.so"}}}}}},
                "lib/server/libjvm.so": {{"type": "link", "target": "../libjvm.so"}}
            }}}}"#,
            sha1_hex(&fake_java),
            fake_java.len(),
            sha1_hex(&lib),
            lib.len(),
            base = files.base,
        );
        let manifests = serve(HashMap::from([(
            "/manifest.json".to_string(),
            manifest.clone().into_bytes(),
        )]));
        let index = format!(
            r#"{{"{platform}": {{
                "java-runtime-test": [{{"manifest": {{"sha1": "{}", "size": 1,
                    "url": "{}/manifest.json"}}, "version": {{"name": "21.0.7"}}}}],
                "java-runtime-empty": []
            }}}}"#,
            sha1_hex(manifest.as_bytes()),
            manifests.base,
        );
        let indexes = serve(HashMap::from([(
            "/all.json".to_string(),
            index.into_bytes(),
        )]));

        let dir = tempfile::tempdir().unwrap();
        let mut store = JavaStore::new(Downloader::new(test_client()), dir.path());
        store.runtimes_url = format!("{}/all.json", indexes.base);
        let home = dir.path().join("java").join("java-runtime-test");

        let first = run(store.prepare("java-runtime-test", |_| {})).unwrap();

        assert_eq!((first.total, first.downloaded), (2, 2));
        assert_eq!(first.console_executable, home.join("bin").join("java"));
        assert!(home.join("empty").join("dir").is_dir());
        assert_eq!(fs::read(home.join("lib").join("libjvm.so")).unwrap(), lib);
        // Ссылка ведёт на настоящий файл.
        assert_eq!(
            fs::read(home.join("lib").join("server").join("libjvm.so")).unwrap(),
            lib
        );
        let info = probe(&first.console_executable).unwrap();
        assert_eq!((info.version.as_str(), info.major), ("21.0.7", 21));

        // Второй раз ничего не качается.
        let second = run(store.prepare("java-runtime-test", |_| {})).unwrap();
        assert_eq!((second.total, second.downloaded), (2, 0));
        assert_eq!((files.hits(), manifests.hits()), (2, 1));

        // Удалённый файл докачивается, и он снова исполняемый.
        fs::remove_file(&first.console_executable).unwrap();
        let third = run(store.prepare("java-runtime-test", |_| {})).unwrap();
        assert_eq!(third.downloaded, 1);
        assert!(probe(&third.console_executable).is_ok());

        // Сборки, которой у Mojang нет, — понятная ошибка с подсказкой.
        for missing in ["java-runtime-empty", "java-runtime-none"] {
            let err = run(store.prepare(missing, |_| {})).unwrap_err();
            assert!(err.to_string().contains("настройках инстанса"), "{err}");
        }
    }

    #[test]
    fn probe_of_a_missing_file_is_an_error() {
        let err = probe(Path::new("нет-такой-java")).unwrap_err();
        assert!(err.to_string().contains("не удалось запустить"), "{err}");
    }

    /// Качает настоящую Java 25 от Mojang (~115 МБ) и запускает её. `cargo test -- --ignored`.
    #[test]
    #[ignore = "нужна сеть, качает ~115 МБ"]
    fn real_runtime_is_downloaded_and_runs() {
        let dir = tempfile::tempdir().unwrap();
        let store = JavaStore::new(Downloader::new(crate::net::client().unwrap()), dir.path());

        let runtime = run(store.prepare("java-runtime-epsilon", |_| {})).unwrap();
        let info = probe(&runtime.console_executable).unwrap();

        println!("Java {} — файлов {}", info.version, runtime.total);
        assert_eq!(info.major, 25);
        assert_eq!(runtime.downloaded, runtime.total);
        let again = run(store.prepare("java-runtime-epsilon", |_| {})).unwrap();
        assert_eq!(again.downloaded, 0);
    }
}
