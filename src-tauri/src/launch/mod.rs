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
pub mod log4j;

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

use crate::auth::Account;
use crate::error::{AppError, Result};
use crate::instances::Instance;
use crate::java;
use crate::net::{self, Progress};
use crate::paths::Dirs;
use crate::versions::{self, files, rules::Env};

use args::LaunchPaths;
use log4j::{Level, LogParser, Parsed};

/// Имена событий, под которыми всё это уходит во фронтенд.
pub const LOG_EVENT: &str = "launch-log";
pub const STATUS_EVENT: &str = "launch-status";

/// Память для игры, пока её нельзя настроить (настройки инстанса — этап 4).
/// Столько же по умолчанию даёт официальный лаунчер.
const DEFAULT_MEMORY_MB: u32 = 2048;
const PARALLEL_DOWNLOADS: usize = 16;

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
    /// Игра закрылась. `code: None` — процесс остановили извне (на Linux — сигналом).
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
}

/// Куда отправлять события. `Arc` — потому что вывод игры читает фоновая задача,
/// которая живёт дольше, чем вызов `launch`.
pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// Инстансы, которые сейчас готовятся к запуску или играют. Один и тот же инстанс
/// дважды не запускается: две игры в одной папке мешают друг другу (общие настройки,
/// занятые миры). Клоны смотрят на один и тот же список.
#[derive(Debug, Clone, Default)]
pub struct Running(Arc<Mutex<HashSet<String>>>);

impl Running {
    pub fn claim(&self, instance: &Instance) -> Result<RunningGuard> {
        let mut ids = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !ids.insert(instance.id.clone()) {
            return Err(AppError::AlreadyRunning(instance.name.clone()));
        }
        Ok(RunningGuard {
            running: self.clone(),
            id: instance.id.clone(),
        })
    }
}

/// Пока жив — инстанс считается запущенным. Сам убирает отметку, когда игра закрылась
/// или подготовка сорвалась с ошибкой.
pub struct RunningGuard {
    running: Running,
    id: String,
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.running
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.id);
    }
}

/// Что запускать и от чьего имени.
pub struct Request {
    pub instance: Instance,
    /// Папка игры инстанса — то, что у обычного лаунчера называется `.minecraft`.
    pub game_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub account: Account,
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
        instance,
        game_dir,
        natives_dir,
        account,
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

    // У совсем старых версий нужная Java не указана — им подходит Java 8.
    let (component, major) = meta
        .java_version
        .as_ref()
        .map_or((java::LEGACY_COMPONENT, 8), |java| {
            (java.component.as_str(), java.major_version)
        });
    let java = java::ensure(
        &client,
        dirs,
        &env,
        component,
        progress(Stage::Java, &report),
    )
    .await?;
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
            files::extract_natives(&natives, &natives_dir)?;
            files::place_legacy_assets(&asset_index, &index_id, &dirs, &game_dir)
        })
        .await
        .map_err(|err| AppError::Launch(err.to_string()))??
    };

    let paths = LaunchPaths {
        game_dir,
        assets_root: dirs.assets(),
        game_assets,
        natives_dir,
        libraries_dir: dirs.libraries(),
        classpath: game_files.classpath,
        log_config: game_files.log_config,
    };
    let arguments = args::build(&meta, &env, &account, &paths, DEFAULT_MEMORY_MB);

    // Командную строку целиком никуда не отправляем: в ней токен входа.
    let mut child = tokio::process::Command::new(&java)
        .args(&arguments)
        .current_dir(&paths.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| AppError::Launch(format!("{}: {err}", java.display())))?;
    report(Status::Started {
        memory_mb: DEFAULT_MEMORY_MB,
        game_dir: paths.game_dir.display().to_string(),
    });

    let stdout = child.stdout.take().expect("stdout перехвачен выше");
    let stderr = child.stderr.take().expect("stderr перехвачен выше");
    let id = instance.id;
    tokio::spawn(async move {
        // Инстанс считается запущенным, пока жива эта задача.
        let _guard = guard;
        let (_, _, exit) = tokio::join!(
            forward(stdout, LogStream::Stdout, &id, &events),
            forward(stderr, LogStream::Stderr, &id, &events),
            child.wait(),
        );
        let status = match exit {
            Ok(exit) => Status::Exited { code: exit.code() },
            Err(err) => Status::Lost {
                detail: err.to_string(),
            },
        };
        events(Event::Status(StatusEvent {
            instance_id: id,
            status,
        }));
    });
    Ok(())
}

/// Читает вывод игры построчно и отправляет в лог. Строки читаются как байты: на Windows
/// Java может писать не в UTF-8, и строгое чтение оборвалось бы на первой же такой строке.
async fn forward(
    output: impl AsyncRead + Unpin,
    stream: LogStream,
    instance_id: &str,
    events: &EventSink,
) {
    let send = |parsed: Parsed| {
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

    fn instance() -> Instance {
        Instance {
            id: "мир".to_string(),
            name: "Мир".to_string(),
            mc_version: "1.21.4".to_string(),
            created_at: 0,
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
            })
        };

        forward(output, LogStream::Stdout, "мир", &sink).await;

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
}
