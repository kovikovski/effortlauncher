//! JSON одной версии игры: что скачать, чтобы её запустить.
//!
//! Сейчас из него берутся `client.jar` и библиотеки. Аргументы запуска, ассеты и нужная
//! версия Java лежат там же — их разбор добавится в следующих шагах.
//!
//! Библиотеки бывают «для всех» и «только для такой-то ОС» — это задаётся правилами (`rules`).
//! Отдельная история — natives (библиотеки с машинным кодом, `.so`/`.dll`):
//! - в новых версиях это обычные библиотеки с правилом по ОС;
//! - в старых (до 1.19) у библиотеки есть поле `natives` («для linux бери вариант natives-linux»)
//!   и сами варианты лежат в `downloads.classifiers`.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::download::FileDownload;
use crate::error::{AppError, Result};

/// Лишние поля JSON serde пропускает — описываем только то, чем уже пользуемся.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionMeta {
    pub downloads: MetaDownloads,
    pub libraries: Vec<Library>,
    /// Где лежит индекс ассетов этой версии.
    #[serde(rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    /// Какая Java нужна версии. У совсем старых JSON поля могло не быть — тогда Java 8.
    #[serde(rename = "javaVersion", default)]
    pub java_version: JavaVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    /// Имя сборки Java у Mojang: `jre-legacy` (Java 8), `java-runtime-gamma` (17) и т.д.
    pub component: String,
    pub major_version: u32,
}

impl Default for JavaVersion {
    fn default() -> Self {
        Self {
            component: "jre-legacy".to_string(),
            major_version: 8,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    /// Имя индекса, например `17` или `1.16`. Несколько версий игры могут делить один индекс.
    pub id: String,
    pub sha1: String,
    pub url: String,
}

/// Индекс ассетов: «имя файла, каким его видит игра → хеш и размер».
///
/// Ассеты — звуки, музыка, языки, часть текстур. Их тысячи, и лежат они не по именам,
/// а по хешу содержимого: `objects/ab/ab12…`. Поэтому одинаковые файлы разных версий
/// хранятся один раз, а имя файла само говорит, каким должно быть его содержимое.
#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetIndex {
    /// Файлы ассетов: откуда качать (`base_url/ab/ab12…`) и куда класть (`objects_dir/ab/ab12…`).
    pub fn downloads(&self, base_url: &str, objects_dir: &Path) -> Result<Vec<FileDownload>> {
        let mut files = Vec::new();
        // Разные имена часто указывают на один и тот же файл.
        let mut seen = HashSet::new();
        for (name, object) in &self.objects {
            let hash = object.hash.as_str();
            // Хеш становится частью пути и адреса — пропускаем только настоящий SHA1.
            if hash.len() != 40 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(AppError::Invalid(format!(
                    "у ассета {name} недопустимый хеш «{hash}»"
                )));
            }
            if !seen.insert(hash) {
                continue;
            }
            let prefix = &hash[..2];
            files.push(FileDownload {
                url: format!("{base_url}/{prefix}/{hash}"),
                sha1: hash.to_string(),
                size: object.size,
                dest: objects_dir.join(prefix).join(hash),
            });
        }
        // У HashMap случайный порядок обхода; сортируем, чтобы список был одинаковым от запуска к запуску.
        files.sort_by(|a, b| a.dest.cmp(&b.dest));
        Ok(files)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MetaDownloads {
    pub client: RemoteFile,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteFile {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    /// Имя в стиле Maven: `org.lwjgl:lwjgl:3.3.3`.
    pub name: String,
    #[serde(default)]
    pub downloads: LibraryDownloads,
    /// Пусто — библиотека нужна на всех ОС.
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Старый формат natives: ОС → ключ в `downloads.classifiers`.
    #[serde(default)]
    pub natives: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LibraryDownloads {
    /// Сам jar. Его может не быть, если библиотека состоит из одних natives.
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: HashMap<String, Artifact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    /// Путь внутри папки библиотек, всегда через `/`.
    pub path: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    /// Нет условия по ОС — правило подходит всем.
    pub os: Option<OsRule>,
    /// Условия вида «только в демо-режиме». Встречаются в аргументах запуска, не в библиотеках.
    #[serde(default)]
    pub features: HashMap<String, bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    pub version: Option<String>,
}

/// Система, под которую подбираются файлы, — в тех словах, какими её называет Mojang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Os {
    /// `linux`, `windows` или `osx`.
    pub name: &'static str,
    /// `x86`, `x86_64` или `arm64`.
    pub arch: &'static str,
    /// `32` или `64` — подставляется вместо `${arch}` в старых natives.
    pub bits: &'static str,
}

impl Os {
    /// Система, под которую собран лаунчер. `cfg!` вычисляется при компиляции, но проверяются
    /// все ветки сразу — код под Windows не сломается незаметно, пока собираем на Linux.
    pub fn current() -> Self {
        let name = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "x86") {
            "x86"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let bits = if cfg!(target_pointer_width = "32") {
            "32"
        } else {
            "64"
        };
        Self { name, arch, bits }
    }
}

impl Rule {
    fn matches(&self, os: &Os) -> bool {
        // Особых режимов (демо, своё разрешение окна) пока нет: правило, которому
        // такой режим нужен, не срабатывает.
        if self.features.values().any(|&wanted| wanted) {
            return false;
        }
        let Some(rule) = &self.os else { return true };
        // Условие по версии ОС (регулярка вроде `^10\.`) пока не проверяется и считается
        // несработавшим. В библиотеках оно есть только у древних версий для macOS 10.5;
        // понадобится на шаге с аргументами запуска (см. PLAN.md).
        rule.version.is_none()
            && rule.name.as_deref().is_none_or(|name| name == os.name)
            && rule.arch.as_deref().is_none_or(|arch| arch == os.arch)
    }
}

/// Правила читаются сверху вниз, решает последнее подошедшее. Если правила есть,
/// но ни одно не подошло, — нельзя. Если правил нет вовсе — можно.
pub fn rules_allow(rules: &[Rule], os: &Os) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule.matches(os) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

impl VersionMeta {
    /// Библиотеки, нужные на системе `os`, с путями внутри `libraries_dir`.
    pub fn library_downloads(&self, os: &Os, libraries_dir: &Path) -> Result<Vec<FileDownload>> {
        let mut files = Vec::new();
        // Одна и та же библиотека бывает записана дважды — второй раз качать незачем.
        let mut seen = HashSet::new();

        for library in &self.libraries {
            if !rules_allow(&library.rules, os) {
                continue;
            }

            let mut artifacts: Vec<&Artifact> = library.downloads.artifact.iter().collect();
            if let Some(template) = library.natives.get(os.name) {
                let classifier = template.replace("${arch}", os.bits);
                match library.downloads.classifiers.get(&classifier) {
                    Some(artifact) => artifacts.push(artifact),
                    None => eprintln!("у {} нет варианта {classifier}", library.name),
                }
            }

            for artifact in artifacts {
                let relative = safe_relative_path(&artifact.path).map_err(|_| {
                    AppError::Invalid(format!(
                        "у библиотеки {} недопустимый путь «{}»",
                        library.name, artifact.path
                    ))
                })?;
                let dest = libraries_dir.join(relative);
                if seen.insert(dest.clone()) {
                    files.push(FileDownload {
                        url: artifact.url.clone(),
                        sha1: artifact.sha1.clone(),
                        size: artifact.size,
                        dest,
                    });
                }
            }
        }
        Ok(files)
    }
}

/// Превращает путь из чужого JSON в относительный путь, который точно не выведет
/// за пределы нашей папки: без `..`, без корня, без буквы диска.
///
/// Без этой проверки подправленный JSON с путём `../../что-то` заставил бы лаунчер
/// записать файл куда угодно. Заодно `/` из JSON превращается в разделитель текущей ОС.
pub fn safe_relative_path(raw: &str) -> Result<PathBuf> {
    let path = Path::new(raw);
    let is_safe = !raw.is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if !is_safe {
        return Err(AppError::Invalid(format!("недопустимый путь «{raw}»")));
    }
    Ok(path.components().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: Os = Os {
        name: "linux",
        arch: "x86_64",
        bits: "64",
    };
    const WINDOWS: Os = Os {
        name: "windows",
        arch: "x86_64",
        bits: "64",
    };
    const WINDOWS_32: Os = Os {
        name: "windows",
        arch: "x86",
        bits: "32",
    };
    const MAC: Os = Os {
        name: "osx",
        arch: "arm64",
        bits: "64",
    };

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn no_rules_means_allowed_everywhere() {
        assert!(rules_allow(&[], &LINUX));
        assert!(rules_allow(&[], &WINDOWS));
    }

    #[test]
    fn allow_for_one_os_excludes_the_others() {
        let only_mac = rules(r#"[{"action": "allow", "os": {"name": "osx"}}]"#);
        assert!(rules_allow(&only_mac, &MAC));
        assert!(!rules_allow(&only_mac, &LINUX));
        assert!(!rules_allow(&only_mac, &WINDOWS));
    }

    #[test]
    fn the_last_matching_rule_wins() {
        let not_mac =
            rules(r#"[{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]"#);
        assert!(rules_allow(&not_mac, &LINUX));
        assert!(rules_allow(&not_mac, &WINDOWS));
        assert!(!rules_allow(&not_mac, &MAC));
    }

    #[test]
    fn arch_is_checked_too() {
        let only_x86 = rules(r#"[{"action": "allow", "os": {"arch": "x86"}}]"#);
        assert!(rules_allow(&only_x86, &WINDOWS_32));
        assert!(!rules_allow(&only_x86, &WINDOWS));
    }

    #[test]
    fn version_and_feature_rules_do_not_match_yet() {
        let win10 =
            rules(r#"[{"action": "allow", "os": {"name": "windows", "version": "^10\\."}}]"#);
        assert!(!rules_allow(&win10, &WINDOWS));

        let demo = rules(r#"[{"action": "allow", "features": {"is_demo_user": true}}]"#);
        assert!(!rules_allow(&demo, &LINUX));
    }

    /// Обе формы natives сразу: новая (отдельная библиотека с правилом) и старая (`classifiers`).
    const META: &str = r#"{
        "downloads": {"client": {"sha1": "c0", "size": 100, "url": "https://example.test/client.jar"}},
        "libraries": [
            {"name": "common:lib:1",
             "downloads": {"artifact": {"path": "common/lib/1/lib-1.jar", "sha1": "a1", "size": 10,
                                        "url": "https://example.test/lib-1.jar"}}},
            {"name": "common:lib:1",
             "downloads": {"artifact": {"path": "common/lib/1/lib-1.jar", "sha1": "a1", "size": 10,
                                        "url": "https://example.test/lib-1.jar"}}},
            {"name": "new:natives:1:natives-linux",
             "rules": [{"action": "allow", "os": {"name": "linux"}}],
             "downloads": {"artifact": {"path": "new/natives-linux.jar", "sha1": "a2", "size": 20,
                                        "url": "https://example.test/natives-linux.jar"}}},
            {"name": "new:natives:1:natives-windows",
             "rules": [{"action": "allow", "os": {"name": "windows"}}],
             "downloads": {"artifact": {"path": "new/natives-windows.jar", "sha1": "a3", "size": 30,
                                        "url": "https://example.test/natives-windows.jar"}}},
            {"name": "old:lwjgl-platform:2",
             "rules": [{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}],
             "natives": {"linux": "natives-linux", "windows": "natives-windows-${arch}"},
             "downloads": {"classifiers": {
                 "natives-linux": {"path": "old/p-natives-linux.jar", "sha1": "a4", "size": 40,
                                   "url": "https://example.test/p-natives-linux.jar"},
                 "natives-windows-32": {"path": "old/p-natives-windows-32.jar", "sha1": "a5", "size": 50,
                                        "url": "https://example.test/p-natives-windows-32.jar"},
                 "natives-windows-64": {"path": "old/p-natives-windows-64.jar", "sha1": "a6", "size": 60,
                                        "url": "https://example.test/p-natives-windows-64.jar"}}}}
        ]
    }"#;

    fn library_names(os: &Os) -> Vec<String> {
        let meta: VersionMeta = serde_json::from_str(META).unwrap();
        let root = Path::new("libraries");
        meta.library_downloads(os, root)
            .unwrap()
            .into_iter()
            .map(|file| {
                assert!(file.dest.starts_with(root));
                file.dest.file_name().unwrap().to_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn libraries_are_picked_for_the_os() {
        assert_eq!(
            library_names(&LINUX),
            ["lib-1.jar", "natives-linux.jar", "p-natives-linux.jar"]
        );
        assert_eq!(
            library_names(&WINDOWS),
            [
                "lib-1.jar",
                "natives-windows.jar",
                "p-natives-windows-64.jar"
            ]
        );
        assert_eq!(
            library_names(&WINDOWS_32),
            [
                "lib-1.jar",
                "natives-windows.jar",
                "p-natives-windows-32.jar"
            ]
        );
        assert_eq!(library_names(&MAC), ["lib-1.jar"]);
    }

    #[test]
    fn library_path_uses_the_os_separator() {
        let meta: VersionMeta = serde_json::from_str(META).unwrap();
        let files = meta
            .library_downloads(&LINUX, Path::new("libraries"))
            .unwrap();
        assert_eq!(
            files[0].dest,
            Path::new("libraries")
                .join("common")
                .join("lib")
                .join("1")
                .join("lib-1.jar")
        );
        assert_eq!(files[0].sha1, "a1");
        assert_eq!(files[0].size, 10);
    }

    #[test]
    fn java_version_is_read_and_defaults_to_java_8() {
        let with_java: VersionMeta = serde_json::from_str(
            r#"{"downloads": {"client": {"sha1": "c0", "size": 1, "url": "u"}}, "libraries": [],
                "javaVersion": {"component": "java-runtime-epsilon", "majorVersion": 25}}"#,
        )
        .unwrap();
        assert_eq!(with_java.java_version.component, "java-runtime-epsilon");
        assert_eq!(with_java.java_version.major_version, 25);

        let meta: VersionMeta = serde_json::from_str(META).unwrap();
        assert_eq!(meta.java_version, JavaVersion::default());
        assert_eq!(meta.java_version.major_version, 8);
    }

    #[test]
    fn assets_are_stored_by_hash_and_deduplicated() {
        let one = "aa".repeat(20);
        let two = "bb".repeat(20);
        let index: AssetIndex = serde_json::from_str(&format!(
            r#"{{"objects": {{
                "minecraft/sounds/a.ogg": {{"hash": "{one}", "size": 5}},
                "minecraft/sounds/copy-of-a.ogg": {{"hash": "{one}", "size": 5}},
                "minecraft/lang/ru_ru.json": {{"hash": "{two}", "size": 7}}
            }}}}"#
        ))
        .unwrap();

        let files = index
            .downloads("https://example.test", Path::new("objects"))
            .unwrap();

        assert_eq!(files.len(), 2);
        assert_eq!(files[0].url, format!("https://example.test/aa/{one}"));
        assert_eq!(files[0].dest, Path::new("objects").join("aa").join(&one));
        assert_eq!((files[0].sha1.as_str(), files[0].size), (one.as_str(), 5));
        assert_eq!(files[1].dest, Path::new("objects").join("bb").join(&two));
    }

    #[test]
    fn asset_with_a_bad_hash_is_rejected() {
        for bad in ["../../evil", "abc", &"zz".repeat(20)] {
            let index: AssetIndex = serde_json::from_str(&format!(
                r#"{{"objects": {{"x": {{"hash": "{bad}", "size": 1}}}}}}"#
            ))
            .unwrap();
            assert!(index.downloads("u", Path::new("objects")).is_err(), "{bad}");
        }
    }

    #[test]
    fn paths_that_escape_the_folder_are_rejected() {
        for bad in ["", "../evil.jar", "a/../../evil.jar", "/etc/passwd"] {
            assert!(safe_relative_path(bad).is_err(), "{bad}");
        }
        assert!(safe_relative_path("a/b/c.jar").is_ok());

        let meta: VersionMeta = serde_json::from_str(
            r#"{"downloads": {"client": {"sha1": "c0", "size": 1, "url": "u"}},
                "libraries": [{"name": "evil:lib:1", "downloads": {"artifact":
                    {"path": "../../evil.jar", "sha1": "a", "size": 1, "url": "u"}}}]}"#,
        )
        .unwrap();
        let err = meta
            .library_downloads(&LINUX, Path::new("libraries"))
            .unwrap_err();
        assert!(err.to_string().contains("evil:lib:1"), "{err}");
    }
}
