//! Запуск игры: сборка командной строки, старт процесса, захват stdout/stderr.
//!
//! Этап 1: настоящего запуска ещё нет. `launch` только отдаёт несколько строк лога —
//! так проверяется весь путь «бэкенд → событие → панель лога в окне», по которому
//! на этапе 2 пойдёт вывод самой игры.
//!
//! Куда писать лог, решает вызывающий (параметр `log`), поэтому модуль не зависит от Tauri.

use serde::Serialize;

use crate::error::Result;
use crate::instances::Instance;

/// Имя события, под которым строки лога уходят во фронтенд.
pub const LOG_EVENT: &str = "launch-log";

/// Откуда пришла строка: от самого лаунчера или из вывода игры.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Launcher,
    // Понадобятся на этапе 2, когда появится процесс игры.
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

pub fn launch(instance: &Instance, log: impl Fn(LogLine)) -> Result<()> {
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
    say("Запуск игры появится на этапе 2 — пока проверяем, что лог доходит до окна.".to_string());
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[test]
    fn launch_reports_to_the_log() {
        let instance = Instance {
            id: "мир".to_string(),
            name: "Мир".to_string(),
            mc_version: "1.21.4".to_string(),
            created_at: 0,
        };
        let lines = RefCell::new(Vec::new());

        launch(&instance, |line| lines.borrow_mut().push(line)).unwrap();

        let lines = lines.into_inner();
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|line| line.instance_id == "мир"));
        assert!(lines[0].line.contains("1.21.4"));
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
