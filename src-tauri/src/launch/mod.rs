//! Запуск игры: сборка командной строки, старт процесса, захват stdout/stderr.
//!
//! Пока `launch` только готовит файлы версии (скачивает недостающее) и рассказывает об этом
//! в лог. Сам процесс игры появится, когда будут ассеты, Java и сборка аргументов.
//!
//! Куда писать лог, решает вызывающий (параметр `log`), поэтому модуль не зависит от Tauri.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;

use crate::error::Result;
use crate::instances::Instance;
use crate::versions::{PrepareEvent, VersionStore};

/// Имя события, под которым строки лога уходят во фронтенд.
pub const LOG_EVENT: &str = "launch-log";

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

/// Имя события с ходом скачивания — по нему окно рисует полосу прогресса.
pub const PROGRESS_EVENT: &str = "launch-progress";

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
    log: impl Fn(LogLine) + Sync,
    progress: impl Fn(Progress) + Sync,
) -> Result<()> {
    let report = |done: usize, total: usize| {
        progress(Progress {
            instance_id: instance.id.clone(),
            done,
            total,
        })
    };
    let say = |line: String| {
        log(LogLine {
            instance_id: instance.id.clone(),
            stream: LogStream::Launcher,
            line,
        })
    };

    say(format!(
        "Инстанс «{}», Minecraft {}",
        instance.name, instance.mc_version
    ));
    say("Проверяю файлы игры…".to_string());

    // Файлов тысячи, поэтому в лог прогресс идёт не на каждый, а на каждые 10%.
    // Полоса прогресса в окне получает каждое событие.
    let last_tenth = AtomicUsize::new(0);
    let prepared = versions
        .prepare(&instance.mc_version, |event| match event {
            PrepareEvent::Downloading { files, bytes } => {
                say(format!("Нужно скачать: {files} шт., {}", megabytes(bytes)));
                report(0, files);
            }
            PrepareEvent::Progress { done, total } => {
                report(done, total);
                let tenth = done * 10 / total;
                if last_tenth.fetch_max(tenth, Ordering::Relaxed) < tenth {
                    say(format!("Скачано {done} из {total}"));
                }
            }
        })
        .await?;

    say(if prepared.downloaded == 0 {
        format!("Все файлы на месте ({} шт.)", prepared.total)
    } else {
        format!(
            "Файлы готовы: скачано {}, всего {}",
            prepared.downloaded, prepared.total
        )
    });
    say(
        "Сам запуск игры ещё впереди: осталось подобрать Java и собрать команду запуска."
            .to_string(),
    );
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
