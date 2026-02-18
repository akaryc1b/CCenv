use serde::{Deserialize, Serialize};
use tauri::State;

use crate::error::{spawn_blocking_cmd, CommandResult};
use crate::state::AppState;
use ccenv_core::core::template_engine;

// ── List DTO (summary, no content) ─────────────────────────────────

/// DTO for template list items (lightweight, no file contents).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDto {
    pub name: String,
    pub description: String,
    pub is_builtin: bool,
    pub has_claude_md: bool,
    pub has_settings_json: bool,
}

// ── Detail DTO (full content for edit) ─────────────────────────────

/// DTO for a single template with full content.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDetailDto {
    pub name: String,
    pub description: String,
    pub is_builtin: bool,
    pub has_claude_md: bool,
    pub has_settings_json: bool,
    pub claude_md_content: Option<String>,
    pub settings_json_content: Option<String>,
    pub version: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

// ── Apply result DTO ───────────────────────────────────────────────

/// DTO for apply result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResultDto {
    pub template_name: String,
    pub env_name: String,
    pub files_written: usize,
}

// ── Input DTOs ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTemplateInput {
    pub name: String,
    pub description: String,
    pub claude_md: Option<String>,
    pub settings_json: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTemplateInput {
    pub description: Option<String>,
    pub claude_md: Option<Option<String>>,
    pub settings_json: Option<Option<String>>,
}

// ── Commands ───────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_templates(state: State<'_, AppState>) -> CommandResult<Vec<TemplateDto>> {
    let paths = state.paths.clone();
    let templates =
        spawn_blocking_cmd(move || Ok(template_engine::list_templates(&paths))).await?;

    Ok(templates
        .into_iter()
        .map(|t| TemplateDto {
            name: t.name,
            description: t.description,
            is_builtin: t.is_builtin,
            has_claude_md: t.claude_md.is_some(),
            has_settings_json: t.settings_json.is_some(),
        })
        .collect())
}

#[tauri::command]
pub async fn get_template(
    state: State<'_, AppState>,
    name: String,
) -> CommandResult<TemplateDetailDto> {
    let paths = state.paths.clone();
    let tpl = spawn_blocking_cmd(move || template_engine::get_template(&paths, &name)).await?;

    Ok(TemplateDetailDto {
        name: tpl.name,
        description: tpl.description,
        is_builtin: tpl.is_builtin,
        has_claude_md: tpl.claude_md.is_some(),
        has_settings_json: tpl.settings_json.is_some(),
        claude_md_content: tpl.claude_md,
        settings_json_content: tpl.settings_json,
        version: tpl.version,
        created_at: tpl.created_at.map(|d| d.to_rfc3339()),
        updated_at: tpl.updated_at.map(|d| d.to_rfc3339()),
    })
}

#[tauri::command]
pub async fn create_template(
    state: State<'_, AppState>,
    input: CreateTemplateInput,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || {
        let tpl = template_engine::Template {
            name: input.name,
            description: input.description,
            is_builtin: false,
            claude_md: input.claude_md,
            settings_json: input.settings_json,
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };
        template_engine::save_template(&paths, tpl)
    })
    .await
}

#[tauri::command]
pub async fn update_template(
    state: State<'_, AppState>,
    name: String,
    input: UpdateTemplateInput,
) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || {
        template_engine::update_template(
            &paths,
            &name,
            input.description,
            input.claude_md,
            input.settings_json,
        )
    })
    .await
}

#[tauri::command]
pub async fn delete_template(state: State<'_, AppState>, name: String) -> CommandResult<()> {
    let paths = state.paths.clone();
    spawn_blocking_cmd(move || template_engine::delete_template(&paths, &name)).await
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
