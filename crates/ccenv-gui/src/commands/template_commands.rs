use serde::Serialize;
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandError, CommandResult};
use crate::state::AppState;
use ccenv_core::core::template_engine;

/// DTO for template.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDto {
    pub name: String,
    pub description: String,
    pub has_claude_md: bool,
    pub has_settings_json: bool,
}

/// DTO for apply result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResultDto {
    pub template_name: String,
    pub env_name: String,
    pub files_written: usize,
}

#[tauri::command]
pub async fn list_templates() -> CommandResult<Vec<TemplateDto>> {
    let templates = tokio::task::spawn_blocking(template_engine::list_templates)
        .await
        .map_err(|e| CommandError {
            message: format!("Task join error: {}", e),
            code: "TASK_ERROR".to_string(),
        })?;
    Ok(templates
        .into_iter()
        .map(|t| TemplateDto {
            name: t.name,
            description: t.description,
            has_claude_md: t.claude_md.is_some(),
            has_settings_json: t.settings_json.is_some(),
        })
        .collect())
}

#[tauri::command]
pub async fn apply_template(
    state: State<'_, AppState>,
    env_name: String,
    template_name: String,
) -> CommandResult<ApplyResultDto> {
    let paths = state.paths.clone();
    let result = spawn_blocking_cmd(move || {
        template_engine::apply_template(&paths, &env_name, &template_name)
    })
    .await?;

    Ok(ApplyResultDto {
        template_name: result.template_name,
        env_name: result.env_name,
        files_written: result.files_written,
    })
}
