//! Дымовая проверка версий: настоящий запуск через [`launch`] — загрузки, Java, ядро, игра —
//! до главного меню. Окна игр удобно прятать в невидимый композитор, тогда на экране
//! ничего не появляется, а рисует всё равно видеокарта:
//!
//! ```sh
//! env -u DISPLAY -u WAYLAND_DISPLAY WLR_BACKENDS=headless cage -- \
//!   env EFFORTLAUNCHER_SMOKE="1.20.1,1.21.1:fabric,1.12.2:forge" SDL_VIDEO_DRIVER=wayland \
//!   cargo test smoke -- --ignored --nocapture
//! ```
//!
//! `SDL_VIDEO_DRIVER=wayland` — чтобы было как в настоящей сессии: окно Minecraft 26.x (SDL)
//! в cage без протокола fifo-v1 само уходит в XWayland, а в Hyprland и других — нет.
//! Вариант «как в X11»: `XDG_SESSION_TYPE=x11 SDL_VIDEO_DRIVER=x11` и без WAYLAND_DISPLAY.
//!
//! Случай — `версия[:ядро[:версия ядра]]` (ядро — fabric, forge, neoForge); без версии ядра
//! берётся свежая стабильная. Данные — в EFFORTLAUNCHER_SMOKE_ROOT (иначе во временной
//! папке, и всё качается заново). EFFORTLAUNCHER_SMOKE_SHOTS — папка для снимков меню (grim).
//! EFFORTLAUNCHER_SMOKE_PLAYER=1 — с плеером в игре (`crate::player`), где он есть;
//! EFFORTLAUNCHER_SMOKE_JVM — свои аргументы Java (например `-Deffortplayer.debug.openSettings=true`,
//! чтобы мод сам открыл свои настройки с плеером поверх меню и его было видно на снимке).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use super::*;
use crate::auth::Account;
use crate::instances::{InstanceStore, Loader};
use crate::settings::JavaSettings;
use crate::versions::loader::{self, LoaderKind};

/// Строки лога, после которых игра точно в меню: звук запущен, текстуры собраны в атлас.
const READY: [&str; 2] = ["Sound engine started", "-atlas"];
/// Сколько ждать меню после старта процесса.
const BOOT_LIMIT: Duration = Duration::from_secs(240);
/// Совсем старые версии (альфы, беты) почти ничего не пишут: живы столько — считаем, что
/// запустились.
const QUIET_ALIVE: Duration = Duration::from_secs(60);

enum Outcome {
    /// Дошла до меню — за столько от старта процесса.
    Ready(Duration),
    /// Работает, но меню по логу не узнать (старые версии).
    Alive,
    /// Закрылась сама, не дойдя до меню.
    Exited(Option<i32>),
    /// Не дошла до меню за отведённое время.
    Timeout,
    /// Лаунчер не смог запустить: загрузки, Java, ядро…
    Failed(String),
}

impl Outcome {
    fn ok(&self) -> bool {
        matches!(self, Outcome::Ready(_) | Outcome::Alive)
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Outcome::Ready(time) => write!(f, "меню за {} с", time.as_secs()),
            Outcome::Alive => write!(f, "работает (меню по логу не узнать)"),
            Outcome::Exited(Some(code)) => write!(f, "закрылась с кодом {code}"),
            Outcome::Exited(None) => write!(f, "закрылась"),
            Outcome::Timeout => write!(f, "не дошла до меню за {} с", BOOT_LIMIT.as_secs()),
            Outcome::Failed(error) => write!(f, "лаунчер: {error}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "запускает игры по-настоящему; список — в EFFORTLAUNCHER_SMOKE"]
async fn smoke() {
    let cases = std::env::var("EFFORTLAUNCHER_SMOKE").expect("EFFORTLAUNCHER_SMOKE=1.20.1,…");
    let tmp = tempfile::tempdir().unwrap();
    let root = std::env::var_os("EFFORTLAUNCHER_SMOKE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| tmp.path().to_path_buf());
    let shots = std::env::var_os("EFFORTLAUNCHER_SMOKE_SHOTS").map(PathBuf::from);
    let dirs = Dirs::new(root);
    let store = InstanceStore::new(dirs.instances());
    let running = Running::default();

    let mut table = Vec::new();
    for case in cases
        .split(',')
        .map(str::trim)
        .filter(|case| !case.is_empty())
    {
        let (label, outcome, tail) = run_case(&dirs, &store, &running, case, shots.as_ref()).await;
        let mark = if outcome.ok() { "ok  " } else { "FAIL" };
        println!("{mark} {label:<34} {outcome}");
        if !outcome.ok() {
            for line in &tail {
                println!("       | {line}");
            }
        }
        table.push((label, outcome));
    }

    println!("\n=== итог ===");
    for (label, outcome) in &table {
        let mark = if outcome.ok() { "ok  " } else { "FAIL" };
        println!("{mark} {label:<34} {outcome}");
    }
    let failed = table.iter().filter(|(_, outcome)| !outcome.ok()).count();
    assert_eq!(failed, 0, "не запустились: {failed} из {}", table.len());
}

/// Один случай: инстанс, запуск, ожидание меню, остановка. Возвращает подпись, итог и хвост
/// лога (для разбора падений).
async fn run_case(
    dirs: &Dirs,
    store: &InstanceStore,
    running: &Running,
    case: &str,
    shots: Option<&PathBuf>,
) -> (String, Outcome, Vec<String>) {
    let mut parts = case.split(':');
    let mc = parts.next().unwrap_or_default().to_string();
    let loader = match resolve_loader(dirs, &mc, parts.next(), parts.next()).await {
        Ok(loader) => loader,
        Err(err) => return (case.to_string(), Outcome::Failed(err), Vec::new()),
    };
    let label = match &loader {
        Loader::Vanilla => mc.clone(),
        Loader::Fabric { version } => format!("{mc} fabric {version}"),
        Loader::NeoForge { version } => format!("{mc} neoforge {version}"),
        Loader::Forge { version } => format!("{mc} forge {version}"),
    };
    // Тот же случай второй раз — та же сборка: так проверяется и повторный запуск, и правки
    // её настроек руками.
    let existing = store
        .list()
        .ok()
        .and_then(|list| list.into_iter().find(|instance| instance.name == label));
    let player = std::env::var_os("EFFORTLAUNCHER_SMOKE_PLAYER").is_some();
    let instance = match existing
        .map_or_else(|| store.create(&label, &mc, loader, player), Ok)
        .and_then(|instance| store.set_player(&instance.id, player))
    {
        Ok(instance) => instance,
        Err(err) => return (label, Outcome::Failed(err.to_string()), Vec::new()),
    };

    let (sender, mut events) = tokio::sync::mpsc::unbounded_channel();
    let sink: EventSink = Arc::new(move |event| {
        let _ = sender.send(event);
    });
    let request = Request {
        game_dir: store.game_dir(&instance),
        natives_dir: store.natives_dir(&instance),
        account: Account {
            player_name: "Smoke".into(),
            uuid: "5a0e5a0e5a0e5a0e5a0e5a0e5a0e5a0e".into(),
            access_token: "0".into(),
            user_type: "legacy".into(),
            demo: false,
            auth_server: None,
        },
        java: JavaSettings {
            jvm_args: std::env::var("EFFORTLAUNCHER_SMOKE_JVM").unwrap_or_default(),
            ..JavaSettings::default()
        },
        tidy_game_folder: true,
        accent: "#4ee38a".into(),
        instance: instance.clone(),
    };
    if let Err(err) = launch(dirs, request, running, sink).await {
        return (label, Outcome::Failed(err.to_string()), Vec::new());
    }

    let started = Instant::now();
    let mut tail = VecDeque::new();
    // Ошибка в логе — тишина после неё уже не «старая версия молчит», а зависание
    // (например, окно с ошибкой от Forge).
    let mut saw_error = false;
    let outcome = loop {
        let left = BOOT_LIMIT.saturating_sub(started.elapsed());
        match tokio::time::timeout(left.min(QUIET_ALIVE), events.recv()).await {
            Ok(Some(Event::Output(line))) => {
                if READY.iter().any(|marker| line.line.contains(marker)) {
                    break Outcome::Ready(started.elapsed());
                }
                saw_error |= line.line.contains("ERROR") || line.line.contains("Exception");
                if tail.len() == 30 {
                    tail.pop_front();
                }
                tail.push_back(line.line);
            }
            Ok(Some(Event::Status(StatusEvent {
                status: Status::Exited { code },
                ..
            }))) => break Outcome::Exited(code),
            Ok(Some(Event::Status(_) | Event::Crash(_))) => {}
            Ok(None) => break Outcome::Exited(None),
            // Тишина: у старых версий это нормально — главное, что процесс жив.
            Err(_) if started.elapsed() >= QUIET_ALIVE && tail.len() < 30 && !saw_error => {
                break Outcome::Alive;
            }
            Err(_) if started.elapsed() >= BOOT_LIMIT => break Outcome::Timeout,
            Err(_) => {}
        }
    };

    if let (true, Some(dir)) = (outcome.ok(), shots) {
        // Меню дорисовывается после загрузки — даём пару секунд.
        tokio::time::sleep(Duration::from_secs(4)).await;
        let file = dir.join(format!("{}.png", instance.id));
        let _ = tokio::process::Command::new("grim")
            .arg(&file)
            .status()
            .await;
    }
    if !matches!(outcome, Outcome::Exited(_)) {
        // Ждём, пока закроется (зависшую — завершит сам `launch`): следующая игра не должна
        // делить с ней видеокарту, а после теста не должно оставаться процессов.
        running.stop(&instance.id);
        let _ = tokio::time::timeout(STOP_GRACE + Duration::from_secs(10), async {
            while let Some(event) = events.recv().await {
                if let Event::Status(StatusEvent {
                    status: Status::Exited { .. },
                    ..
                }) = event
                {
                    break;
                }
            }
        })
        .await;
    }
    (label, outcome, tail.into())
}

/// Ядро случая: `fabric`, `forge`, `neoForge` и, если не указана, свежая стабильная версия.
async fn resolve_loader(
    dirs: &Dirs,
    mc: &str,
    kind: Option<&str>,
    version: Option<&str>,
) -> std::result::Result<Loader, String> {
    let kind = match kind {
        None => return Ok(Loader::Vanilla),
        Some("fabric") => LoaderKind::Fabric,
        Some("forge") => LoaderKind::Forge,
        Some("neoForge" | "neoforge") => LoaderKind::NeoForge,
        Some(other) => return Err(format!("нет такого ядра: {other}")),
    };
    let version = match version {
        Some(version) => version.to_string(),
        None => {
            let client = net::http_client().map_err(|err| err.to_string())?;
            let list = loader::versions(&client, dirs, kind, mc)
                .await
                .map_err(|err| err.to_string())?;
            let pick = list.iter().find(|version| version.stable).or(list.first());
            pick.ok_or(format!("у ядра нет версий для {mc}"))?
                .version
                .clone()
        }
    };
    Ok(match kind {
        LoaderKind::Fabric => Loader::Fabric { version },
        LoaderKind::Forge => Loader::Forge { version },
        LoaderKind::NeoForge => Loader::NeoForge { version },
    })
}
