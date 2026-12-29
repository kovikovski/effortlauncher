mod auth;
mod commands;
mod crash;
mod desktop;
mod error;
mod instances;
mod java;
mod library;
mod launch;
mod media;
mod mods;
mod net;
mod paths;
mod settings;
mod system;
mod versions;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Всё это создаётся один раз и лежит в состоянии приложения;
            // команды получают его через `State<...>`.
            let dirs = paths::Dirs::new(app.path().app_data_dir()?);
            app.manage(settings::SettingsStore::load(dirs.settings_file()));
            app.manage(instances::InstanceStore::new(dirs.instances()));
            app.manage(dirs);
            app.manage(launch::Running::default());
            app.manage(media::visualizer::Visualizer::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::set_background,
            commands::get_background,
            commands::clear_background,
            commands::now_playing,
            commands::media_control,
            commands::media_art,
            commands::get_volume,
            commands::set_volume,
            commands::set_muted,
            commands::start_visualizer,
            commands::stop_visualizer,
            commands::list_instances,
            commands::library_entries,
            commands::world_copy,
            commands::library_image,
            commands::library_folder,
            commands::list_versions,
            commands::loader_versions,
            commands::create_instance,
            commands::launch_instance,
            commands::stop_instance,
            commands::set_instance_memory,
            commands::memory_advice,
            commands::system_memory,
            commands::check_java,
            commands::account_state,
            commands::ely_login,
            commands::ely_logout,
            commands::open_ely_registration,
            commands::update_instance,
            commands::duplicate_instance,
            commands::mod_sources,
            commands::mod_categories,
            commands::open_mod_page,
            commands::search_mods,
            commands::installed_mods,
            commands::install_mod,
            commands::remove_mod,
            commands::instance_content,
            commands::set_content_enabled,
            commands::delete_content,
            commands::describe_instance,
            commands::set_instance_icon,
            commands::clear_instance_icon,
            commands::instance_icon,
            commands::delete_instance,
            commands::open_instance_folder,
            commands::list_installed_versions,
            commands::delete_version,
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}
