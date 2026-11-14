//! Разбор крашей: игра упала — лаунчер ищет причину сам, без интернета, и объясняет её
//! человеку, который в логах не разбирается.
//!
//! Откуда берётся причина:
//! - текст падения — хвост вывода игры ([`Tail`]), свежий `crash-reports/crash-*.txt` и
//!   отчёт Java `hs_err_pid*.log` (если Java упала сама); в нём — известные признаки
//!   (нет памяти, не хватает мода, не та Java, конфликт модов, драйвер видеокарты…);
//! - папка `mods` — каждый `.jar` (это zip) смотрим изнутри: для какого ядра мод сделан
//!   и какой у него id. Так находятся моды не для того ядра и один мод дважды — надёжнее
//!   текста логов, формат которого у загрузчиков меняется от версии к версии.
//!
//! Здесь только находки с данными (`Finding`); тексты для человека — в интерфейсе
//! (src/i18n.ts), на его языке. Не нашлось ничего — интерфейс честно говорит, что причина
//! не узнана, и показывает последние строки с ошибкой (`excerpt`). Если и шаблоны не помогут,
//! позже лог можно будет (по желанию человека) отправить на сервер ИИ-разбора.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use regex_lite::Regex;
use serde::Serialize;

use crate::instances::Loader;

/// Сколько последних строк вывода игры держим для разбора.
const TAIL_LINES: usize = 3000;
/// Сколько строк показать, если причина не узнана.
const EXCERPT_LINES: usize = 14;
/// Больше находок одного вида не показываем — список не должен быть простынёй.
const MAX_ITEMS: usize = 6;
/// Чужой «отчёт» больше этого не читаем: это уже не отчёт о краше.
const MAX_REPORT_BYTES: u64 = 4 * 1024 * 1024;

/// Последние строки вывода игры — пишутся, пока игра идёт.
#[derive(Debug, Default)]
pub struct Tail(Mutex<VecDeque<String>>);

impl Tail {
    pub fn push(&self, line: &str) {
        let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if lines.len() == TAIL_LINES {
            lines.pop_front();
        }
        lines.push_back(line.to_string());
    }

    pub fn lines(&self) -> Vec<String> {
        let lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.iter().cloned().collect()
    }
}

/// Что лаунчер понял о падении.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    pub exit_code: Option<i32>,
    /// Найденные причины — сначала самые вероятные. Пусто — причина не узнана.
    pub findings: Vec<Finding>,
    /// Файл crash-report игры, если он появился.
    pub report_file: Option<String>,
    /// Последние строки с ошибкой — показать, если причина не узнана.
    pub excerpt: Vec<String>,
}

/// Одна причина. Тексты к каждой — в интерфейсе.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Finding {
    /// Моды, сделанные для другого ядра: Fabric-мод в сборке на NeoForge и т.п.
    WrongLoader {
        /// Имена файлов в папке mods.
        files: Vec<String>,
        /// Для какого ядра эти моды: `fabric`, `forge`, `neoforge`.
        made_for: String,
        /// На каком ядре сборка.
        instance_loader: String,
    },
    /// Моду не хватает другого мода (или стоит не та его версия).
    MissingDependency {
        /// Кому нужен.
        mod_name: String,
        /// Что нужно.
        needs: String,
        /// Какая версия нужна, как её написал загрузчик (`[4.4,)`, `>=0.90`); нет — любая.
        version: Option<String>,
        /// Какая стоит; `None` — не стоит вовсе.
        installed: Option<String>,
    },
    /// Один и тот же мод лежит в папке mods несколько раз.
    DuplicateMod { id: String, files: Vec<String> },
    /// Игре или моду нужна Java новее той, на которой запустили.
    WrongJava { needs: u32, has: Option<u32> },
    /// Игре не хватило памяти, которую ей выделили.
    OutOfMemory { memory_mb: u32 },
    /// Файл настроек мода повреждён.
    BrokenConfig { file: String },
    /// Мод не смог встроиться в игру (Mixin) — конфликт модов или мод не для этой версии.
    ModConflict { source: String },
    /// Видеокарта или драйвер не смогли открыть окно игры / упали.
    GraphicsDriver,
    /// Java упала сама (hs_err): чаще всего драйвер или мод с нативным кодом.
    NativeCrash,
    /// Отчёт игры прямо указывает на мод.
    SuspectedMod { name: String },
}

/// Что известно о запуске, кроме текста.
pub struct Context<'a> {
    pub game_dir: &'a Path,
    pub loader: &'a Loader,
    pub mc_version: &'a str,
    pub memory_mb: u32,
    /// Когда игра стартовала: отчёты старше — от прошлых запусков.
    pub started: SystemTime,
}

/// Разбирает падение: текст вывода, отчёты в папке игры и папку mods.
pub fn analyze(exit_code: Option<i32>, output: &[String], context: &Context) -> CrashReport {
    let report_file = newest_file(
        &context.game_dir.join("crash-reports"),
        context.started,
        |name| name.starts_with("crash-") && name.ends_with(".txt"),
    );
    let hs_err = newest_file(context.game_dir, context.started, |name| {
        name.starts_with("hs_err_pid") && name.ends_with(".log")
    });

    let mut text: Vec<String> = output.to_vec();
    if let Some(path) = &report_file {
        text.extend(read_lines(path));
    }
    let native = hs_err.as_ref().map(|path| read_lines(path));

    let mut findings = Vec::new();
    findings.extend(scan_mods(
        &context.game_dir.join("mods"),
        context.loader,
        context.mc_version,
    ));
    findings.extend(scan_text(&text, context.memory_mb));
    if let Some(native) = &native {
        let driver = native.iter().any(|line| is_driver_frame(line));
        findings.push(if driver {
            Finding::GraphicsDriver
        } else {
            Finding::NativeCrash
        });
    } else if text
        .iter()
        .any(|line| line.contains("A fatal error has been detected by the Java Runtime"))
    {
        findings.push(Finding::NativeCrash);
    }
    dedup(&mut findings);

    CrashReport {
        exit_code,
        findings,
        report_file: report_file.map(|path| path.display().to_string()),
        excerpt: excerpt(output),
    }
}

/// Признаки в тексте падения.
fn scan_text(lines: &[String], memory_mb: u32) -> Vec<Finding> {
    let mut found = Vec::new();
    let fabric_missing =
        Regex::new(r"Mod '([^']+)' \([^)]*\) \S+ requires (.+?) of (?:mod )?'?([^',]+?)'?(?: \([^)]*\))?, which is missing").unwrap();
    let forge_missing = Regex::new(
        r"Mod ID: '([^']+)', Requested by: '([^']+)', Expected range: '([^']*)', Actual version: '([^']*)'",
    )
    .unwrap();
    let class_version =
        Regex::new(r"class file version (\d+)(?:\.\d+)?\).*?up to (\d+)(?:\.\d+)?").unwrap();
    let class_version_only = Regex::new(r"class file version (\d+)").unwrap();
    let mixin_source =
        Regex::new(r"([\w.\-]+\.mixins?\.json|[\w.\-]*mixins[\w.\-]*\.json)").unwrap();
    let config_file =
        Regex::new(r"(?i)config(?:uration)? file ([^\s,]+\.(?:toml|json5?|cfg|properties))")
            .unwrap();
    let suspected = Regex::new(r"Suspected Mods?: (.+)").unwrap();

    for line in lines {
        if line.contains("java.lang.OutOfMemoryError") {
            found.push(Finding::OutOfMemory { memory_mb });
        }
        if let Some(caps) = fabric_missing.captures(line) {
            let requirement = caps[2].trim();
            found.push(Finding::MissingDependency {
                mod_name: caps[1].to_string(),
                needs: caps[3].trim().to_string(),
                version: (!requirement.starts_with("any version"))
                    .then(|| requirement.trim_start_matches("version ").to_string()),
                installed: None,
            });
        }
        if let Some(caps) = forge_missing.captures(line) {
            let actual = &caps[4];
            found.push(Finding::MissingDependency {
                mod_name: caps[2].to_string(),
                needs: caps[1].to_string(),
                version: Some(caps[3].to_string())
                    .filter(|range| !range.is_empty() && range != "*"),
                installed: (!actual.contains("MISSING")).then(|| actual.to_string()),
            });
        }
        if line.contains("UnsupportedClassVersionError") || line.contains("class file version") {
            if let Some(caps) = class_version.captures(line) {
                found.push(Finding::WrongJava {
                    needs: java_of_class(&caps[1]),
                    has: Some(java_of_class(&caps[2])),
                });
            } else if let Some(caps) = class_version_only.captures(line) {
                found.push(Finding::WrongJava {
                    needs: java_of_class(&caps[1]),
                    has: None,
                });
            }
        }
        if (line.contains("Mixin apply")
            || line.contains("MixinApplyError")
            || line.contains("InvalidInjectionException")
            || line.contains("InvalidMixinException"))
            && let Some(caps) = mixin_source.captures(line)
        {
            found.push(Finding::ModConflict {
                source: caps[1].to_string(),
            });
        }
        if (line.contains("ParsingException")
            || line.contains("Failed loading config")
            || line.contains("Failed to load config"))
            && let Some(caps) = config_file.captures(line)
        {
            found.push(Finding::BrokenConfig {
                file: file_name(&caps[1]),
            });
        }
        if is_graphics_error(line) {
            found.push(Finding::GraphicsDriver);
        }
        if let Some(caps) = suspected.captures(line) {
            let names = caps[1].trim();
            if !names.is_empty()
                && !names.eq_ignore_ascii_case("none")
                && !names.starts_with("NONE")
            {
                found.push(Finding::SuspectedMod {
                    name: names.to_string(),
                });
            }
        }
    }
    found
}

/// Номер формата класса Java → версия Java: 52 — Java 8, 61 — 17, 65 — 21.
fn java_of_class(version: &str) -> u32 {
    version.parse::<u32>().map_or(0, |v| v.saturating_sub(44))
}

fn is_graphics_error(line: &str) -> bool {
    const SIGNS: [&str; 7] = [
        "GLFW error 65542",
        "GLFW error 65543",
        "does not appear to support OpenGL",
        "Pixel format not accelerated",
        "GLX: Failed to create context",
        "Failed to create OpenGL context",
        "Couldn't set pixel format",
    ];
    SIGNS.iter().any(|sign| line.contains(sign))
}

/// Строка из hs_err про драйвер видеокарты (NVIDIA, AMD, Intel — Windows и Linux).
fn is_driver_frame(line: &str) -> bool {
    const DRIVERS: [&str; 8] = [
        "nvoglv",
        "libnvidia",
        "libGLX_nvidia",
        "atio6axx",
        "amdxx",
        "ig9icd",
        "ig7icd",
        "iris_dri",
    ];
    line.starts_with("C  [") && DRIVERS.iter().any(|driver| line.contains(driver))
}

/// Последние строки с ошибкой; если таких нет — просто последние строки.
fn excerpt(output: &[String]) -> Vec<String> {
    let errors: Vec<&String> = output
        .iter()
        .filter(|line| {
            line.contains("Exception")
                || line.contains("Error")
                || line.contains("/ERROR]")
                || line.contains("/FATAL]")
                || line.trim_start().starts_with("Caused by")
        })
        .collect();
    let source: Vec<&String> = if errors.is_empty() {
        output.iter().collect()
    } else {
        errors
    };
    let start = source.len().saturating_sub(EXCERPT_LINES);
    source[start..].iter().map(|line| (*line).clone()).collect()
}

/// Что за мод внутри `.jar`: для каких ядер и с каким id.
#[derive(Debug, Default)]
struct ModFile {
    fabric: bool,
    forge: bool,
    neoforge: bool,
    ids: Vec<String>,
}

fn inspect_jar(path: &Path) -> Option<ModFile> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    let mut info = ModFile::default();
    for name in ["fabric.mod.json", "quilt.mod.json"] {
        if let Ok(mut entry) = archive.by_name(name) {
            info.fabric = true;
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok()
                && let Ok(json) = serde_json::from_str::<serde_json::Value>(&text)
            {
                let id = json
                    .get("id")
                    .or_else(|| json.pointer("/quilt_loader/id"))
                    .and_then(|id| id.as_str());
                info.ids.extend(id.map(str::to_string));
            }
        }
    }
    for (name, neo) in [
        ("META-INF/neoforge.mods.toml", true),
        ("META-INF/mods.toml", false),
    ] {
        if let Ok(mut entry) = archive.by_name(name) {
            if neo {
                info.neoforge = true;
            } else {
                info.forge = true;
            }
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                info.ids.extend(toml_mod_ids(&text));
            }
        }
    }
    Some(info)
}

/// `modId="create"` из mods.toml — без разбора TOML целиком: нужна одна строка.
fn toml_mod_ids(text: &str) -> Vec<String> {
    let mut ids: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "modId").then(|| value.trim().trim_matches(['"', '\'']).to_string())
        })
        .filter(|id| !id.is_empty())
        .collect();
    ids.dedup();
    ids
}

/// Папка mods: моды не для того ядра и один мод дважды.
fn scan_mods(mods: &Path, loader: &Loader, mc_version: &str) -> Vec<Finding> {
    let Ok(entries) = fs::read_dir(mods) else {
        return Vec::new();
    };
    let mut jars: Vec<(String, ModFile)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".jar"))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            inspect_jar(&entry.path()).map(|info| (name, info))
        })
        .collect();
    jars.sort_by(|a, b| a.0.cmp(&b.0));

    let mut found = Vec::new();
    // NeoForge до 1.20.4 ещё читал моды Forge (mods.toml); с 1.20.5 — только свои.
    let instance_loader = match loader {
        Loader::Vanilla => "vanilla",
        Loader::Fabric { .. } => "fabric",
        Loader::NeoForge { .. } => "neoforge",
        Loader::Forge { .. } => "forge",
    };
    let mut by_loader: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, info) in &jars {
        if let Some(made_for) = made_for_other(info, loader, mc_version) {
            by_loader.entry(made_for).or_default().push(name.clone());
        }
    }
    for (made_for, mut files) in by_loader {
        files.truncate(MAX_ITEMS);
        found.push(Finding::WrongLoader {
            files,
            made_for: made_for.to_string(),
            instance_loader: instance_loader.to_string(),
        });
    }

    let mut by_id: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, info) in &jars {
        // Один файл — один раз, даже если в нём несколько описаний.
        let mut ids: Vec<&str> = info.ids.iter().map(String::as_str).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            by_id.entry(id).or_default().push(name.clone());
        }
    }
    for (id, files) in by_id {
        if files.len() > 1 && found.len() < MAX_ITEMS * 2 {
            found.push(Finding::DuplicateMod {
                id: id.to_string(),
                files,
            });
        }
    }
    found
}

/// Для какого ядра мод, если не для ядра сборки; `None` — подходит (или сборка ванильная:
/// там моды просто не грузятся и упасть из-за них игра не может).
fn made_for_other(info: &ModFile, loader: &Loader, mc_version: &str) -> Option<&'static str> {
    match loader {
        Loader::Vanilla => None,
        Loader::Fabric { .. } => (!info.fabric && (info.forge || info.neoforge))
            .then_some(if info.neoforge { "neoforge" } else { "forge" }),
        Loader::NeoForge { .. } => {
            // NeoForge до 1.20.4 ещё читал моды Forge (mods.toml); с 1.20.5 — только свои.
            let reads_forge = !version_at_least(mc_version, &[1, 20, 5]);
            if info.neoforge || (info.forge && reads_forge) {
                None
            } else if info.forge {
                Some("forge")
            } else {
                info.fabric.then_some("fabric")
            }
        }
        Loader::Forge { .. } => {
            if info.forge {
                None
            } else if info.neoforge {
                Some("neoforge")
            } else {
                info.fabric.then_some("fabric")
            }
        }
    }
}

/// `1.21.1` ≥ `1.20.5`? Версии вида `26.3` — тоже новее.
fn version_at_least(version: &str, minimum: &[u32]) -> bool {
    let parts: Vec<u32> = version
        .split(['.', '-'])
        .map_while(|part| part.parse().ok())
        .collect();
    for (index, want) in minimum.iter().enumerate() {
        let have = parts.get(index).copied().unwrap_or(0);
        if have != *want {
            return have > *want;
        }
    }
    true
}

/// Самый свежий подходящий файл в папке — не старше начала запуска.
fn newest_file(dir: &Path, since: SystemTime, matches: impl Fn(&str) -> bool) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| matches(&entry.file_name().to_string_lossy()))
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let modified = meta.modified().ok()?;
            (meta.is_file() && modified >= since && meta.len() <= MAX_REPORT_BYTES)
                .then(|| (modified, entry.path()))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

fn read_lines(path: &Path) -> Vec<String> {
    fs::read(path)
        .map(|bytes| {
            String::from_utf8_lossy(&bytes)
                .lines()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Одинаковые находки — один раз; «подозреваемых модов» и конфликтов — не больше нескольких.
fn dedup(findings: &mut Vec<Finding>) {
    let mut seen = Vec::new();
    findings.retain(|finding| {
        if seen.contains(finding) {
            false
        } else {
            seen.push(finding.clone());
            true
        }
    });
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    findings.retain(|finding| {
        let kind = match finding {
            Finding::MissingDependency { .. } => "missing",
            Finding::ModConflict { .. } => "conflict",
            Finding::SuspectedMod { .. } => "suspected",
            Finding::BrokenConfig { .. } => "config",
            _ => return true,
        };
        let count = counts.entry(kind).or_default();
        *count += 1;
        *count <= MAX_ITEMS
    });
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn out_of_memory_is_recognized() {
        let found = scan_text(
            &lines("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space"),
            2048,
        );
        assert_eq!(found, vec![Finding::OutOfMemory { memory_mb: 2048 }]);
    }

    #[test]
    fn fabric_missing_mods_are_named() {
        let found = scan_text(
            &lines(
                "\t - Mod 'Sodium Extra' (sodium-extra) 0.5.4 requires any version of fabric-api, which is missing!\n\
                 \t - Mod 'Iris' (iris) 1.7.0 requires version 0.5.0 or later of mod 'Sodium' (sodium), which is missing!",
            ),
            4096,
        );
        assert_eq!(
            found,
            vec![
                Finding::MissingDependency {
                    mod_name: "Sodium Extra".into(),
                    needs: "fabric-api".into(),
                    version: None,
                    installed: None,
                },
                Finding::MissingDependency {
                    mod_name: "Iris".into(),
                    needs: "Sodium".into(),
                    version: Some("0.5.0 or later".into()),
                    installed: None,
                },
            ]
        );
    }

    #[test]
    fn forge_missing_and_outdated_mods_are_named() {
        let found = scan_text(
            &lines(
                "\tMod ID: 'geckolib', Requested by: 'mowziesmobs', Expected range: '[4.4.9,)', Actual version: '[MISSING]'\n\
                 \tMod ID: 'architectury', Requested by: 'rei', Expected range: '[13.0.6,)', Actual version: '13.0.1'",
            ),
            4096,
        );
        assert_eq!(
            found,
            vec![
                Finding::MissingDependency {
                    mod_name: "mowziesmobs".into(),
                    needs: "geckolib".into(),
                    version: Some("[4.4.9,)".into()),
                    installed: None,
                },
                Finding::MissingDependency {
                    mod_name: "rei".into(),
                    needs: "architectury".into(),
                    version: Some("[13.0.6,)".into()),
                    installed: Some("13.0.1".into()),
                },
            ]
        );
    }

    #[test]
    fn wrong_java_tells_which_is_needed() {
        let found = scan_text(
            &lines(
                "java.lang.UnsupportedClassVersionError: com/foo/Bar has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0",
            ),
            4096,
        );
        assert_eq!(
            found,
            vec![Finding::WrongJava {
                needs: 21,
                has: Some(17)
            }]
        );
    }

    #[test]
    fn mixin_config_and_graphics_problems_are_recognized() {
        let found = scan_text(
            &lines(
                "org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered\n\
                 Caused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [create.mixins.json:SomeMixin] from phase [DEFAULT] in config [create.mixins.json] FAILED during APPLY\n\
                 com.electronwill.nightconfig.core.io.ParsingException: Failed loading config file jei-client.toml of type CLIENT for modid jei\n\
                 [Render thread/ERROR]: GLFW error 65542: WGL: The driver does not appear to support OpenGL",
            ),
            4096,
        );
        assert_eq!(
            found,
            vec![
                Finding::ModConflict {
                    source: "create.mixins.json".into()
                },
                Finding::BrokenConfig {
                    file: "jei-client.toml".into()
                },
                Finding::GraphicsDriver,
            ]
        );
    }

    #[test]
    fn suspected_mod_comes_from_the_crash_report() {
        let found = scan_text(
            &lines("Suspected Mods: Create (create)\nSuspected Mods: NONE"),
            4096,
        );
        assert_eq!(
            found,
            vec![Finding::SuspectedMod {
                name: "Create (create)".into()
            }]
        );
    }

    fn jar(dir: &Path, name: &str, files: &[(&str, &str)]) {
        let mut writer = zip::ZipWriter::new(fs::File::create(dir.join(name)).unwrap());
        for (path, text) in files {
            writer
                .start_file(*path, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn mods_folder_shows_wrong_loader_and_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let mods = tmp.path();
        jar(
            mods,
            "sodium-fabric.jar",
            &[("fabric.mod.json", r#"{"id": "sodium"}"#)],
        );
        jar(
            mods,
            "create-1.0.jar",
            &[(
                "META-INF/neoforge.mods.toml",
                "[[mods]]\nmodId=\"create\"\n",
            )],
        );
        jar(
            mods,
            "create-1.1.jar",
            &[(
                "META-INF/neoforge.mods.toml",
                "[[mods]]\nmodId=\"create\"\n",
            )],
        );
        jar(
            mods,
            "old-forge.jar",
            &[("META-INF/mods.toml", "[[mods]]\nmodId=\"oldie\"\n")],
        );
        // Мод сразу для нескольких ядер — подходит везде.
        jar(
            mods,
            "both.jar",
            &[
                ("fabric.mod.json", r#"{"id": "both"}"#),
                ("META-INF/neoforge.mods.toml", "modId=\"both\""),
            ],
        );
        fs::write(mods.join("readme.txt"), "не мод").unwrap();

        let neo = Loader::NeoForge {
            version: "21.1.77".into(),
        };
        let found = scan_mods(mods, &neo, "1.21.1");
        assert_eq!(
            found,
            vec![
                Finding::WrongLoader {
                    files: vec!["sodium-fabric.jar".into()],
                    made_for: "fabric".into(),
                    instance_loader: "neoforge".into(),
                },
                Finding::WrongLoader {
                    files: vec!["old-forge.jar".into()],
                    made_for: "forge".into(),
                    instance_loader: "neoforge".into(),
                },
                Finding::DuplicateMod {
                    id: "create".into(),
                    files: vec!["create-1.0.jar".into(), "create-1.1.jar".into()],
                },
            ]
        );

        // NeoForge на 1.20.1 ещё читает моды Forge.
        let old = scan_mods(mods, &neo, "1.20.1");
        assert!(
            !old.iter()
                .any(|f| matches!(f, Finding::WrongLoader { made_for, .. } if made_for == "forge"))
        );
    }

    #[test]
    fn versions_compare_like_minecraft() {
        assert!(version_at_least("1.21.1", &[1, 20, 5]));
        assert!(version_at_least("26.3", &[1, 20, 5]));
        assert!(!version_at_least("1.20.1", &[1, 20, 5]));
        assert!(version_at_least("1.20.5", &[1, 20, 5]));
    }

    #[test]
    fn analyze_reads_a_fresh_crash_report_and_hs_err() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();
        let started = SystemTime::now() - std::time::Duration::from_secs(5);
        fs::create_dir_all(game.join("crash-reports")).unwrap();
        fs::write(
            game.join("crash-reports")
                .join("crash-2026-11-14_12.00.00-client.txt"),
            "---- Minecraft Crash Report ----\nSuspected Mods: Iris (iris)\n",
        )
        .unwrap();
        fs::write(
            game.join("hs_err_pid4242.log"),
            "# A fatal error has been detected by the Java Runtime Environment:\nC  [libnvidia-glcore.so.550+0x123]\n",
        )
        .unwrap();
        let context = Context {
            game_dir: game,
            loader: &Loader::Vanilla,
            mc_version: "1.21.1",
            memory_mb: 2048,
            started,
        };
        let report = analyze(Some(1), &lines("[main/ERROR]: something broke"), &context);
        assert!(report.report_file.unwrap().ends_with("client.txt"));
        assert_eq!(
            report.findings,
            vec![
                Finding::SuspectedMod {
                    name: "Iris (iris)".into()
                },
                Finding::GraphicsDriver
            ]
        );
        assert_eq!(
            report.excerpt,
            vec!["[main/ERROR]: something broke".to_string()]
        );
    }

    #[test]
    fn json_shape_matches_the_interface() {
        let value = serde_json::to_value(Finding::WrongJava {
            needs: 21,
            has: Some(17),
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({"kind": "wrongJava", "needs": 21, "has": 17})
        );
        let value = serde_json::to_value(Finding::OutOfMemory { memory_mb: 4096 }).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"kind": "outOfMemory", "memoryMb": 4096})
        );
    }
}
