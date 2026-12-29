//! Запуск игры: подготовить файлы, собрать командную строку, стартовать процесс и
//! передавать его вывод в лог.
//!
//! По шагам:
//! 1. описание версии от Mojang (`versions`);
//! 2. нужная этой версии Java (`java`) — качается один раз;
//! 3. библиотеки, client.jar и ассеты (`versions::files` + `net`) — тоже один раз, дальше
//!    только быстрая сверка размеров;
//! 4. распаковка нативных библиотек и ассетов для старых версий;
//! 5. командная строка (`args`) и сам процесс; его вывод разбирает `log4j`.
//!
//! О ходе запуска модуль сообщает событиями (`Event`): статусы с данными, а не готовые фразы —
//! текст на нужном языке собирает интерфейс. Куда отправлять события, решает вызывающий
//! (параметр `events`), поэтому модуль не зависит от Tauri.

pub mod args;
#[cfg(debug_assertions)]
mod injector;
pub mod log4j;
#[cfg(test)]
mod smoke;
pub mod tuning;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Child;
use tokio::sync::Notify;

use crate::auth::Account;
use crate::crash;
use crate::error::{AppError, Result};
use crate::instances::{Instance, tidy};
use crate::java;
use crate::net::{self, Progress};
use crate::paths::Dirs;
use crate::settings::JavaSettings;
use crate::versions::{self, files, rules::Env};

use args::LaunchPaths;
use log4j::{Level, LogParser, Parsed};

/// Имена событий, под которыми всё это уходит во фронтенд.
pub const LOG_EVENT: &str = "launch-log";
pub const STATUS_EVENT: &str = "launch-status";
/// Разбор падения игры (`CrashEvent`) — приходит раньше статуса «закрылась с ошибкой».
pub const CRASH_EVENT: &str = "launch-crash";

const PARALLEL_DOWNLOADS: usize = 16;
/// Сколько ждать, пока игра закроется сама после просьбы «остановить», прежде чем
/// завершить процесс силой. Сохранение большого мира занимает секунды, не больше.
const STOP_GRACE: Duration = Duration::from_secs(15);

/// Строка из вывода игры.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub instance_id: String,
    pub stream: LogStream,
    /// Уровень из лога игры (INFO, WARN…), если его удалось понять.
    pub level: Option<Level>,
    pub line: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Stdout,
    Stderr,
}

/// Что сейчас происходит с запуском инстанса.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEvent {
    pub instance_id: String,
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Status {
    /// Начали готовиться к запуску.
    Preparing {
        version: String,
        demo: bool,
    },
    /// Идёт загрузка; приходит на каждый новый процент. `total_files == 0` — всё уже скачано.
    Downloading {
        stage: Stage,
        done_files: usize,
        total_files: usize,
        done_bytes: u64,
        total_bytes: u64,
    },
    JavaReady {
        major: u32,
        path: String,
    },
    Started {
        memory_mb: u32,
        game_dir: String,
    },
    /// Ядро (NeoForge) готовит игру своими процессорами — шаг из всех; один раз.
    InstallingLoader {
        step: usize,
        total: usize,
    },
    /// Игру попросили остановить: она сохраняет мир и закрывается.
    Stopping,
    /// Игра закрылась. `code: None` — её остановили: кнопкой в лаунчере или извне
    /// (на Linux — сигналом).
    Exited {
        code: Option<i32>,
    },
    /// Не удалось дождаться завершения процесса.
    Lost {
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Java,
    Game,
}

pub enum Event {
    Status(StatusEvent),
    Output(LogLine),
    Crash(CrashEvent),
}

/// Игра упала — что лаунчер понял о причине.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashEvent {
    pub instance_id: String,
    pub report: crash::CrashReport,
}

/// Куда отправлять события. `Arc` — потому что вывод игры читает фоновая задача,
/// которая живёт дольше, чем вызов `launch`.
pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// Инстансы, которые сейчас готовятся к запуску или играют, — у каждого свой сигнал
/// «остановить». Один и тот же инстанс дважды не запускается: две игры в одной папке
/// мешают друг другу (общие настройки, занятые миры). Клоны смотрят на один и тот же список.
#[derive(Debug, Clone, Default)]
pub struct Running(Arc<Mutex<HashMap<String, Arc<Notify>>>>);

impl Running {
    pub fn claim(&self, instance: &Instance) -> Result<RunningGuard> {
        let mut ids = self.lock();
        if ids.contains_key(&instance.id) {
            return Err(AppError::AlreadyRunning(instance.name.clone()));
        }
        let stop = Arc::new(Notify::new());
        ids.insert(instance.id.clone(), Arc::clone(&stop));
        Ok(RunningGuard {
            running: self.clone(),
            id: instance.id.clone(),
            stop,
        })
    }

    /// Просит остановить игру инстанса. `false` — он и не запущен. Если игра ещё
    /// готовится, она остановится сразу, как только запустится.
    pub fn stop(&self, id: &str) -> bool {
        match self.lock().get(id) {
            Some(stop) => {
                stop.notify_one();
                true
            }
            None => false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Notify>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Пока жив — инстанс считается запущенным. Сам убирает отметку, когда игра закрылась
/// или подготовка сорвалась с ошибкой.
pub struct RunningGuard {
    running: Running,
    id: String,
    stop: Arc<Notify>,
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.running.lock().remove(&self.id);
    }
}

/// Что запускать и от чьего имени.
pub struct Request {
    /// Сразу зайти в мир друга (комната «играть вместе»).
    pub server: Option<std::net::SocketAddrV4>,
    pub instance: Instance,
    /// Папка игры инстанса — то, что у обычного лаунчера называется `.minecraft`.
    pub game_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub account: Account,
    /// Память, своя Java и аргументы Java — из настроек.
    pub java: JavaSettings,
    /// Навести порядок в папке игры до запуска и после (`instances::tidy`).
    pub tidy_game_folder: bool,
}

/// Готовит всё нужное и запускает игру. Возвращается, как только процесс стартовал:
/// дальше его вывод идёт в `events` из фоновой задачи, а в конце — `Status::Exited`.
pub async fn launch(
    dirs: &Dirs,
    request: Request,
    running: &Running,
    events: EventSink,
) -> Result<()> {
    let guard = running.claim(&request.instance)?;
    let Request {
        server,
        instance,
        game_dir,
        natives_dir,
        account,
        java: java_settings,
        tidy_game_folder,
    } = request;
    let report = |status: Status| {
        events(Event::Status(StatusEvent {
            instance_id: instance.id.clone(),
            status,
        }))
    };

    report(Status::Preparing {
        version: instance.mc_version.clone(),
        demo: account.demo,
    });
    let client = net::http_client()?;
    let env = Env::current();
    let meta = versions::meta(&client, dirs, &instance.mc_version).await?;
    // Ядро (Fabric…) — свой главный класс, библиотеки и аргументы поверх ванильных.
    let meta =
        match versions::loader::profile(&client, dirs, &instance.loader, &instance.mc_version)
            .await?
        {
            Some(profile) => versions::loader::apply(meta, profile),
            None => meta,
        };
    // Нужна ли игре программа, которой нет, — говорим сразу, до долгих загрузок.
    check_system_tools(&meta)?;

    // У совсем старых версий нужная Java не указана — им подходит Java 8.
    let (component, major) = meta
        .java_version
        .as_ref()
        .map_or((java::LEGACY_COMPONENT, 8), |java| {
            (java.component.as_str(), java.major_version)
        });
    // Своя Java из настроек — как есть (если она подходит этой версии, решает человек);
    // иначе ровно та, что нужна версии, от Mojang.
    let java = match java_settings.custom_path() {
        Some(custom) => {
            let custom = java::game_java(Path::new(custom));
            if !custom.is_file() {
                return Err(AppError::Invalid(format!(
                    "своя Java не найдена: {} — поправь путь в настройках или выбери Java от Mojang",
                    custom.display()
                )));
            }
            custom
        }
        None => {
            java::ensure(
                &client,
                dirs,
                &env,
                component,
                progress(Stage::Java, &report),
            )
            .await?
        }
    };
    report(Status::JavaReady {
        major,
        path: java.display().to_string(),
    });

    let game_files = files::game_files(&meta, &env, dirs)?;
    let asset_index = files::asset_index(&client, dirs, &meta).await?;
    let mut downloads = game_files.downloads;
    downloads.extend(files::asset_downloads(&asset_index, dirs)?);
    net::download_all(
        &client,
        downloads,
        PARALLEL_DOWNLOADS,
        progress(Stage::Game, &report),
    )
    .await?;

    // NeoForge готовит игру своими процессорами — после загрузок (им нужны client.jar и
    // Java) и один раз: дальше стоит отметка.
    versions::loader::install(
        &client,
        dirs,
        &instance.loader,
        &instance.mc_version,
        &java,
        &dirs.client_jar(&meta.id)?,
        |step, total| report(Status::InstallingLoader { step, total }),
    )
    .await?;

    // Распаковка и копирование — много мелкой работы с диском. Уводим её с потоков,
    // которые обслуживают сеть и окно.
    let game_assets = {
        let dirs = dirs.clone();
        let natives = game_files.natives;
        let natives_dir = natives_dir.clone();
        let game_dir = game_dir.clone();
        let index_id = meta.asset_index.id.clone();
        tokio::task::spawn_blocking(move || {
            std::fs::create_dir_all(&game_dir)?;
            tidy::apply(&game_dir, tidy_game_folder);
            files::extract_natives(&natives, &natives_dir)?;
            files::place_legacy_assets(&asset_index, &index_id, &dirs, &game_dir)
        })
        .await
        .map_err(|err| AppError::Launch(err.to_string()))??
    };

    // Сторонний сервер входа (Ely.by в отладочной сборке) — к игре подключается authlib-injector.
    let java_agent = match &account.auth_server {
        Some(server) => Some(java_agent(&client, dirs, server).await?),
        None => None,
    };

    // Свои аргументы — последними: если они спорят с нашими, Java слушает последние.
    let own_arguments = java_settings.extra_args();
    // Какая Java за своим путём, мы не знаем — ей ничего не добавляем.
    let mut extra_jvm_args = if java_settings.auto_tune && java_settings.custom_path().is_none() {
        tuning::arguments(&instance.loader, major, &own_arguments)
    } else {
        Vec::new()
    };
    extra_jvm_args.extend(own_arguments);

    let paths = LaunchPaths {
        game_dir,
        assets_root: dirs.assets(),
        game_assets,
        natives_dir,
        libraries_dir: dirs.libraries(),
        classpath: game_files.classpath,
        log_config: game_files.log_config,
        java_agent,
        extra_jvm_args,
    };
    let mut arguments = args::build(&meta, &env, &account, &paths, java_settings.memory_mb);
    if let Some(server) = server {
        arguments.extend(crate::room::game_args(&instance.mc_version, server));
    }

    // Командную строку целиком никуда не отправляем: в ней токен входа.
    let mut command = tokio::process::Command::new(&java);
    command
        .args(&arguments)
        .current_dir(&paths.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    if prefers_xwayland(
        &instance.loader,
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var_os("DISPLAY").is_some(),
    ) {
        // GLFW 3.4 (ранний экран) берёт Wayland, если так говорят XDG_SESSION_TYPE и
        // WAYLAND_DISPLAY, а SDL (окно самой игры с 26.x) — ещё и по SDL_VIDEO_DRIVER.
        // Поправляем все, только для игры.
        command
            .env("XDG_SESSION_TYPE", "x11")
            .env("SDL_VIDEO_DRIVER", "x11")
            .env_remove("WAYLAND_DISPLAY");
    }
    let mut child = command
        .spawn()
        .map_err(|err| AppError::Launch(format!("{}: {err}", java.display())))?;
    report(Status::Started {
        memory_mb: java_settings.memory_mb,
        game_dir: paths.game_dir.display().to_string(),
    });

    let stdout = child.stdout.take().expect("stdout перехвачен выше");
    let stderr = child.stderr.take().expect("stderr перехвачен выше");
    // Для разбора падения: что было в выводе, когда стартовали, на чём играли.
    let started = std::time::SystemTime::now();
    let tail = crash::Tail::default();
    let id = instance.id;
    let loader = instance.loader;
    let mc_version = instance.mc_version;
    let memory_mb = java_settings.memory_mb;
    let game_dir = paths.game_dir;
    tokio::spawn(async move {
        // Инстанс считается запущенным, пока жива эта задача.
        let stop = Arc::clone(&guard.stop);
        let _guard = guard;
        let stopping = || {
            events(Event::Status(StatusEvent {
                instance_id: id.clone(),
                status: Status::Stopping,
            }))
        };
        let (_, _, exit) = tokio::join!(
            forward(stdout, LogStream::Stdout, &id, &events, &tail),
            forward(stderr, LogStream::Stderr, &id, &events, &tail),
            wait_or_stop(&mut child, &stop, STOP_GRACE, stopping),
        );
        let status = match exit {
            Ok(code) => Status::Exited { code },
            Err(err) => Status::Lost {
                detail: err.to_string(),
            },
        };
        // Упала (код не 0; None — остановили мы) — разбираем, почему, пока отчёты свежие.
        // Раньше уборки: она чистит старые логи, а разбору нужен свежий вывод.
        if let Status::Exited { code: Some(code) } = status
            && code != 0
        {
            let output = tail.lines();
            let dir = game_dir.clone();
            let analysis = tokio::task::spawn_blocking(move || {
                let context = crash::Context {
                    game_dir: &dir,
                    loader: &loader,
                    mc_version: &mc_version,
                    memory_mb,
                    started,
                };
                crash::analyze(Some(code), &output, &context)
            })
            .await;
            if let Ok(report) = analysis {
                events(Event::Crash(CrashEvent {
                    instance_id: id.clone(),
                    report,
                }));
            }
        }
        // Игра за время работы завела свои папки и логи — прибираем и их (на Windows
        // спрятать можно только то, что уже есть).
        let _ = tokio::task::spawn_blocking(move || tidy::apply(&game_dir, tidy_game_folder)).await;
        events(Event::Status(StatusEvent {
            instance_id: id,
            status,
        }));
    });
    Ok(())
}

/// Ранний экран загрузки Forge и NeoForge (FML early display — своё окно, пока грузятся
/// моды) на нативном Wayland падает: его поток отрисовки не получает контекст OpenGL
/// («There is no OpenGL context current in the current thread»), и игра закрывается ещё до
/// меню — с модами и без. Проверено на Forge 26.2 и NeoForge 26.3 (окно игры с 26.x — SDL,
/// оно идёт на Wayland). Через XWayland оба работают: туда их и отправляем, если X-сервер
/// есть. Старые версии и так шли через X11 — им это ничего не меняет.
#[cfg(any(target_os = "linux", test))]
fn prefers_xwayland(loader: &crate::instances::Loader, wayland: bool, x11: bool) -> bool {
    use crate::instances::Loader;
    wayland && x11 && matches!(loader, Loader::Forge { .. } | Loader::NeoForge { .. })
}

/// LWJGL 2 (Minecraft 1.12.2 и старше) на Linux узнаёт режимы экрана у программы `xrandr`.
/// Без неё игра падает при старте с непонятной ошибкой (ArrayIndexOutOfBoundsException в
/// LinuxDisplay) — проверяем заранее и говорим, что поставить.
#[cfg(target_os = "linux")]
fn check_system_tools(meta: &versions::meta::VersionMeta) -> Result<()> {
    if uses_lwjgl2(meta) && !on_path("xrandr", std::env::var_os("PATH")) {
        return Err(AppError::NeedsXrandr);
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn check_system_tools(_meta: &versions::meta::VersionMeta) -> Result<()> {
    Ok(())
}

/// LWJGL 2 лежит в группе `org.lwjgl.lwjgl`, LWJGL 3 — в `org.lwjgl`.
#[cfg(any(target_os = "linux", test))]
fn uses_lwjgl2(meta: &versions::meta::VersionMeta) -> bool {
    meta.libraries
        .iter()
        .any(|library| library.name.starts_with("org.lwjgl.lwjgl:lwjgl:"))
}

/// Есть ли программа в одной из папок `PATH`.
#[cfg(any(target_os = "linux", test))]
fn on_path(program: &str, path: Option<std::ffi::OsString>) -> bool {
    path.is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// Java-агент для стороннего сервера входа: authlib-injector (только отладочная сборка).
#[cfg(debug_assertions)]
async fn java_agent(client: &reqwest::Client, dirs: &Dirs, server: &str) -> Result<String> {
    injector::agent(client, dirs, server).await
}

#[cfg(not(debug_assertions))]
async fn java_agent(_client: &reqwest::Client, _dirs: &Dirs, _server: &str) -> Result<String> {
    Err(AppError::Unsupported(
        "сторонний сервер входа есть только в отладочной сборке".to_string(),
    ))
}

/// Ждёт, пока игра закроется, и возвращает её код выхода. Попросили остановить —
/// сначала просим игру закрыться по-хорошему (она сохранит мир), а если она не закрылась
/// за `grace` — завершаем процесс силой. Остановленная нами игра — код `None`.
async fn wait_or_stop(
    child: &mut Child,
    stop: &Notify,
    grace: Duration,
    on_stopping: impl Fn(),
) -> io::Result<Option<i32>> {
    tokio::select! {
        exit = child.wait() => return exit.map(|status| status.code()),
        () = stop.notified() => {}
    }
    on_stopping();
    if let Some(pid) = child.id() {
        ask_to_close(pid);
    }
    if tokio::time::timeout(grace, child.wait()).await.is_err() {
        child.kill().await?;
    }
    Ok(None)
}

/// Просит игру закрыться, как если бы человек закрыл её окно.
///
/// Linux и macOS: сигнал SIGTERM. Java на него выполняет «крюки» завершения, и Minecraft
/// останавливает встроенный сервер одиночной игры — мир сохраняется.
#[cfg(unix)]
fn ask_to_close(pid: u32) {
    if let Ok(pid) = libc::pid_t::try_from(pid) {
        // SAFETY: kill только отправляет сигнал процессу по номеру, память не трогает.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
}

/// Windows: SIGTERM нет — шлём окнам игры WM_CLOSE, то же, что нажатие на крестик.
#[cfg(windows)]
fn ask_to_close(pid: u32) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };
    use windows::core::BOOL;

    /// Вызывается для каждого окна верхнего уровня; `pid` — процесс игры.
    unsafe extern "system" fn close_if_ours(window: HWND, pid: LPARAM) -> BOOL {
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut owner)) };
        if owner as isize == pid.0 && unsafe { IsWindowVisible(window) }.as_bool() {
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        // Продолжаем перебор: окон у игры может быть несколько.
        BOOL::from(true)
    }

    let _ = unsafe { EnumWindows(Some(close_if_ours), LPARAM(pid as isize)) };
}

/// Читает вывод игры построчно и отправляет в лог. Строки читаются как байты: на Windows
/// Java может писать не в UTF-8, и строгое чтение оборвалось бы на первой же такой строке.
async fn forward(
    output: impl AsyncRead + Unpin,
    stream: LogStream,
    instance_id: &str,
    events: &EventSink,
    tail: &crash::Tail,
) {
    let send = |parsed: Parsed| {
        tail.push(&parsed.text);
        events(Event::Output(LogLine {
            instance_id: instance_id.to_string(),
            stream,
            level: parsed.level,
            line: parsed.text,
        }))
    };
    let mut reader = BufReader::new(output);
    let mut parser = LogParser::default();
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buffer);
        if let Some(parsed) = parser.push(line.trim_end_matches(['\n', '\r'])) {
            send(parsed);
        }
    }
    if let Some(parsed) = parser.finish() {
        send(parsed);
    }
}

/// Сообщает о ходе загрузки не на каждый файл (их тысячи), а на каждый новый процент:
/// не больше сотни событий на загрузку — интерфейсу хватает, чтобы двигать полоску.
fn progress<'a>(stage: Stage, report: &'a impl Fn(Status)) -> impl FnMut(Progress) + 'a {
    let mut last_percent = None;
    move |progress: Progress| {
        let percent = progress
            .done_files
            .saturating_mul(100)
            .checked_div(progress.total_files)
            .unwrap_or(100);
        if last_percent != Some(percent) {
            last_percent = Some(percent);
            report(Status::Downloading {
                stage,
                done_files: progress.done_files,
                total_files: progress.total_files,
                done_bytes: progress.done_bytes,
                total_bytes: progress.total_bytes,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::instances::Loader;

    fn instance() -> Instance {
        Instance {
            id: "мир".to_string(),
            name: "Мир".to_string(),
            mc_version: "1.21.4".to_string(),
            created_at: 0,
            loader: crate::instances::Loader::Vanilla,
            icon: None,
            description: String::new(),
            memory_mb: None,
            play_seconds: 0,
            last_played: None,
        }
    }

    #[test]
    fn same_instance_cannot_run_twice() {
        let running = Running::default();
        let guard = running.claim(&instance()).unwrap();

        let err = running.claim(&instance()).err().unwrap();
        assert!(
            matches!(err, AppError::AlreadyRunning(ref name) if name == "Мир"),
            "{err}"
        );

        let mut other = instance();
        other.id = "другой".to_string();
        let _other = running.claim(&other).unwrap();

        drop(guard);
        assert!(
            running.claim(&instance()).is_ok(),
            "после закрытия игры можно снова"
        );
    }

    #[tokio::test]
    async fn game_output_becomes_log_lines() {
        let output: &[u8] = b"plain line\r\n\
<log4j:Event logger=\"x\" timestamp=\"1\" level=\"WARN\" thread=\"Render thread\">\n\
  <log4j:Message><![CDATA[careful]]></log4j:Message>\n\
</log4j:Event>\n\
broken \xff bytes\n\
last line without newline";
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink: EventSink = {
            let lines = Arc::clone(&lines);
            Arc::new(move |event| match event {
                Event::Output(line) => lines.lock().unwrap().push(line),
                Event::Status(status) => panic!("лишнее событие: {status:?}"),
                Event::Crash(crash) => panic!("лишнее событие: {crash:?}"),
            })
        };

        let tail = crate::crash::Tail::default();
        forward(output, LogStream::Stdout, "мир", &sink, &tail).await;
        assert!(
            !tail.lines().is_empty(),
            "вывод попадает и в хвост для разбора крашей"
        );

        let lines = lines.lock().unwrap();
        let texts: Vec<_> = lines.iter().map(|line| line.line.as_str()).collect();
        assert_eq!(
            texts,
            [
                "plain line",
                "[Render thread/WARN]: careful",
                "broken \u{fffd} bytes",
                "last line without newline"
            ]
        );
        assert_eq!(lines[1].level, Some(Level::Warn));
        assert!(lines.iter().all(|line| line.instance_id == "мир"));
        assert!(lines.iter().all(|line| line.stream == LogStream::Stdout));
    }

    #[test]
    fn download_progress_is_reported_once_per_percent() {
        let reported = RefCell::new(Vec::new());
        let report = |status: Status| reported.borrow_mut().push(status);
        let mut on_progress = progress(Stage::Game, &report);

        for done in 0..=200 {
            on_progress(Progress {
                done_files: done,
                total_files: 200,
                done_bytes: done as u64,
                total_bytes: 200,
            });
        }
        let reported_now = reported.borrow().clone();
        assert_eq!(reported_now.len(), 101, "0%, 1%, …, 100%");
        assert_eq!(
            reported_now[100],
            Status::Downloading {
                stage: Stage::Game,
                done_files: 200,
                total_files: 200,
                done_bytes: 200,
                total_bytes: 200,
            }
        );

        // Всё уже скачано: одно событие с нулями, интерфейс напишет «всё на месте».
        let reported = RefCell::new(Vec::new());
        let report = |status: Status| reported.borrow_mut().push(status);
        progress(Stage::Java, &report)(Progress::default());
        assert!(matches!(
            reported.borrow()[..],
            [Status::Downloading { total_files: 0, .. }]
        ));
    }

    #[test]
    fn events_json_matches_the_frontend_types() {
        let line = LogLine {
            instance_id: "мир".to_string(),
            stream: LogStream::Stderr,
            level: Some(Level::Error),
            line: "boom".to_string(),
        };
        assert_eq!(
            serde_json::to_string(&line).unwrap(),
            r#"{"instanceId":"мир","stream":"stderr","level":"error","line":"boom"}"#
        );

        let status = StatusEvent {
            instance_id: "мир".to_string(),
            status: Status::Downloading {
                stage: Stage::Java,
                done_files: 1,
                total_files: 2,
                done_bytes: 3,
                total_bytes: 4,
            },
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"instanceId":"мир","status":{"kind":"downloading","stage":"java","doneFiles":1,"totalFiles":2,"doneBytes":3,"totalBytes":4}}"#
        );
        let exited = serde_json::to_value(Status::Exited { code: None }).unwrap();
        assert_eq!(exited, serde_json::json!({"kind": "exited", "code": null}));
    }

    #[test]
    fn stop_reaches_only_a_running_instance() {
        let running = Running::default();
        assert!(!running.stop("никто"), "не запущен — останавливать нечего");
        let guard = running.claim(&instance()).unwrap();
        assert!(running.stop(&instance().id));
        drop(guard);
        assert!(
            !running.stop(&instance().id),
            "игра закрылась — отметки нет"
        );
    }

    /// Запускает «игру»-скрипт, ждёт, пока она скажет `ready` (иначе сигнал прилетел бы
    /// раньше, чем скрипт успел его настроить), и останавливает.
    #[cfg(unix)]
    async fn stopped(script: &str, grace: Duration) -> (Option<i32>, bool, Duration) {
        let mut child = tokio::process::Command::new("sh")
            .args(["-c", &format!("{script}; echo ready; exec sleep 30")])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut ready)
            .await
            .unwrap();
        assert_eq!(ready.trim(), "ready");
        let stop = Notify::new();
        stop.notify_one();
        let reported = std::cell::Cell::new(false);
        let started = std::time::Instant::now();
        let code = wait_or_stop(&mut child, &stop, grace, || reported.set(true))
            .await
            .unwrap();
        (code, reported.get(), started.elapsed())
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stopped_game_is_asked_to_close_first() {
        // Послушная «игра» закрывается от SIGTERM сразу, ждать до конца отсрочки не нужно.
        let (code, reported, took) = stopped("true", Duration::from_secs(10)).await;
        assert_eq!(code, None);
        assert!(reported, "интерфейсу сообщили, что игра закрывается");
        assert!(took < Duration::from_secs(5), "{took:?}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stubborn_game_is_killed_after_the_grace_period() {
        // Эта «игра» SIGTERM не слушает — после отсрочки процесс завершается силой.
        let (code, _, took) = stopped("trap '' TERM", Duration::from_millis(300)).await;
        assert_eq!(code, None);
        assert!(
            took >= Duration::from_millis(300) && took < Duration::from_secs(5),
            "{took:?}"
        );
    }

    #[tokio::test]
    async fn game_that_closes_by_itself_keeps_its_code() {
        #[cfg(unix)]
        let mut child = tokio::process::Command::new("sh")
            .args(["-c", "exit 3"])
            .spawn()
            .unwrap();
        #[cfg(windows)]
        let mut child = tokio::process::Command::new("cmd")
            .args(["/C", "exit 3"])
            .spawn()
            .unwrap();
        let code = wait_or_stop(&mut child, &Notify::new(), Duration::from_secs(1), || {})
            .await
            .unwrap();
        assert_eq!(code, Some(3));
    }

    #[test]
    fn old_versions_need_xrandr() {
        use crate::versions::fixtures;

        let modern = fixtures::modern();
        assert!(!uses_lwjgl2(&modern), "LWJGL 3 xrandr не нужен");
        let mut old = fixtures::modern();
        old.libraries[0].name = "org.lwjgl.lwjgl:lwjgl:2.9.4-nightly-20150209".to_string();
        assert!(uses_lwjgl2(&old));

        let tmp = tempfile::tempdir().unwrap();
        assert!(!on_path("xrandr", Some(tmp.path().into())));
        std::fs::write(tmp.path().join("xrandr"), b"").unwrap();
        assert!(on_path("xrandr", Some(tmp.path().into())));
        assert!(!on_path("xrandr", None));
    }

    #[test]
    fn forge_and_neoforge_go_through_xwayland_on_wayland() {
        let forge = Loader::Forge {
            version: "65.1.5".to_string(),
        };
        assert!(prefers_xwayland(&forge, true, true));
        assert!(
            !prefers_xwayland(&forge, true, false),
            "без X-сервера — как есть"
        );
        assert!(
            !prefers_xwayland(&forge, false, true),
            "на X11 менять нечего"
        );
        let neoforge = Loader::NeoForge {
            version: "26.3.0.103".to_string(),
        };
        assert!(prefers_xwayland(&neoforge, true, true));
        assert!(!prefers_xwayland(&Loader::Vanilla, true, true));
        let fabric = Loader::Fabric {
            version: "0.20.1".to_string(),
        };
        assert!(!prefers_xwayland(&fabric, true, true));
    }
}
