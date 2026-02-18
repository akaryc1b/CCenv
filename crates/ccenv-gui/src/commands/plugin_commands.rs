use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::core::plugin_manager::PluginManager;

/// DTO for plugin record sent to frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecordDto {
    pub id: i64,
    pub plugin_id: String,
    pub env_id: String,
    pub display_name: String,
    pub version: Option<String>,
    pub source: Option<String>,
    pub plugin_type: String,
    pub status: String,
    pub claude_md_lines: i32,
    pub hooks_count: i32,
    pub skills_count: i32,
    pub commands_count: i32,
    pub agents_count: i32,
    pub priority: i32,
}

/// DTO for detailed plugin info.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfoDto {
    pub plugin_id: String,
    pub display_name: String,
    pub version: Option<String>,
    pub plugin_type: String,
    pub status: String,
    pub detection_sources: Vec<String>,
    pub claude_md_lines: usize,
    pub hooks_count: usize,
    pub skills_count: usize,
    pub commands_count: usize,
    pub agents_count: usize,
    pub settings_keys: Vec<String>,
    /// Specific hook file names attributed to this plugin (from known_files)
    pub hooks: Vec<String>,
    /// Specific skill names attributed to this plugin (from known_files)
    pub skills: Vec<String>,
    /// Specific command names attributed to this plugin (from known_files)
    pub commands: Vec<String>,
    /// Specific agent names attributed to this plugin (from known_files)
    pub agents: Vec<String>,
}

/// DTO for scan result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResultDto {
    pub env_name: String,
    pub plugins_found: usize,
    pub plugins_added: usize,
    pub plugins_updated: usize,
}

/// DTO for sync result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResultDto {
    pub env_name: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub updated: Vec<String>,
}

/// DTO for copy-plugins result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyPluginsResultDto {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
}

#[tauri::command]
pub async fn list_plugins(state: State<'_, AppState>) -> CommandResult<Vec<PluginRecordDto>> {
    let paths = state.paths.clone();
    let plugins = spawn_blocking_cmd(move || PluginManager::new(paths).list()).await?;
    Ok(plugins
        .into_iter()
        .map(|p| PluginRecordDto {
            id: p.id,
            plugin_id: p.plugin_id,
            env_id: p.env_id,
            display_name: p.display_name,
            version: p.version,
            source: p.source,
            plugin_type: p.plugin_type,
            status: p.status,
            claude_md_lines: p.claude_md_lines,
            hooks_count: p.hooks_count,
            skills_count: p.skills_count,
            commands_count: p.commands_count,
            agents_count: p.agents_count,
            priority: p.priority,
        })
        .collect())
}

#[tauri::command]
pub async fn scan_plugins(state: State<'_, AppState>) -> CommandResult<ScanResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || PluginManager::new(paths).scan()).await?;
    Ok(ScanResultDto {
        env_name: result.env_name,
        plugins_found: result.plugins_found,
        plugins_added: result.plugins_added,
        plugins_updated: result.plugins_updated,
    })
}

#[tauri::command]
pub async fn plugin_info(
    state: State<'_, AppState>,
    plugin_id: String,
) -> CommandResult<PluginInfoDto> {
    let paths = state.paths.clone();
    let info = spawn_blocking_cmd(move || PluginManager::new(paths).info(&plugin_id)).await?;
    Ok(PluginInfoDto {
        plugin_id: info.plugin_id,
        display_name: info.display_name,
        version: info.version,
        plugin_type: info.plugin_type,
        status: info.status,
        detection_sources: info.detection_sources,
        claude_md_lines: info.claude_md_lines,
        hooks_count: info.hooks_count,
        skills_count: info.skills_count,
        commands_count: info.commands_count,
        agents_count: info.agents_count,
        settings_keys: info.settings_keys,
        hooks: info.hooks,
        skills: info.skills,
        commands: info.commands,
        agents: info.agents,
    })
}

#[tauri::command]
pub async fn enable_plugin(state: State<'_, AppState>, plugin_id: String) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || PluginManager::new(paths).enable(&plugin_id)).await
}

#[tauri::command]
pub async fn disable_plugin(state: State<'_, AppState>, plugin_id: String) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || PluginManager::new(paths).disable(&plugin_id)).await
}

#[tauri::command]
pub async fn sync_plugins(state: State<'_, AppState>) -> CommandResult<SyncResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || PluginManager::new(paths).sync()).await?;
    Ok(SyncResultDto {
        env_name: result.env_name,
        added: result.added,
        removed: result.removed,
        updated: result.updated,
    })
}

#[tauri::command]
pub async fn list_plugins_for_env(
    state: State<'_, AppState>,
    env_name: String,
) -> CommandResult<Vec<PluginRecordDto>> {
    let paths = state.paths.clone();
    let plugins =
        spawn_blocking_cmd(move || PluginManager::new(paths).list_for_env(&env_name)).await?;
    Ok(plugins
        .into_iter()
        .map(|p| PluginRecordDto {
            id: p.id,
            plugin_id: p.plugin_id,
            env_id: p.env_id,
            display_name: p.display_name,
            version: p.version,
            source: p.source,
            plugin_type: p.plugin_type,
            status: p.status,
            claude_md_lines: p.claude_md_lines,
            hooks_count: p.hooks_count,
            skills_count: p.skills_count,
            commands_count: p.commands_count,
            agents_count: p.agents_count,
            priority: p.priority,
        })
        .collect())
}

#[tauri::command]
pub async fn set_plugin_status_for_env(
    state: State<'_, AppState>,
    env_name: String,
    plugin_id: String,
    status: String,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || {
        PluginManager::new(paths).set_plugin_status_for_env(&env_name, &plugin_id, &status)
    })
    .await
}

#[tauri::command]
pub async fn copy_plugins_to_env(
    state: State<'_, AppState>,
    from_env: String,
    to_env: String,
    plugin_ids: Vec<String>,
    overwrite: bool,
) -> CommandResult<CopyPluginsResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || {
        PluginManager::new(paths).copy_plugins(&from_env, &to_env, &plugin_ids, overwrite)
    })
    .await?;
    Ok(CopyPluginsResultDto {
        copied: result.copied,
        skipped: result.skipped,
    })
}
