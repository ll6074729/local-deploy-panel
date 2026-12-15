mod commands;
mod db;
mod deploy;
mod infer;
mod models;
mod security;
mod state;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt().with_env_filter("info").init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = AppState::new(&handle)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::project::list_projects,
            commands::project::get_project,
            commands::project::save_project,
            commands::project::delete_project,
            commands::project::infer_project,
            commands::project::preview_commands,
            commands::project::list_build_commands,
            commands::server::list_servers,
            commands::server::save_server,
            commands::server::delete_server,
            commands::server::test_server,
            commands::server::get_server_refs,
            commands::target::list_targets,
            commands::target::save_target,
            commands::target::delete_target,
            commands::target::check_target_dir,
            commands::sub_project::list_sub_projects,
            commands::sub_project::save_sub_project,
            commands::sub_project::delete_sub_project,
            commands::sub_project::sync_sub_projects,
            commands::sub_project::expand_sub_project,
            commands::sub_project::list_inner_candidates,
            commands::sub_project::restore_ignored,
            commands::release::list_releases,
            commands::release::delete_releases,
            commands::deploy::start_deploy,
            commands::deploy::check_build_commands,
            commands::deploy::run_shared_install,
            commands::deploy::start_rollback,
            commands::deploy::abort_deploy,
            commands::deploy::get_run,
            commands::deploy::list_runs,
            commands::deploy::get_run_log,
            commands::deploy::delete_run_log,
            commands::deploy::delete_run,
            commands::settings::get_data_info,
            commands::settings::get_platform_info,
            commands::settings::clear_all_data,
            commands::updater::check_update,
            commands::updater::install_update,
            commands::updater::restart_app,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::get_diagnostics,
            commands::common::pick_directory,
            commands::common::reveal_path,
            commands::common::list_dirs,
            commands::common::open_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
