use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandError, CommandResult};
use crate::state::AppState;
use ccenv_core::core::diff_engine;
use ccenv_core::core::doctor;

/// DTO for system info.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfoDto {
    pub is_initialized: bool,
    pub claude_dir_exists: bool,
    pub base_dir: String,
    pub claude_dir: String,
}

/// DTO for doctor check result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResultDto {
    pub name: String,
    pub passed: bool,
    pub warning: bool,
    pub message: String,
}

/// DTO for doctor report.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReportDto {
    pub checks: Vec<CheckResultDto>,
    pub passed: usize,
    pub failed: usize,
    pub warnings: usize,
    pub is_healthy: bool,
}

/// DTO for diff result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffResultDto {
    pub env1: String,
    pub env2: String,
    pub claude_md_diff: Option<ClaudeMdDiffDto>,
    pub settings_diff: Option<TextDiffDto>,
    pub file_diffs: Vec<FileDiffDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeMdDiffDto {
    pub user_lines_env1: usize,
    pub user_lines_env2: usize,
    pub user_content_changed: bool,
    pub plugin_diffs: Vec<PluginSectionDiffDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSectionDiffDto {
    pub plugin_id: String,
    pub lines_env1: Option<usize>,
    pub lines_env2: Option<usize>,
    pub changed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDiffDto {
    pub file_name: String,
    pub env1_size: usize,
    pub env2_size: usize,
    pub changed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum FileDiffDto {
    OnlyIn {
        env: String,
        path: String,
    },
    Changed {
        path: String,
        size1: u64,
        size2: u64,
    },
    Same {
        path: String,
    },
    DisabledStateChanged {
        path: String,
        disabled_in: String,
    },
}

#[tauri::command]
pub async fn get_system_info(state: State<'_, AppState>) -> CommandResult<SystemInfoDto> {
    let paths = state.paths.clone();
    let info = tokio::task::spawn_blocking(move || SystemInfoDto {
        is_initialized: paths.is_initialized(),
        claude_dir_exists: paths.claude_dir_exists(),
        base_dir: paths.base_dir().to_string_lossy().to_string(),
        claude_dir: paths.claude_dir().to_string_lossy().to_string(),
    })
    .await
    .map_err(|e| CommandError {
        message: format!("Task join error: {}", e),
        code: "TASK_ERROR".to_string(),
    })?;
    Ok(info)
}

#[tauri::command]
pub async fn run_doctor(state: State<'_, AppState>) -> CommandResult<DoctorReportDto> {
    let paths = state.paths.clone();
    let report = spawn_blocking_cmd(move || doctor::run_doctor(&paths)).await?;

    Ok(DoctorReportDto {
        passed: report.passed(),
        failed: report.failed(),
        warnings: report.warnings(),
        is_healthy: report.is_healthy(),
        checks: report
            .checks
            .into_iter()
            .map(|c| CheckResultDto {
                name: c.name,
                passed: c.passed,
                warning: c.warning,
                message: c.message,
            })
            .collect(),
    })
}

#[tauri::command]
pub async fn diff_environments(
    state: State<'_, AppState>,
    env1: String,
    env2: String,
) -> CommandResult<DiffResultDto> {
    let paths = state.paths.clone();
    let result =
        spawn_blocking_cmd(move || diff_engine::diff_environments(&paths, &env1, &env2)).await?;

    Ok(DiffResultDto {
        env1: result.env1,
        env2: result.env2,
        claude_md_diff: result.claude_md_diff.map(|d| ClaudeMdDiffDto {
            user_lines_env1: d.user_lines_env1,
            user_lines_env2: d.user_lines_env2,
            user_content_changed: d.user_content_changed,
            plugin_diffs: d
                .plugin_diffs
                .into_iter()
                .map(|p| PluginSectionDiffDto {
                    plugin_id: p.plugin_id,
                    lines_env1: p.lines_env1,
                    lines_env2: p.lines_env2,
                    changed: p.changed,
                })
                .collect(),
        }),
        settings_diff: result.settings_diff.map(|d| TextDiffDto {
            file_name: d.file_name,
            env1_size: d.env1_size,
            env2_size: d.env2_size,
            changed: d.changed,
        }),
        file_diffs: result
            .file_diffs
            .into_iter()
            .map(|d| match d {
                diff_engine::FileDiff::OnlyIn { env, path } => FileDiffDto::OnlyIn { env, path },
                diff_engine::FileDiff::Changed { path, size1, size2 } => {
                    FileDiffDto::Changed { path, size1, size2 }
                }
                diff_engine::FileDiff::Same { path } => FileDiffDto::Same { path },
                diff_engine::FileDiff::DisabledStateChanged { path, disabled_in } => {
                    FileDiffDto::DisabledStateChanged { path, disabled_in }
                }
            })
            .collect(),
    })
}
