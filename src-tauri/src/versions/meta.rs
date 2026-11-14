//! Описание одной версии игры — тот JSON, который Mojang отдаёт по ссылке из списка версий.
//!
//! В нём есть всё, что нужно для запуска: главный класс, список библиотек, ссылка на
//! client.jar и индекс ассетов, аргументы JVM и игры, нужная Java. Формат за годы менялся,
//! поэтому многие поля необязательные.

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionMeta {
    pub id: String,
    /// `release`, `snapshot`, `old_beta`, `old_alpha`.
    #[serde(rename = "type")]
    pub kind: String,
    pub main_class: String,
    pub asset_index: AssetIndexRef,
    pub downloads: MetaDownloads,
    pub libraries: Vec<Library>,
    /// Новый формат (1.13+): отдельные списки для JVM и для игры, с правилами.
    pub arguments: Option<Arguments>,
    /// Старый формат (до 1.13): одна строка с аргументами игры.
    pub minecraft_arguments: Option<String>,
    /// Нет у совсем старых версий — им подходит Java 8.
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub url: String,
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
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    /// Имя сборки Java у Mojang: `jre-legacy`, `java-runtime-gamma`, `java-runtime-delta`…
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingClient {
    /// Аргумент JVM с плейсхолдером: `-Dlog4j.configurationFile=${path}`.
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

/// Аргумент — либо просто строка, либо «значение, если подходят правила».
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn as_slice(&self) -> &[String] {
        match self {
            OneOrMany::One(value) => std::slice::from_ref(value),
            OneOrMany::Many(values) => values,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    /// Maven-координаты: `группа:артефакт:версия[:классификатор]`.
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
    /// Старый формат нативных библиотек: ОС → имя классификатора (`natives-linux`).
    pub natives: Option<HashMap<String, String>>,
    pub extract: Option<Extract>,
    /// База Maven-репозитория, если у библиотеки нет блока `downloads`.
    pub url: Option<String>,
    /// SHA-1 и размер файла — так их пишут ядра (Fabric), у которых нет блока `downloads`.
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryDownloads {
    pub artifact: Option<LibraryArtifact>,
    pub classifiers: Option<HashMap<String, LibraryArtifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryArtifact {
    /// Относительный путь внутри папки библиотек. У очень старых записей его может не быть.
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    /// Регулярное выражение для версии ОС, например `^10\.` для Windows 10.
    pub version: Option<String>,
}

/// Индекс ассетов: «имя файла → хеш». Сами файлы лежат на сервере под своими хешами.
#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    /// Очень старым версиям нужны ассеты под настоящими именами, а не под хешами.
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    /// Самым старым — ещё и внутри папки игры, в `resources/`.
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}
