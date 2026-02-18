use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::McpManager;

/// DTO for MCP server info sent to frontend.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerDto {
    pub name: String,
    pub server_type: String,
    pub command: Option<String>,
    pub url: Option<String>,
    pub args: Vec<String>,
    pub env: std::collections::HashMap<String, String>,
    pub is_disabled: bool,
}

/// DTO for a single copy failure.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMcpFailureDto {
    pub name: String,
    pub reason: String,
}

/// DTO for the result of copying MCP servers between environments.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMcpResultDto {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<CopyMcpFailureDto>,
}

#[tauri::command]
pub async fn list_mcp_servers(
    state: State<'_, AppState>,
    env_name: String,
) -> CommandResult<Vec<McpServerDto>> {
    let paths = state.paths.clone();
    let servers =
        spawn_blocking_cmd(move || McpManager::new(paths).list_mcp_servers(&env_name)).await?;
    Ok(servers
        .into_iter()
        .map(|s| McpServerDto {
            name: s.name,
            server_type: s.server_type,
            command: s.command,
            url: s.url,
            args: s.args,
            env: s.env,
            is_disabled: s.is_disabled,
        })
        .collect())
}

#[tauri::command]
pub async fn toggle_mcp_server(
    state: State<'_, AppState>,
    env_name: String,
    server_name: String,
    enabled: bool,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || {
        McpManager::new(paths).toggle_mcp_server(&env_name, &server_name, enabled)
    })
    .await
}

#[tauri::command]
pub async fn copy_mcp_servers(
    state: State<'_, AppState>,
    from_env: String,
    to_env: String,
    server_names: Vec<String>,
    overwrite: bool,
) -> CommandResult<CopyMcpResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || {
        McpManager::new(paths).copy_mcp_servers(&from_env, &to_env, &server_names, overwrite)
    })
    .await?;
    Ok(CopyMcpResultDto {
        copied: result.copied,
        skipped: result.skipped,
        failed: result
            .failed
            .into_iter()
            .map(|(name, reason)| CopyMcpFailureDto { name, reason })
            .collect(),
    })
}
