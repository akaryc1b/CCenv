pub mod commands;
pub mod error;
pub mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            // env commands
            commands::env_commands::list_environments,
            commands::env_commands::get_current_environment,
            commands::env_commands::create_environment,
            commands::env_commands::switch_environment,
            commands::env_commands::delete_environment,
            commands::env_commands::rename_environment,
            commands::env_commands::snapshot_environment,
            commands::env_commands::init_ccenv,
            // plugin commands
            commands::plugin_commands::list_plugins,
            commands::plugin_commands::scan_plugins,
            commands::plugin_commands::plugin_info,
            commands::plugin_commands::enable_plugin,
            commands::plugin_commands::disable_plugin,
            commands::plugin_commands::sync_plugins,
            // system commands
            commands::system_commands::get_system_info,
            commands::system_commands::run_doctor,
            commands::system_commands::diff_environments,
            // backup commands
            commands::backup_commands::backup_claude_dir,
            commands::backup_commands::restore_claude_dir,
            commands::backup_commands::export_environment,
            commands::backup_commands::import_environment,
            // template commands
            commands::template_commands::list_templates,
            commands::template_commands::apply_template,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
