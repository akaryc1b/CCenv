// Template engine — predefined + custom environment templates with CRUD

use crate::models::environment::validate_template_name;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use crate::utils::lock::FileLock;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;

/// An environment template (builtin or custom)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Template {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub is_builtin: bool,
    pub claude_md: Option<String>,
    pub settings_json: Option<String>,
    #[serde(default = "default_version")]
    pub version: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

/// On-disk metadata stored in template.json (excludes file contents)
#[derive(Debug, Serialize, Deserialize)]
struct TemplateMetadata {
    pub name: String,
    pub description: String,
    pub version: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Result of applying a template
#[derive(Debug)]
pub struct ApplyResult {
    pub template_name: String,
    pub env_name: String,
    pub files_written: usize,
}

// ── Builtin Templates ──────────────────────────────────────────────

/// Names reserved for builtin templates
pub const BUILTIN_NAMES: &[&str] = &["minimal", "developer", "clean"];

/// Return the 3 hardcoded builtin templates
fn builtin_templates() -> Vec<Template> {
    vec![
        Template {
            name: "minimal".to_string(),
            description: "Bare minimum — clean CLAUDE.md with basic instructions".to_string(),
            is_builtin: true,
            claude_md: Some(
                "# Claude  Code Configuration\n\nAlways respond in Chinese-simplified\n"
                    .to_string(),
            ),
            settings_json: Some(
                r#"{
  "alwaysThinkingEnabled": true
}"#
                .to_string(),
            ),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        },
        Template {
            name: "developer".to_string(),
            description: "Developer setup — thinking enabled, common output style".to_string(),
            is_builtin: true,
            claude_md: Some(
                "# Claude  Code Configuration\n\n\
                 Always respond in Chinese-simplified\n\n\
                 ## Coding Standards\n\
                 - Follow existing code conventions\n\
                 - Write tests for new features\n\
                 - Use descriptive variable names\n"
                    .to_string(),
            ),
            settings_json: Some(
                r#"{
  "alwaysThinkingEnabled": true,
  "outputStyle": "engineer-professional"
}"#
                .to_string(),
            ),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        },
        Template {
            name: "clean".to_string(),
            description: "Empty — no plugins, no configuration".to_string(),
            is_builtin: true,
            claude_md: None,
            settings_json: Some("{}".to_string()),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        },
    ]
}

// ── Custom Template I/O ────────────────────────────────────────────

/// Read a custom template from disk
fn read_custom_template(paths: &CcenvPaths, name: &str) -> Result<Template> {
    let tpl_dir = paths.template_dir(name);
    let meta_path = tpl_dir.join("template.json");

    if !meta_path.exists() {
        return Err(CcenvError::TemplateNotFound(name.to_string()));
    }

    let meta_str = fs::read_to_string(&meta_path)?;
    let meta: TemplateMetadata = serde_json::from_str(&meta_str)?;

    // Read optional content files
    let claude_md_path = tpl_dir.join("CLAUDE.md");
    let claude_md = if claude_md_path.exists() {
        Some(fs::read_to_string(&claude_md_path)?)
    } else {
        None
    };

    let settings_path = tpl_dir.join("settings.json");
    let settings_json = if settings_path.exists() {
        Some(fs::read_to_string(&settings_path)?)
    } else {
        None
    };

    Ok(Template {
        name: meta.name,
        description: meta.description,
        is_builtin: false,
        claude_md,
        settings_json,
        version: meta.version,
        created_at: Some(meta.created_at),
        updated_at: Some(meta.updated_at),
    })
}

/// Write a custom template to disk
fn write_custom_template(paths: &CcenvPaths, template: &Template) -> Result<()> {
    let tpl_dir = paths.template_dir(&template.name);
    fs::create_dir_all(&tpl_dir)?;

    let now = Utc::now();
    let meta = TemplateMetadata {
        name: template.name.clone(),
        description: template.description.clone(),
        version: template.version.clone(),
        created_at: template.created_at.unwrap_or(now),
        updated_at: now,
    };

    let meta_json = serde_json::to_string_pretty(&meta)?;
    fs::write(tpl_dir.join("template.json"), meta_json)?;

    // Write or remove CLAUDE.md
    let claude_md_path = tpl_dir.join("CLAUDE.md");
    if let Some(md) = &template.claude_md {
        fs::write(&claude_md_path, md)?;
    } else if claude_md_path.exists() {
        fs::remove_file(&claude_md_path)?;
    }

    // Write or remove settings.json
    let settings_path = tpl_dir.join("settings.json");
    if let Some(settings) = &template.settings_json {
        fs::write(&settings_path, settings)?;
    } else if settings_path.exists() {
        fs::remove_file(&settings_path)?;
    }

    Ok(())
}

/// List custom template names from disk
fn list_custom_template_names(paths: &CcenvPaths) -> Vec<String> {
    let templates_dir = paths.templates_dir();
    if !templates_dir.exists() {
        return vec![];
    }

    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&templates_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let meta_path = entry.path().join("template.json");
                if meta_path.exists() {
                    if let Some(name) = entry.file_name().to_str() {
                        names.push(name.to_string());
                    }
                }
            }
        }
    }
    names
}

// ── Public API ─────────────────────────────────────────────────────

/// List all available templates (builtin + custom, merged)
pub fn list_templates(paths: &CcenvPaths) -> Vec<Template> {
    let mut templates = builtin_templates();

    // Append custom templates
    for name in list_custom_template_names(paths) {
        if let Ok(tpl) = read_custom_template(paths, &name) {
            templates.push(tpl);
        }
    }

    templates
}

/// Get a single template by name (with full content)
pub fn get_template(paths: &CcenvPaths, name: &str) -> Result<Template> {
    // Check builtins first
    if let Some(tpl) = builtin_templates().into_iter().find(|t| t.name == name) {
        return Ok(tpl);
    }

    // Then custom
    read_custom_template(paths, name)
}

/// Create a new custom template
pub fn save_template(paths: &CcenvPaths, template: Template) -> Result<()> {
    // Validate name
    validate_template_name(&template.name).map_err(|reason| CcenvError::InvalidTemplateName {
        name: template.name.clone(),
        reason,
    })?;

    // Validate settings_json is valid JSON if provided
    if let Some(ref settings) = template.settings_json {
        serde_json::from_str::<serde_json::Value>(settings).map_err(|e| {
            CcenvError::Config(format!("settings.json is not valid JSON: {}", e))
        })?;
    }

    let _lock = FileLock::acquire(paths)?;

    // Check it doesn't already exist
    let tpl_dir = paths.template_dir(&template.name);
    if tpl_dir.join("template.json").exists() {
        return Err(CcenvError::TemplateAlreadyExists(template.name.clone()));
    }

    let mut tpl = template;
    let now = Utc::now();
    tpl.is_builtin = false;
    tpl.created_at = Some(now);
    tpl.updated_at = Some(now);

    write_custom_template(paths, &tpl)
}

/// Update an existing custom template
pub fn update_template(
    paths: &CcenvPaths,
    name: &str,
    description: Option<String>,
    claude_md: Option<Option<String>>,
    settings_json: Option<Option<String>>,
) -> Result<()> {
    // Cannot update builtins
    if BUILTIN_NAMES.contains(&name) {
        return Err(CcenvError::BuiltinTemplateModification(name.to_string()));
    }

    // Validate settings_json if provided
    if let Some(Some(ref settings)) = settings_json {
        serde_json::from_str::<serde_json::Value>(settings).map_err(|e| {
            CcenvError::Config(format!("settings.json is not valid JSON: {}", e))
        })?;
    }

    let _lock = FileLock::acquire(paths)?;

    let mut tpl = read_custom_template(paths, name)?;

    if let Some(desc) = description {
        tpl.description = desc;
    }
    if let Some(md) = claude_md {
        tpl.claude_md = md;
    }
    if let Some(settings) = settings_json {
        tpl.settings_json = settings;
    }

    tpl.updated_at = Some(Utc::now());

    write_custom_template(paths, &tpl)
}

/// Delete a custom template
pub fn delete_template(paths: &CcenvPaths, name: &str) -> Result<()> {
    // Cannot delete builtins
    if BUILTIN_NAMES.contains(&name) {
        return Err(CcenvError::BuiltinTemplateModification(name.to_string()));
    }

    let _lock = FileLock::acquire(paths)?;

    let tpl_dir = paths.template_dir(name);
    if !tpl_dir.exists() || !tpl_dir.join("template.json").exists() {
        return Err(CcenvError::TemplateNotFound(name.to_string()));
    }

    // Path traversal guard: ensure the resolved path is under templates_dir
    let canonical = tpl_dir
        .canonicalize()
        .map_err(|e| CcenvError::PathError {
            path: tpl_dir.clone(),
            reason: format!("Failed to resolve path: {}", e),
        })?;
    let templates_canonical = paths
        .templates_dir()
        .canonicalize()
        .map_err(|e| CcenvError::PathError {
            path: paths.templates_dir(),
            reason: format!("Failed to resolve templates dir: {}", e),
        })?;
    if !canonical.starts_with(&templates_canonical) {
        return Err(CcenvError::InvalidTemplateName {
            name: name.to_string(),
            reason: "Path traversal detected".to_string(),
        });
    }

    fs::remove_dir_all(&tpl_dir)?;
    Ok(())
}

/// Apply a template to create/overwrite environment files
pub fn apply_template(
    paths: &CcenvPaths,
    env_name: &str,
    template_name: &str,
) -> Result<ApplyResult> {
    let template = get_template(paths, template_name)?;

    let env_dir = paths.env_dir(env_name);
    fs::create_dir_all(&env_dir)?;

    let mut files_written = 0;

    if let Some(md) = &template.claude_md {
        fs::write(env_dir.join("CLAUDE.md"), md)?;
        files_written += 1;
    }

    if let Some(settings) = &template.settings_json {
        fs::write(env_dir.join("settings.json"), settings)?;
        files_written += 1;
    }

    Ok(ApplyResult {
        template_name: template.name.clone(),
        env_name: env_name.to_string(),
        files_written,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup() -> (TempDir, CcenvPaths) {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();
        (tmp, paths)
    }

    #[test]
    fn test_list_templates_includes_builtins() {
        let (_tmp, paths) = setup();
        let templates = list_templates(&paths);
        assert!(templates.len() >= 3);
        assert!(templates.iter().any(|t| t.name == "minimal" && t.is_builtin));
        assert!(templates.iter().any(|t| t.name == "developer" && t.is_builtin));
        assert!(templates.iter().any(|t| t.name == "clean" && t.is_builtin));
    }

    #[test]
    fn test_get_builtin_template() {
        let (_tmp, paths) = setup();
        let tpl = get_template(&paths, "minimal").unwrap();
        assert_eq!(tpl.name, "minimal");
        assert!(tpl.is_builtin);
        assert!(tpl.claude_md.is_some());
    }

    #[test]
    fn test_save_and_get_custom_template() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "my-template".to_string(),
            description: "Custom template".to_string(),
            is_builtin: false,
            claude_md: Some("# My Config\n".to_string()),
            settings_json: Some(r#"{"key": "value"}"#.to_string()),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };

        save_template(&paths, tpl).unwrap();

        // Should appear in list
        let all = list_templates(&paths);
        assert!(all.iter().any(|t| t.name == "my-template" && !t.is_builtin));

        // Should be retrievable
        let loaded = get_template(&paths, "my-template").unwrap();
        assert_eq!(loaded.description, "Custom template");
        assert_eq!(loaded.claude_md.as_deref(), Some("# My Config\n"));
        assert!(loaded.created_at.is_some());
        assert!(loaded.updated_at.is_some());
    }

    #[test]
    fn test_save_duplicate_fails() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "dup-test".to_string(),
            description: "First".to_string(),
            is_builtin: false,
            claude_md: None,
            settings_json: None,
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };

        save_template(&paths, tpl.clone()).unwrap();
        let result = save_template(&paths, tpl);
        assert!(result.is_err());
        match result.unwrap_err() {
            CcenvError::TemplateAlreadyExists(_) => {}
            other => panic!("Expected TemplateAlreadyExists, got: {other}"),
        }
    }

    #[test]
    fn test_save_builtin_name_fails() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "minimal".to_string(),
            description: "Override".to_string(),
            is_builtin: false,
            claude_md: None,
            settings_json: None,
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };

        let result = save_template(&paths, tpl);
        assert!(result.is_err());
    }

    #[test]
    fn test_save_invalid_settings_json() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "bad-json".to_string(),
            description: "Has invalid JSON".to_string(),
            is_builtin: false,
            claude_md: None,
            settings_json: Some("not valid json {{{".to_string()),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };

        let result = save_template(&paths, tpl);
        assert!(result.is_err());
    }

    #[test]
    fn test_update_custom_template() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "updatable".to_string(),
            description: "Original".to_string(),
            is_builtin: false,
            claude_md: Some("# Original\n".to_string()),
            settings_json: Some("{}".to_string()),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };
        save_template(&paths, tpl).unwrap();

        update_template(
            &paths,
            "updatable",
            Some("Updated desc".to_string()),
            Some(Some("# Updated\n".to_string())),
            None,
        )
        .unwrap();

        let loaded = get_template(&paths, "updatable").unwrap();
        assert_eq!(loaded.description, "Updated desc");
        assert_eq!(loaded.claude_md.as_deref(), Some("# Updated\n"));
        // settings_json unchanged
        assert_eq!(loaded.settings_json.as_deref(), Some("{}"));
    }

    #[test]
    fn test_update_builtin_fails() {
        let (_tmp, paths) = setup();
        let result = update_template(&paths, "minimal", Some("New desc".to_string()), None, None);
        assert!(result.is_err());
        match result.unwrap_err() {
            CcenvError::BuiltinTemplateModification(_) => {}
            other => panic!("Expected BuiltinTemplateModification, got: {other}"),
        }
    }

    #[test]
    fn test_delete_custom_template() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "deletable".to_string(),
            description: "Will be deleted".to_string(),
            is_builtin: false,
            claude_md: None,
            settings_json: None,
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };
        save_template(&paths, tpl).unwrap();

        delete_template(&paths, "deletable").unwrap();

        let result = get_template(&paths, "deletable");
        assert!(result.is_err());
    }

    #[test]
    fn test_delete_builtin_fails() {
        let (_tmp, paths) = setup();
        let result = delete_template(&paths, "minimal");
        assert!(result.is_err());
        match result.unwrap_err() {
            CcenvError::BuiltinTemplateModification(_) => {}
            other => panic!("Expected BuiltinTemplateModification, got: {other}"),
        }
    }

    #[test]
    fn test_delete_nonexistent_fails() {
        let (_tmp, paths) = setup();
        let result = delete_template(&paths, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_apply_builtin_template() {
        let (_tmp, paths) = setup();

        let result = apply_template(&paths, "test-env", "minimal").unwrap();
        assert_eq!(result.files_written, 2);

        let env_dir = paths.env_dir("test-env");
        assert!(env_dir.join("CLAUDE.md").exists());
        assert!(env_dir.join("settings.json").exists());

        let md = fs::read_to_string(env_dir.join("CLAUDE.md")).unwrap();
        assert!(md.contains("Chinese-simplified"));
    }

    #[test]
    fn test_apply_custom_template() {
        let (_tmp, paths) = setup();

        let tpl = Template {
            name: "custom-apply".to_string(),
            description: "For apply test".to_string(),
            is_builtin: false,
            claude_md: Some("# Custom\n".to_string()),
            settings_json: Some(r#"{"custom": true}"#.to_string()),
            version: "1.0.0".to_string(),
            created_at: None,
            updated_at: None,
        };
        save_template(&paths, tpl).unwrap();

        let result = apply_template(&paths, "target-env", "custom-apply").unwrap();
        assert_eq!(result.files_written, 2);

        let env_dir = paths.env_dir("target-env");
        let md = fs::read_to_string(env_dir.join("CLAUDE.md")).unwrap();
        assert!(md.contains("Custom"));
    }

    #[test]
    fn test_apply_clean_template() {
        let (_tmp, paths) = setup();

        let result = apply_template(&paths, "clean-env", "clean").unwrap();
        assert_eq!(result.files_written, 1); // only settings.json

        let env_dir = paths.env_dir("clean-env");
        assert!(!env_dir.join("CLAUDE.md").exists());
        assert!(env_dir.join("settings.json").exists());
    }

    #[test]
    fn test_apply_nonexistent_template() {
        let (_tmp, paths) = setup();
        let result = apply_template(&paths, "test", "nonexistent");
        assert!(result.is_err());
    }
}
