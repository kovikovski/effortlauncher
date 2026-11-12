//! Где лаунчер хранит свои данные.
//!
//! Пути нигде не пишутся руками: корень отдаёт Tauri (Linux — `~/.local/share/<identifier>`,
//! Windows — `%APPDATA%\<identifier>`), дальше всё собирается через `join`.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::Result;

/// Метаданные игры: манифест версий, позже — JSON отдельных версий.
pub fn meta_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("meta"))
}

pub fn instances_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("instances"))
}
