use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::core::env_manager::EnvManager;

/// DTO for environment data sent to frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
    pub last_used_at: Option<String>,
    pub storage_path: String,
    pub parent_env: Option<String>,
}

impl From<ccenv_core::Environment> for EnvironmentDto {
    fn from(env: ccenv_core::Environment) -> Self {
        Self {
            id: env.id,
            name: env.name,
            description: env.description,
            is_active: env.is_active,
            created_at: env.created_at.to_rfc3339(),
            updated_at: env.updated_at.to_rfc3339(),
            last_used_at: env.last_used_at.map(|t| t.to_rfc3339()),
            storage_path: env.storage_path,
            parent_env: env.parent_env,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchResultDto {
    pub from_env: String,
    pub to_env: String,
    pub was_noop: bool,
    pub recovery_msg: Option<String>,
}

#[tauri::command]
pub async fn list_environments(state: State<'_, AppState>) -> CommandResult<Vec<EnvironmentDto>> {
    let paths = state.paths.clone();
    let envs = spawn_blocking_cmd(move || EnvManager::new(paths).list()).await?;
    Ok(envs.into_iter().map(EnvironmentDto::from).collect())
}

#[tauri::command]
pub async fn get_current_environment(
    state: State<'_, AppState>,
) -> CommandResult<EnvironmentDto> {
    let paths = state.paths.clone();
    let env = spawn_blocking_cmd(move || EnvManager::new(paths).current()).await?;
    Ok(EnvironmentDto::from(env))
}

#[tauri::command]
pub async fn create_environment(
    state: State<'_, AppState>,
    name: String,
    from: Option<String>,
    empty: bool,
    description: Option<String>,
) -> CommandResult<EnvironmentDto> {
    let paths = state.paths.clone();
    let env = spawn_blocking_cmd(move || {
        EnvManager::new(paths).create(&name, from.as_deref(), empty, description.as_deref())
    })
    .await?;
    Ok(EnvironmentDto::from(env))
}

#[tauri::command]
pub async fn switch_environment(
    state: State<'_, AppState>,
    name: String,
) -> CommandResult<SwitchResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || EnvManager::new(paths).use_env(&name)).await?;
    Ok(SwitchResultDto {
        from_env: result.from_env,
        to_env: result.to_env,
        was_noop: result.was_noop,
        recovery_msg: result.recovery_msg,
    })
}

#[tauri::command]
pub async fn delete_environment(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || EnvManager::new(paths).delete(&name)).await
}

#[tauri::command]
pub async fn rename_environment(
    state: State<'_, AppState>,
    old_name: String,
    new_name: String,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || EnvManager::new(paths).rename(&old_name, &new_name)).await
}

#[tauri::command]
pub async fn snapshot_environment(state: State<'_, AppState>) -> CommandResult<EnvironmentDto> {
    let paths = state.paths.clone();
    let env = spawn_blocking_cmd(move || EnvManager::new(paths).snapshot()).await?;
    Ok(EnvironmentDto::from(env))
}

#[tauri::command]
pub async fn init_ccenv(state: State<'_, AppState>) -> CommandResult<EnvironmentDto> {
    let paths = state.paths.clone();
    let env = spawn_blocking_cmd(move || EnvManager::new(paths).init()).await?;
    Ok(EnvironmentDto::from(env))
}
