//! Где лаунчер хранит свои данные.
//!
//! Пути нигде не пишутся руками: корень отдаёт Tauri (Linux — `~/.local/share/<identifier>`,
//! Windows — `%APPDATA%\<identifier>`), дальше всё собирается через `join`.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::Result;

/// Корень данных лаунчера. Внутри: `meta` (манифест и JSON версий), `libraries`,
/// `versions` (client.jar) — общие для всех инстансов — и `instances`.
pub fn data_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_data_dir()?)
}

pub fn instances_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(data_dir(app)?.join("instances"))
}
