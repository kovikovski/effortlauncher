mod auth;
mod commands;
mod crash;
mod error;
mod instances;
mod java;
mod launch;
mod paths;
mod versions;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Хранилище инстансов создаётся один раз и лежит в состоянии приложения;
            // команды получают его через `State<InstanceStore>`.
            let store = instances::InstanceStore::new(paths::instances_dir(app.handle())?);
            app.manage(store);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_instances,
            commands::create_instance,
            commands::launch_instance,
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}
