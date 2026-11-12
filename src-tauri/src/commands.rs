//! Команды, которые фронтенд вызывает через `invoke("имя_команды", { ... })`.
//!
//! Здесь только тонкая прослойка: достать состояние, вызвать нужный модуль, вернуть результат.
//! Вся логика живёт в модулях (`instances`, `launch`, …) и про Tauri не знает.
//!
//! Имена аргументов в JS пишутся в camelCase: `mc_version` здесь — это `mcVersion` там.

use tauri::{AppHandle, Emitter, State};

use crate::download::Downloader;
use crate::error::{AppError, Result};
use crate::instances::{Instance, InstanceEdit, InstanceStore};
use crate::java::JavaStore;
use crate::launch;
use crate::versions::{VersionManifest, VersionStore};

#[tauri::command]
pub fn list_instances(store: State<'_, InstanceStore>) -> Result<Vec<Instance>> {
    store.list()
}

#[tauri::command]
pub fn create_instance(
    store: State<'_, InstanceStore>,
    name: String,
    mc_version: String,
) -> Result<Instance> {
    store.create(&name, &mc_version)
}

#[tauri::command]
pub fn update_instance(
    store: State<'_, InstanceStore>,
    id: String,
    edit: InstanceEdit,
) -> Result<Instance> {
    store.update(&id, &edit)
}

#[tauri::command]
pub fn delete_instance(store: State<'_, InstanceStore>, id: String) -> Result<()> {
    store.delete(&id)
}

/// `async`: внутри скачивание файлов игры — пока оно идёт, окно не должно замирать.
#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    store: State<'_, InstanceStore>,
    versions: State<'_, VersionStore>,
    java: State<'_, JavaStore>,
    downloader: State<'_, Downloader>,
    id: String,
) -> Result<()> {
    let instance = store.get(&id)?;
    // Флажок отмены мог остаться поднятым с прошлого раза.
    downloader.reset();
    launch::launch(
        &instance,
        &versions,
        &java,
        |line| {
            if let Err(err) = app.emit(launch::LOG_EVENT, line) {
                eprintln!("не удалось отправить строку лога в окно: {err}");
            }
        },
        |progress| {
            let _ = app.emit(launch::PROGRESS_EVENT, progress);
        },
    )
    .await
}

/// Останавливает идущую подготовку к запуску (скачивание). Сама `launch_instance` после этого
/// завершается обычным образом, без ошибки.
#[tauri::command]
pub fn cancel_launch(downloader: State<'_, Downloader>) {
    downloader.cancel();
}

/// Открывает папку инстанса в файловом менеджере системы (то, что делает двойной клик по папке).
#[tauri::command]
pub fn open_instance_folder(store: State<'_, InstanceStore>, id: String) -> Result<()> {
    let dir = store.dir(&id)?;
    // Частый случай на минимальных системах (тот же Hyprland без окружения рабочего стола):
    // файловый менеджер по умолчанию не назначен. Показываем путь — папку можно открыть и руками.
    open::that_detached(&dir).map_err(|err| {
        AppError::Invalid(format!(
            "не удалось открыть папку {} — похоже, в системе не назначен файловый менеджер \
             по умолчанию ({err})",
            dir.display()
        ))
    })
}

/// `async` — потому что внутри поход в сеть: пока ждём ответ, окно не должно замирать.
#[tauri::command]
pub async fn list_versions(versions: State<'_, VersionStore>) -> Result<VersionManifest> {
    versions.manifest().await
}
