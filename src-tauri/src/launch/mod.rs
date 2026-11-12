//! Запуск игры: сборка командной строки, старт процесса, захват stdout/stderr.
//!
//! Пока `launch` только готовит всё нужное (файлы версии, ассеты, Java) и рассказывает об этом
//! в лог. Сам процесс игры появится следующим шагом.
//!
//! Куда писать лог и прогресс, решает вызывающий (параметры `log` и `progress`),
//! поэтому модуль не зависит от Tauri.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;

use crate::download::PrepareEvent;
use crate::error::{AppError, Result};
use crate::instances::Instance;
use crate::java::{self, JavaStore};
use crate::versions::VersionStore;

/// Имя события, под которым строки лога уходят во фронтенд.
pub const LOG_EVENT: &str = "launch-log";
/// Имя события с ходом скачивания — по нему окно рисует полосу прогресса.
pub const PROGRESS_EVENT: &str = "launch-progress";

/// Откуда пришла строка: от самого лаунчера или из вывода игры.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Launcher,
    // Понадобятся, когда появится процесс игры.
    #[allow(dead_code)]
    Stdout,
    #[allow(dead_code)]
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub instance_id: String,
    pub stream: LogStream,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub instance_id: String,
    pub done: usize,
    pub total: usize,
}

pub async fn launch(
    instance: &Instance,
    versions: &VersionStore,
    java: &JavaStore,
    log: impl Fn(LogLine) + Sync,
    progress: impl Fn(Progress) + Sync,
) -> Result<()> {
    let say = |line: String| {
        log(LogLine {
            instance_id: instance.id.clone(),
            stream: LogStream::Launcher,
            line,
        })
    };

    match prepare(instance, versions, java, &say, &progress).await {
        // Отмена — это просьба пользователя, а не ошибка: красную плашку не показываем.
        Err(AppError::Cancelled) => {
            say(
                "Отменено. Уже скачанные файлы остались — в следующий раз докачается остальное."
                    .to_string(),
            );
            Ok(())
        }
        other => other,
    }
}

async fn prepare(
    instance: &Instance,
    versions: &VersionStore,
    java: &JavaStore,
    say: &(impl Fn(String) + Sync),
    progress: &(impl Fn(Progress) + Sync),
) -> Result<()> {
    // Делает обработчик событий скачивания для одного этапа («Файлы игры», «Java»).
    // Файлов тысячи, поэтому в лог прогресс идёт на каждые 10%, а полоса в окне получает всё.
    let track = |label: &'static str| {
        let last_tenth = AtomicUsize::new(0);
        move |event: PrepareEvent| {
            let report = |done: usize, total: usize| {
                progress(Progress {
                    instance_id: instance.id.clone(),
                    done,
                    total,
                })
            };
            match event {
                PrepareEvent::Downloading { files, bytes } => {
                    say(format!(
                        "{label}: нужно скачать {files} шт., {}",
                        megabytes(bytes)
                    ));
                    report(0, files);
                }
                PrepareEvent::Progress { done, total } => {
                    report(done, total);
                    let tenth = done * 10 / total;
                    if last_tenth.fetch_max(tenth, Ordering::Relaxed) < tenth {
                        say(format!("{label}: скачано {done} из {total}"));
                    }
                }
            }
        }
    };

    say(format!(
        "Инстанс «{}», Minecraft {}",
        instance.name, instance.mc_version
    ));

    say("Проверяю файлы игры…".to_string());
    let version = versions
        .prepare(&instance.mc_version, track("Файлы игры"))
        .await?;
    say(format!(
        "Файлы игры на месте: {} шт. (скачано сейчас: {})",
        version.total, version.downloaded
    ));

    // Java: своя из настроек инстанса или сборка от Mojang под эту версию игры.
    let (java_executable, origin): (PathBuf, &str) = match &instance.java_path {
        Some(path) => (PathBuf::from(path), "из настроек инстанса"),
        None => {
            say(format!("Проверяю Java {}…", version.java_major));
            let runtime = java.prepare(&version.java_component, track("Java")).await?;
            (runtime.console_executable, "от Mojang")
        }
    };
    // `java -version` — отдельный процесс; ждём его в стороне, чтобы не занимать поток с событиями.
    let probed = java_executable.clone();
    let info = tokio::task::spawn_blocking(move || java::probe(&probed))
        .await
        .map_err(|err| AppError::Invalid(format!("проверка Java сорвалась: {err}")))??;
    say(format!(
        "Java {} ({origin}): {}",
        info.version,
        java_executable.display()
    ));
    if info.major < version.java_major {
        say(format!(
            "Внимание: этой версии игры нужна Java {} или новее, а здесь {}.",
            version.java_major, info.major
        ));
    }

    say("Всё готово. Сам запуск игры появится следующим шагом.".to_string());
    Ok(())
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} МБ", bytes as f64 / 1_048_576.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn megabytes_are_rounded_to_one_digit() {
        assert_eq!(megabytes(0), "0.0 МБ");
        assert_eq!(megabytes(41_483_720), "39.6 МБ");
    }

    #[test]
    fn progress_json_matches_the_frontend_types() {
        let progress = Progress {
            instance_id: "мир".to_string(),
            done: 3,
            total: 10,
        };
        assert_eq!(
            serde_json::to_string(&progress).unwrap(),
            r#"{"instanceId":"мир","done":3,"total":10}"#
        );
    }

    #[test]
    fn log_line_json_matches_the_frontend_types() {
        let line = LogLine {
            instance_id: "мир".to_string(),
            stream: LogStream::Stderr,
            line: "boom".to_string(),
        };
        assert_eq!(
            serde_json::to_string(&line).unwrap(),
            r#"{"instanceId":"мир","stream":"stderr","line":"boom"}"#
        );
    }
}
