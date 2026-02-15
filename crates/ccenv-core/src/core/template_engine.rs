// Template engine — predefined environment templates

use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use std::fs;

/// A predefined environment template
#[derive(Debug, Clone)]
pub struct Template {
    pub name: String,
    pub description: String,
    pub claude_md: Option<String>,
    pub settings_json: Option<String>,
}

/// List all available templates
pub fn list_templates() -> Vec<Template> {
    vec![
        Template {
            name: "minimal".to_string(),
            description: "Bare minimum — clean CLAUDE.md with basic instructions".to_string(),
            claude_md: Some("# Claude Code Configuration\n\nAlways respond in Chinese-simplified\n".to_string()),
            settings_json: Some(r#"{
  "alwaysThinkingEnabled": true
}"#.to_string()),
        },
        Template {
            name: "developer".to_string(),
            description: "Developer setup — thinking enabled, common output style".to_string(),
            claude_md: Some("# Claude Code Configuration\n\nAlways respond in Chinese-simplified\n\n## Coding Standards\n- Follow existing code conventions\n- Write tests for new features\n- Use descriptive variable names\n".to_string()),
            settings_json: Some(r#"{
  "alwaysThinkingEnabled": true,
  "outputStyle": "engineer-professional"
}"#.to_string()),
        },
        Template {
            name: "clean".to_string(),
            description: "Empty — no plugins, no configuration".to_string(),
            claude_md: None,
            settings_json: Some("{}".to_string()),
        },
    ]
}

/// Apply a template to create/overwrite environment files
pub fn apply_template(
    paths: &CcenvPaths,
    env_name: &str,
    template_name: &str,
) -> Result<ApplyResult> {
    let template = list_templates()
        .into_iter()
        .find(|t| t.name == template_name)
        .ok_or_else(|| {
            CcenvError::Config(format!(
                "Template '{}' not found. Available: {}",
                template_name,
                list_templates()
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;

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

/// Result of applying a template
#[derive(Debug)]
pub struct ApplyResult {
    pub template_name: String,
    pub env_name: String,
    pub files_written: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_list_templates() {
        let templates = list_templates();
        assert!(templates.len() >= 3);
        assert!(templates.iter().any(|t| t.name == "minimal"));
        assert!(templates.iter().any(|t| t.name == "developer"));
        assert!(templates.iter().any(|t| t.name == "clean"));
    }

    #[test]
    fn test_apply_minimal_template() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let result = apply_template(&paths, "test-env", "minimal").unwrap();
        assert_eq!(result.files_written, 2);

        let env_dir = paths.env_dir("test-env");
        assert!(env_dir.join("CLAUDE.md").exists());
        assert!(env_dir.join("settings.json").exists());

        let md = fs::read_to_string(env_dir.join("CLAUDE.md")).unwrap();
        assert!(md.contains("Chinese-simplified"));
    }

    #[test]
    fn test_apply_clean_template() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let result = apply_template(&paths, "clean-env", "clean").unwrap();
        assert_eq!(result.files_written, 1); // only settings.json

        let env_dir = paths.env_dir("clean-env");
        assert!(!env_dir.join("CLAUDE.md").exists());
        assert!(env_dir.join("settings.json").exists());
    }

    #[test]
    fn test_apply_nonexistent_template() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let result = apply_template(&paths, "test", "nonexistent");
        assert!(result.is_err());
    }
}
