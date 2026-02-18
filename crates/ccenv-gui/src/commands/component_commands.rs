use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::core::component_manager::ComponentManager;

/// DTO for a single component entry.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentEntryDto {
    pub component_type: String,
    pub name: String,
    pub is_passthrough: bool,
    pub is_disabled: bool,
}

/// DTO for all components in an environment.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentComponentsDto {
    pub env_name: String,
    pub hooks: Vec<ComponentEntryDto>,
    pub skills: Vec<ComponentEntryDto>,
    pub commands: Vec<ComponentEntryDto>,
    pub agents: Vec<ComponentEntryDto>,
}

/// DTO for component copy results.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyComponentsResultDto {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<CopyFailureDto>,
}

/// DTO for a failed copy entry.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyFailureDto {
    pub path: String,
    pub reason: String,
}

/// Reference to a component for copy operations (type + name).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRef {
    pub component_type: String,
    pub name: String,
}

#[tauri::command]
pub async fn list_components(
    state: State<'_, AppState>,
    env_name: String,
) -> CommandResult<EnvironmentComponentsDto> {
    let paths = state.paths.clone();
    let components =
        spawn_blocking_cmd(move || ComponentManager::new(paths).list_components(&env_name))
            .await?;

    Ok(EnvironmentComponentsDto {
        env_name: components.env_name,
        hooks: components
            .hooks
            .into_iter()
            .map(|c| ComponentEntryDto {
                component_type: c.component_type.dir_name().to_string(),
                name: c.name,
                is_passthrough: c.is_passthrough,
                is_disabled: c.is_disabled,
            })
            .collect(),
        skills: components
            .skills
            .into_iter()
            .map(|c| ComponentEntryDto {
                component_type: c.component_type.dir_name().to_string(),
                name: c.name,
                is_passthrough: c.is_passthrough,
                is_disabled: c.is_disabled,
            })
            .collect(),
        commands: components
            .commands
            .into_iter()
            .map(|c| ComponentEntryDto {
                component_type: c.component_type.dir_name().to_string(),
                name: c.name,
                is_passthrough: c.is_passthrough,
                is_disabled: c.is_disabled,
            })
            .collect(),
        agents: components
            .agents
            .into_iter()
            .map(|c| ComponentEntryDto {
                component_type: c.component_type.dir_name().to_string(),
                name: c.name,
                is_passthrough: c.is_passthrough,
                is_disabled: c.is_disabled,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn copy_components_to_env(
    state: State<'_, AppState>,
    from_env: String,
    to_env: String,
    components: Vec<ComponentRef>,
    overwrite: bool,
) -> CommandResult<CopyComponentsResultDto> {
    let paths = state.paths.clone();
    let pairs: Vec<(String, String)> = components
        .into_iter()
        .map(|c| (c.component_type, c.name))
        .collect();

    let result = spawn_blocking_cmd(move || {
        ComponentManager::new(paths).copy_components(&from_env, &to_env, &pairs, overwrite)
    })
    .await?;

    Ok(CopyComponentsResultDto {
        copied: result.copied,
        skipped: result.skipped,
        failed: result
            .failed
            .into_iter()
            .map(|(path, reason)| CopyFailureDto { path, reason })
            .collect(),
    })
}

#[tauri::command]
pub async fn toggle_component(
    state: State<'_, AppState>,
    env_name: String,
    component_type: String,
    name: String,
    enabled: bool,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || {
        ComponentManager::new(paths).set_component_enabled(&env_name, &component_type, &name, enabled)
    })
    .await
}
