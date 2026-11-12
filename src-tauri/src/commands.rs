//! Команды, которые фронтенд вызывает через `invoke("имя_команды", { ... })`.
//!
//! Здесь только тонкая прослойка: достать состояние, вызвать нужный модуль, вернуть результат.
//! Вся логика живёт в модулях (`instances`, `launch`, …) и про Tauri не знает.
//!
//! Имена аргументов в JS пишутся в camelCase: `mc_version` здесь — это `mcVersion` там.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::auth;
use crate::error::Result;
use crate::instances::{Instance, InstanceStore};
use crate::launch::{self, Running};
use crate::net;
use crate::paths::Dirs;
use crate::versions::{self, VersionManifest};

#[tauri::command]
pub fn list_instances(store: State<'_, InstanceStore>) -> Result<Vec<Instance>> {
    store.list()
}

/// Все версии игры от Mojang. Без интернета — последняя скачанная копия списка.
#[tauri::command]
pub async fn list_versions(dirs: State<'_, Dirs>) -> Result<VersionManifest> {
    versions::manifest(&net::http_client()?, &dirs).await
}

#[tauri::command]
pub fn create_instance(
    store: State<'_, InstanceStore>,
    name: String,
    mc_version: String,
) -> Result<Instance> {
    store.create(&name, &mc_version)
}

/// `async`: подготовка к первому запуску — это скачивание сотен мегабайт, окно в это время
/// не должно зависать. Promise в JS завершается, когда игра стартовала, а не когда закрылась.
#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    running: State<'_, Running>,
    id: String,
) -> Result<()> {
    let instance = store.get(&id)?;
    let request = launch::Request {
        game_dir: store.game_dir(&instance),
        natives_dir: store.natives_dir(&instance),
        account: auth::current_account()?,
        instance,
    };
    let log: launch::LogSink = Arc::new(move |line| {
        if let Err(err) = app.emit(launch::LOG_EVENT, line) {
            eprintln!("не удалось отправить строку лога в окно: {err}");
        }
    });
    launch::launch(&dirs, request, &running, log).await
}
