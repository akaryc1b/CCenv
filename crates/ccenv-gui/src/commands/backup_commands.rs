use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::core::backup_engine;
use ccenv_core::core::export_engine;

/// DTO for backup result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResultDto {
    pub output_path: String,
    pub files_count: usize,
    pub archive_size: u64,
}

/// DTO for restore result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResultDto {
    pub files_restored: usize,
    pub files_skipped: usize,
}

/// DTO for export result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResultDto {
    pub env_name: String,
    pub output_path: String,
    pub files_exported: usize,
    pub archive_size: u64,
}

/// DTO for import result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResultDto {
    pub env_name: String,
    pub files_imported: usize,
}

#[tauri::command]
pub async fn backup_claude_dir(
    state: State<'_, AppState>,
    output_path: String,
) -> CommandResult<BackupResultDto> {
    let paths = state.paths.clone();
    let result =
        spawn_blocking_cmd(move || backup_engine::backup_claude_dir(&paths, &output_path)).await?;

    Ok(BackupResultDto {
        output_path: result.output_path,
        files_count: result.files_count,
        archive_size: result.archive_size,
    })
}

#[tauri::command]
pub async fn restore_claude_dir(
    state: State<'_, AppState>,
    archive_path: String,
) -> CommandResult<RestoreResultDto> {
    let paths = state.paths.clone();
    let result =
        spawn_blocking_cmd(move || backup_engine::restore_claude_dir(&paths, &archive_path))
            .await?;

    Ok(RestoreResultDto {
        files_restored: result.files_restored,
        files_skipped: result.files_skipped,
    })
}

#[tauri::command]
pub async fn export_environment(
    state: State<'_, AppState>,
    env_name: String,
    output_path: String,
) -> CommandResult<ExportResultDto> {
    let paths = state.paths.clone();
    let result =
        spawn_blocking_cmd(move || {
            export_engine::export_environment(&paths, &env_name, &output_path)
        })
        .await?;

    Ok(ExportResultDto {
        env_name: result.env_name,
        output_path: result.output_path,
        files_exported: result.files_exported,
        archive_size: result.archive_size,
    })
}

#[tauri::command]
pub async fn import_environment(
    state: State<'_, AppState>,
    archive_path: String,
    name_override: Option<String>,
) -> CommandResult<ImportResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || {
        export_engine::import_environment(&paths, &archive_path, name_override.as_deref())
    })
    .await?;

    Ok(ImportResultDto {
        env_name: result.env_name,
        files_imported: result.files_imported,
    })
}
