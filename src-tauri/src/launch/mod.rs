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
//! Куда писать лог, решает вызывающий (параметр `log`), поэтому модуль не зависит от Tauri.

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

/// Имя события, под которым строки лога уходят во фронтенд.
pub const LOG_EVENT: &str = "launch-log";

/// Память для игры, пока её нельзя настроить (настройки инстанса — этап 4).
/// Столько же по умолчанию даёт официальный лаунчер.
const DEFAULT_MEMORY_MB: u32 = 2048;
const PARALLEL_DOWNLOADS: usize = 16;

/// Откуда пришла строка: от самого лаунчера или из вывода игры.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Launcher,
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub instance_id: String,
    pub stream: LogStream,
    /// Уровень из лога игры (INFO, WARN…), если его удалось понять.
    pub level: Option<Level>,
    pub line: String,
}

/// Куда отправлять строки лога. `Arc` — потому что вывод игры читает фоновая задача,
/// которая живёт дольше, чем вызов `launch`.
pub type LogSink = Arc<dyn Fn(LogLine) + Send + Sync>;

/// Инстансы, которые сейчас готовятся к запуску или играют. Один и тот же инстанс
/// дважды не запускается: две игры в одной папке мешают друг другу (общие настройки,
/// занятые миры). Клоны смотрят на один и тот же список.
#[derive(Debug, Clone, Default)]
pub struct Running(Arc<Mutex<HashSet<String>>>);

impl Running {
    fn claim(&self, instance: &Instance) -> Result<RunningGuard> {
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
struct RunningGuard {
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
/// дальше его вывод идёт в `log` из фоновой задачи, а в конце — строка о том, как игра
/// завершилась.
pub async fn launch(dirs: &Dirs, request: Request, running: &Running, log: LogSink) -> Result<()> {
    let guard = running.claim(&request.instance)?;
    let Request {
        instance,
        game_dir,
        natives_dir,
        account,
    } = request;
    let say = |line: String| {
        log(LogLine {
            instance_id: instance.id.clone(),
            stream: LogStream::Launcher,
            level: None,
            line,
        })
    };

    say(format!(
        "Готовлю Minecraft {} для «{}»{}",
        instance.mc_version,
        instance.name,
        if account.demo {
            ", демо-режим"
        } else {
            ""
        }
    ));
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
    let java = java::ensure(&client, dirs, &env, component, reporter("Java", &say)).await?;
    say(format!("Java {major}: {}", java.display()));

    let game_files = files::game_files(&meta, &env, dirs)?;
    let asset_index = files::asset_index(&client, dirs, &meta).await?;
    let mut downloads = game_files.downloads;
    downloads.extend(files::asset_downloads(&asset_index, dirs)?);
    net::download_all(
        &client,
        downloads,
        PARALLEL_DOWNLOADS,
        reporter("Файлы игры", &say),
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

    // Командную строку целиком в лог не пишем: в ней токен входа.
    let mut child = tokio::process::Command::new(&java)
        .args(&arguments)
        .current_dir(&paths.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| AppError::Launch(format!("{}: {err}", java.display())))?;
    say(format!(
        "Игра запущена: память до {DEFAULT_MEMORY_MB} МБ, папка {}",
        paths.game_dir.display()
    ));

    let stdout = child.stdout.take().expect("stdout перехвачен выше");
    let stderr = child.stderr.take().expect("stderr перехвачен выше");
    let id = instance.id;
    tokio::spawn(async move {
        // Инстанс считается запущенным, пока жива эта задача.
        let _guard = guard;
        let (_, _, status) = tokio::join!(
            forward(stdout, LogStream::Stdout, &id, &log),
            forward(stderr, LogStream::Stderr, &id, &log),
            child.wait(),
        );
        let line = match status {
            Ok(status) if status.success() => "Игра закрылась".to_string(),
            Ok(status) => match status.code() {
                Some(code) => format!("Игра завершилась с ошибкой, код {code}"),
                // На Linux так бывает, если процесс убили сигналом.
                None => "Игру остановили извне".to_string(),
            },
            Err(err) => format!("Не удалось дождаться завершения игры: {err}"),
        };
        log(LogLine {
            instance_id: id,
            stream: LogStream::Launcher,
            level: None,
            line,
        });
    });
    Ok(())
}

/// Читает вывод игры построчно и отправляет в лог. Строки читаются как байты: на Windows
/// Java может писать не в UTF-8, и строгое чтение оборвалось бы на первой же такой строке.
async fn forward(
    output: impl AsyncRead + Unpin,
    stream: LogStream,
    instance_id: &str,
    log: &LogSink,
) {
    let send = |parsed: Parsed| {
        log(LogLine {
            instance_id: instance_id.to_string(),
            stream,
            level: parsed.level,
            line: parsed.text,
        })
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

/// Сообщает о ходе загрузки не на каждый файл (их тысячи), а раз в 10%.
fn reporter<'a>(label: &'a str, say: &'a impl Fn(String)) -> impl FnMut(Progress) + 'a {
    let mut last_step = None;
    move |progress: Progress| {
        if progress.total_files == 0 {
            say(format!("{label}: всё уже скачано"));
            return;
        }
        let step = progress.done_files * 10 / progress.total_files;
        if last_step != Some(step) {
            last_step = Some(step);
            say(format!(
                "{label}: {} из {} файлов, {} из {} МБ",
                progress.done_files,
                progress.total_files,
                megabytes(progress.done_bytes),
                megabytes(progress.total_bytes)
            ));
        }
    }
}

fn megabytes(bytes: u64) -> u64 {
    (bytes + 512 * 1024) / (1024 * 1024)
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
        let sink: LogSink = {
            let lines = Arc::clone(&lines);
            Arc::new(move |line| lines.lock().unwrap().push(line))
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
    fn download_progress_is_reported_every_ten_percent() {
        let said = RefCell::new(Vec::new());
        let say = |line: String| said.borrow_mut().push(line);
        let mut report = reporter("Файлы", &say);

        for done in 0..=200 {
            report(Progress {
                done_files: done,
                total_files: 200,
                done_bytes: done as u64 * 1024 * 1024,
                total_bytes: 200 * 1024 * 1024,
            });
        }
        let said_now = said.borrow().clone();
        assert_eq!(said_now.len(), 11, "0%, 10%, …, 100%: {said_now:?}");
        assert_eq!(said_now[0], "Файлы: 0 из 200 файлов, 0 из 200 МБ");
        assert_eq!(said_now[10], "Файлы: 200 из 200 файлов, 200 из 200 МБ");

        report(Progress::default());
        assert_eq!(said.borrow().last().unwrap(), "Файлы: всё уже скачано");
    }

    #[test]
    fn log_line_json_matches_the_frontend_types() {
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
        let plain = LogLine {
            level: None,
            ..line
        };
        assert!(
            serde_json::to_string(&plain)
                .unwrap()
                .contains(r#""level":null"#)
        );
    }
}
