//! Сборка командной строки: всё, что идёт после `java`.
//!
//! Порядок такой: память → настройка логов → аргументы JVM (включая `-cp` со списком всех
//! jar-ов) → главный класс → аргументы самой игры. В описании версии аргументы записаны
//! с плейсхолдерами вида `${auth_player_name}` — здесь они заменяются настоящими значениями.

use std::path::{Path, PathBuf};

use crate::auth::Account;
use crate::versions::meta::{Argument, VersionMeta};
use crate::versions::rules::{Env, Os};

const LAUNCHER_NAME: &str = "effortlauncher";
const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// authlib-injector не пишет `authlib-injector.log` в папку игры (свойство из его Logging).
const INJECTOR_NO_LOG_FILE: &str = "-Dauthlibinjector.noLogFile=true";

/// Пути, которые подставляются в аргументы.
#[derive(Debug, Clone)]
pub struct LaunchPaths {
    pub game_dir: PathBuf,
    pub assets_root: PathBuf,
    /// Папка ассетов под настоящими именами — нужна только очень старым версиям.
    pub game_assets: PathBuf,
    pub natives_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub log_config: Option<PathBuf>,
    /// Java-агент — то, что идёт после `-javaagent:` (authlib-injector для входа через Ely.by).
    pub java_agent: Option<String>,
    /// Дополнительные аргументы Java из настроек.
    pub extra_jvm_args: Vec<String>,
}

pub fn build(
    meta: &VersionMeta,
    env: &Env,
    account: &Account,
    paths: &LaunchPaths,
    max_memory_mb: u32,
) -> Vec<String> {
    let env = env.clone().with_feature("is_demo_user", account.demo);
    let separator = env.os.classpath_separator();
    let classpath = paths
        .classpath
        .iter()
        .map(|path| text(path))
        .collect::<Vec<_>>()
        .join(separator);

    let values: Vec<(&str, String)> = vec![
        ("auth_player_name", account.player_name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", account.access_token.clone()),
        (
            "auth_session",
            format!("token:{}:{}", account.access_token, account.uuid),
        ),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("user_type", account.user_type.clone()),
        ("user_properties", "{}".to_string()),
        ("version_name", meta.id.clone()),
        ("version_type", meta.kind.clone()),
        ("game_directory", text(&paths.game_dir)),
        ("assets_root", text(&paths.assets_root)),
        ("assets_index_name", meta.asset_index.id.clone()),
        ("game_assets", text(&paths.game_assets)),
        ("natives_directory", text(&paths.natives_dir)),
        ("library_directory", text(&paths.libraries_dir)),
        ("classpath", classpath),
        ("classpath_separator", separator.to_string()),
        ("launcher_name", LAUNCHER_NAME.to_string()),
        ("launcher_version", LAUNCHER_VERSION.to_string()),
    ];
    let fill = |template: &str| substitute(template, &values);

    let mut result = vec![format!("-Xmx{max_memory_mb}M")];
    // Агент — среди аргументов Java, то есть раньше главного класса игры. Свой файл лога
    // (authlib-injector.log в папке игры) ему не нужен: те же строки он пишет в вывод игры,
    // а его лаунчер и так показывает.
    if let Some(agent) = &paths.java_agent {
        result.push(format!("-javaagent:{agent}"));
        result.push(INJECTOR_NO_LOG_FILE.to_string());
    }
    result.extend(paths.extra_jvm_args.iter().cloned());

    if let (Some(logging), Some(config)) = (
        meta.logging
            .as_ref()
            .and_then(|logging| logging.client.as_ref()),
        &paths.log_config,
    ) {
        result.push(logging.argument.replace("${path}", &text(config)));
    }

    match &meta.arguments {
        Some(arguments) => {
            result.extend(select(&arguments.jvm, &env).map(&fill));
            result.push(meta.main_class.clone());
            result.extend(select(&arguments.game, &env).map(&fill));
        }
        // До 1.13 аргументов JVM в описании версии не было — лаунчер знал их сам.
        None => {
            result.extend(legacy_jvm_arguments(env.os).iter().map(|arg| fill(arg)));
            result.push(meta.main_class.clone());
        }
    }

    // Старый формат может идти и вместе с новым (так делают загрузчики модов).
    if let Some(line) = &meta.minecraft_arguments {
        result.extend(line.split_whitespace().map(&fill));
        if account.demo {
            result.push("--demo".to_string());
        }
    }

    result
}

/// Аргументы, прошедшие правила, по порядку.
fn select<'a>(arguments: &'a [Argument], env: &'a Env) -> impl Iterator<Item = &'a str> {
    arguments.iter().flat_map(move |argument| {
        let values: &[String] = match argument {
            Argument::Plain(value) => std::slice::from_ref(value),
            Argument::Conditional { rules, value } if env.allows(Some(rules)) => value.as_slice(),
            Argument::Conditional { .. } => &[],
        };
        values.iter().map(String::as_str)
    })
}

fn legacy_jvm_arguments(os: Os) -> Vec<&'static str> {
    let mut arguments = Vec::new();
    match os {
        // Mojang передаёт это на Windows, чтобы драйвер Intel включил оптимизации под игру.
        Os::Windows => arguments.push(
            "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump",
        ),
        Os::Osx => arguments.push("-XstartOnFirstThread"),
        Os::Linux => {}
    }
    arguments.extend([
        "-Djava.library.path=${natives_directory}",
        "-Dminecraft.launcher.brand=${launcher_name}",
        "-Dminecraft.launcher.version=${launcher_version}",
        "-cp",
        "${classpath}",
    ]);
    arguments
}

/// Заменяет `${имя}` на значение. Незнакомые плейсхолдеры оставляет как есть.
fn substitute(template: &str, values: &[(&str, String)]) -> String {
    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        result.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let known = after.find('}').and_then(|end| {
            let name = &after[..end];
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (value, end))
        });
        match known {
            Some((value, end)) => {
                result.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                result.push_str("${");
                rest = after;
            }
        }
    }
    result.push_str(rest);
    result
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::fixtures;
    use crate::versions::rules::Arch;
    use crate::versions::rules::tests::env;

    fn account(demo: bool) -> Account {
        Account {
            player_name: "Steve".to_string(),
            uuid: "0123456789abcdef0123456789abcdef".to_string(),
            access_token: "secret-token".to_string(),
            user_type: "legacy".to_string(),
            demo,
            auth_server: None,
        }
    }

    #[test]
    fn java_agent_goes_before_the_main_class() {
        let mut with_agent = paths();
        with_agent.java_agent = Some("/lib/authlib-injector.jar=https://ely.example".to_string());
        let args = build(
            &fixtures::modern(),
            &env(Os::Linux, Arch::X86_64, "6.1"),
            &account(false),
            &with_agent,
            2048,
        );
        let agent = args
            .iter()
            .position(|arg| arg == "-javaagent:/lib/authlib-injector.jar=https://ely.example")
            .expect("агент среди аргументов");
        let main = args
            .iter()
            .position(|arg| arg == "net.minecraft.client.main.Main")
            .unwrap();
        assert!(agent < main, "агент — аргумент Java, а не игры");
        assert_eq!(
            args[agent + 1],
            INJECTOR_NO_LOG_FILE,
            "без лога в папке игры"
        );

        let plain = build(
            &fixtures::modern(),
            &env(Os::Linux, Arch::X86_64, "6.1"),
            &account(false),
            &paths(),
            2048,
        );
        assert!(!plain.iter().any(|arg| arg.starts_with("-javaagent")));
        assert!(!plain.iter().any(|arg| arg == INJECTOR_NO_LOG_FILE));
    }

    #[test]
    fn extra_java_arguments_go_before_the_main_class() {
        let mut tuned = paths();
        tuned.extra_jvm_args = vec!["-XX:+UseZGC".to_string(), "-Dfoo=bar".to_string()];
        let args = build(
            &fixtures::modern(),
            &env(Os::Linux, Arch::X86_64, "6.1"),
            &account(false),
            &tuned,
            6144,
        );
        assert_eq!(args[0], "-Xmx6144M");
        let main = args
            .iter()
            .position(|arg| arg == "net.minecraft.client.main.Main")
            .unwrap();
        for extra in ["-XX:+UseZGC", "-Dfoo=bar"] {
            let at = args.iter().position(|arg| arg == extra).expect(extra);
            assert!(at < main, "{extra} — аргумент Java");
        }
    }

    fn paths() -> LaunchPaths {
        LaunchPaths {
            game_dir: PathBuf::from("game"),
            assets_root: PathBuf::from("assets"),
            game_assets: PathBuf::from("virtual"),
            natives_dir: PathBuf::from("natives"),
            libraries_dir: PathBuf::from("libraries"),
            classpath: vec![PathBuf::from("a.jar"), PathBuf::from("b.jar")],
            log_config: Some(PathBuf::from("log.xml")),
            java_agent: None,
            extra_jvm_args: Vec::new(),
        }
    }

    /// Значение, идущее сразу за флагом: `--username Steve` → `Steve`.
    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let position = args
            .iter()
            .position(|arg| arg == flag)
            .unwrap_or_else(|| panic!("нет флага {flag} в {args:?}"));
        &args[position + 1]
    }

    #[test]
    fn modern_arguments_on_linux() {
        let args = build(
            &fixtures::modern(),
            &env(Os::Linux, Arch::X86_64, "6.1"),
            &account(false),
            &paths(),
            2048,
        );

        assert_eq!(args[0], "-Xmx2048M");
        assert_eq!(args[1], "-Dlog4j.configurationFile=log.xml");
        assert!(args.contains(&"-Djava.library.path=natives".to_string()));
        assert!(args.contains(&"-Dminecraft.launcher.brand=effortlauncher".to_string()));
        assert_eq!(after(&args, "-cp"), "a.jar:b.jar");

        let main = args
            .iter()
            .position(|arg| arg == "net.minecraft.client.main.Main")
            .unwrap();
        let cp = args.iter().position(|arg| arg == "-cp").unwrap();
        let username = args.iter().position(|arg| arg == "--username").unwrap();
        assert!(cp < main && main < username, "JVM → главный класс → игра");

        assert_eq!(after(&args, "--username"), "Steve");
        assert_eq!(after(&args, "--version"), "1.21.4");
        assert_eq!(after(&args, "--gameDir"), "game");
        assert_eq!(after(&args, "--assetsDir"), "assets");
        assert_eq!(after(&args, "--assetIndex"), "19");
        assert_eq!(after(&args, "--uuid"), "0123456789abcdef0123456789abcdef");
        assert_eq!(after(&args, "--accessToken"), "secret-token");
        assert_eq!(after(&args, "--userType"), "legacy");
        assert_eq!(after(&args, "--versionType"), "release");
        assert_eq!(after(&args, "--clientId"), "");

        // Чужие ОС и выключенные фичи не просочились.
        for absent in [
            "-XstartOnFirstThread",
            "-Xss1M",
            "--demo",
            "--width",
            "--quickPlaySingleplayer",
        ] {
            assert!(!args.iter().any(|arg| arg == absent), "{absent} лишний");
        }
        assert!(!args.iter().any(|arg| arg.contains("HeapDumpPath")));
        assert!(!args.iter().any(|arg| arg.contains("${")), "{args:?}");
    }

    #[test]
    fn modern_arguments_follow_os_rules() {
        let windows = build(
            &fixtures::modern(),
            &env(Os::Windows, Arch::X86, "10.0"),
            &account(false),
            &paths(),
            1024,
        );
        assert_eq!(after(&windows, "-cp"), "a.jar;b.jar");
        assert!(windows.iter().any(|arg| arg.contains("HeapDumpPath")));
        assert!(windows.contains(&"-Xss1M".to_string()));
        assert!(!windows.contains(&"-XstartOnFirstThread".to_string()));

        let mac = build(
            &fixtures::modern(),
            &env(Os::Osx, Arch::Arm64, "14.0"),
            &account(false),
            &paths(),
            1024,
        );
        assert!(mac.contains(&"-XstartOnFirstThread".to_string()));
        assert_eq!(after(&mac, "-cp"), "a.jar:b.jar");
    }

    #[test]
    fn demo_account_adds_demo_flag() {
        let linux = env(Os::Linux, Arch::X86_64, "6.1");
        let modern = build(&fixtures::modern(), &linux, &account(true), &paths(), 2048);
        assert_eq!(modern.iter().filter(|arg| *arg == "--demo").count(), 1);

        let legacy = build(&fixtures::legacy(), &linux, &account(true), &paths(), 2048);
        assert_eq!(legacy.last().unwrap(), "--demo");

        let full = build(&fixtures::legacy(), &linux, &account(false), &paths(), 2048);
        assert!(!full.contains(&"--demo".to_string()));
    }

    #[test]
    fn legacy_arguments_get_default_jvm_part() {
        let mut no_log_config = paths();
        no_log_config.log_config = None;

        let linux = build(
            &fixtures::legacy(),
            &env(Os::Linux, Arch::X86_64, "6.1"),
            &account(false),
            &no_log_config,
            2048,
        );
        assert_eq!(
            &linux[..7],
            [
                "-Xmx2048M",
                "-Djava.library.path=natives",
                "-Dminecraft.launcher.brand=effortlauncher",
                concat!("-Dminecraft.launcher.version=", env!("CARGO_PKG_VERSION")),
                "-cp",
                "a.jar:b.jar",
                "net.minecraft.client.main.Main",
            ]
        );
        assert_eq!(after(&linux, "--username"), "Steve");
        assert_eq!(after(&linux, "--userProperties"), "{}");
        assert_eq!(after(&linux, "--assetIndex"), "1.8");
        assert!(!linux.iter().any(|arg| arg.contains("${")), "{linux:?}");

        let windows = build(
            &fixtures::legacy(),
            &env(Os::Windows, Arch::X86_64, "10.0"),
            &account(false),
            &no_log_config,
            2048,
        );
        assert!(windows[1].contains("HeapDumpPath"));
        assert_eq!(after(&windows, "-cp"), "a.jar;b.jar");
    }

    #[test]
    fn substitute_handles_edge_cases() {
        let values = vec![("a", "1".to_string()), ("b", "два".to_string())];
        assert_eq!(substitute("${a}", &values), "1");
        assert_eq!(substitute("x${a}y${b}z${a}", &values), "x1yдваz1");
        assert_eq!(
            substitute("нет плейсхолдеров", &values),
            "нет плейсхолдеров"
        );
        assert_eq!(substitute("${unknown} ${a}", &values), "${unknown} 1");
        assert_eq!(substitute("${a", &values), "${a");
        assert_eq!(substitute("$a {a} ${}", &values), "$a {a} ${}");
        // Значение, похожее на плейсхолдер, второй раз не раскрывается.
        let tricky = vec![("a", "${b}".to_string()), ("b", "x".to_string())];
        assert_eq!(substitute("${a}", &tricky), "${b}");
    }
}
