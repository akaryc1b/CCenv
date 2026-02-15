// Clone engine — selective environment cloning

use crate::models::managed_paths::{ManagedPath, MANAGED_PATHS};
use crate::parsers::claude_md;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use std::fs;
use std::path::Path;

/// Resource types that can be selectively included/excluded
#[derive(Debug, Clone, PartialEq)]
pub enum ResourceType {
    ClaudeMd,
    Settings,
    Mcp,
    Hooks,
    Skills,
    Commands,
    Agents,
    Rules,
    OutputStyles,
    Hud,
}

impl ResourceType {
    /// Parse from string (case-insensitive)
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "claude-md" | "claudemd" | "claude_md" => Some(Self::ClaudeMd),
            "settings" | "settings-json" => Some(Self::Settings),
            "mcp" | "mcp-json" => Some(Self::Mcp),
            "hooks" => Some(Self::Hooks),
            "skills" => Some(Self::Skills),
            "commands" => Some(Self::Commands),
            "agents" => Some(Self::Agents),
            "rules" => Some(Self::Rules),
            "output-styles" | "output_styles" => Some(Self::OutputStyles),
            "hud" => Some(Self::Hud),
            _ => None,
        }
    }

    /// Get the managed path this resource maps to (without trailing slash)
    fn managed_path(&self) -> &str {
        match self {
            Self::ClaudeMd => "CLAUDE.md",
            Self::Settings => "settings.json",
            Self::Mcp => ".mcp.json",
            Self::Hooks => "hooks",
            Self::Skills => "skills",
            Self::Commands => "commands",
            Self::Agents => "agents",
            Self::Rules => "rules",
            Self::OutputStyles => "output-styles",
            Self::Hud => "hud",
        }
    }

    /// All resource types
    pub fn all() -> Vec<Self> {
        vec![
            Self::ClaudeMd,
            Self::Settings,
            Self::Mcp,
            Self::Hooks,
            Self::Skills,
            Self::Commands,
            Self::Agents,
            Self::Rules,
            Self::OutputStyles,
            Self::Hud,
        ]
    }
}

/// Parse comma-separated resource types
pub fn parse_resource_types(input: &str) -> Result<Vec<ResourceType>> {
    input
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| {
            ResourceType::from_str(s).ok_or_else(|| {
                CcenvError::Config(format!(
                    "Unknown resource type '{}'. Valid types: claude-md, settings, mcp, hooks, skills, commands, agents, rules, output-styles, hud",
                    s
                ))
            })
        })
        .collect()
}

/// Clone filter configuration
#[derive(Debug)]
pub enum CloneFilter {
    /// Copy everything
    Full,
    /// Exclude specific resource types
    Exclude(Vec<ResourceType>),
    /// Only include specific resource types
    Only(Vec<ResourceType>),
    /// Strip specific plugin content from CLAUDE.md
    StripPlugin(Vec<String>),
}

/// Clone result
#[derive(Debug)]
pub struct CloneResult {
    pub source: String,
    pub target: String,
    pub files_copied: usize,
    pub dirs_copied: usize,
    pub resources_skipped: Vec<String>,
    pub plugins_stripped: Vec<String>,
}

/// Clone an environment with selective filtering
pub fn clone_environment(
    paths: &CcenvPaths,
    source: &str,
    target: &str,
    filter: &CloneFilter,
    strip_plugins: &[String],
) -> Result<CloneResult> {
    let source_dir = paths.env_dir(source);
    let target_dir = paths.env_dir(target);

    if !source_dir.exists() {
        return Err(CcenvError::EnvironmentNotFound(source.to_string()));
    }
    if target_dir.exists() {
        return Err(CcenvError::EnvironmentAlreadyExists(target.to_string()));
    }

    fs::create_dir_all(&target_dir)?;

    let included = match filter {
        CloneFilter::Full => ResourceType::all(),
        CloneFilter::Exclude(excluded) => ResourceType::all()
            .into_iter()
            .filter(|r| !excluded.contains(r))
            .collect(),
        CloneFilter::Only(included) => included.clone(),
        CloneFilter::StripPlugin(_) => ResourceType::all(),
    };

    let mut files_copied = 0;
    let mut dirs_copied = 0;
    let mut resources_skipped = Vec::new();

    for managed in MANAGED_PATHS {
        let (rel_path, is_dir) = match managed {
            ManagedPath::File(p) => (*p, false),
            ManagedPath::Dir(p) => (*p, true),
        };

        // Check if this resource type is included
        let resource = ResourceType::all()
            .into_iter()
            .find(|r| r.managed_path() == rel_path);

        if let Some(ref rt) = resource {
            if !included.contains(rt) {
                resources_skipped.push(rel_path.to_string());
                continue;
            }
        }

        let src = source_dir.join(rel_path);
        let dst = target_dir.join(rel_path);

        if is_dir {
            if src.exists() {
                copy_dir_recursive(&src, &dst)?;
                dirs_copied += 1;
            }
        } else if src.exists() {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&src, &dst)?;
            files_copied += 1;
        }
    }

    // Handle plugin stripping from CLAUDE.md
    let mut plugins_stripped = Vec::new();
    if !strip_plugins.is_empty() {
        let md_path = target_dir.join("CLAUDE.md");
        if md_path.exists() {
            if let Ok(content) = fs::read_to_string(&md_path) {
                let doc = claude_md::parse_content(&content, &claude_md::default_markers());
                let new_content = strip_plugins_from_claude_md(&doc, strip_plugins);
                fs::write(&md_path, new_content)?;
                plugins_stripped = strip_plugins.to_vec();
            }
        }
    }

    Ok(CloneResult {
        source: source.to_string(),
        target: target.to_string(),
        files_copied,
        dirs_copied,
        resources_skipped,
        plugins_stripped,
    })
}

fn strip_plugins_from_claude_md(
    doc: &claude_md::ClaudeMdDocument,
    plugins_to_strip: &[String],
) -> String {
    let mut result = String::new();

    for section in &doc.sections {
        match section {
            claude_md::Section::Plugin { plugin_id, .. } => {
                if !plugins_to_strip.contains(plugin_id) {
                    result.push_str(section.content());
                    result.push('\n');
                }
            }
            claude_md::Section::User { .. } => {
                result.push_str(section.content());
                result.push('\n');
            }
        }
    }

    result
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_clone_test() -> (TempDir, CcenvPaths) {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        // Create source environment
        let src = paths.env_dir("source");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("CLAUDE.md"), "User content\n<!-- OMC:START -->\nOMC\n<!-- OMC:END -->").unwrap();
        fs::write(src.join("settings.json"), r#"{"test": true}"#).unwrap();
        fs::create_dir_all(src.join("hooks")).unwrap();
        fs::write(src.join("hooks/test.mjs"), "// hook").unwrap();
        fs::create_dir_all(src.join("skills")).unwrap();
        fs::write(src.join("skills/test.md"), "# skill").unwrap();

        (tmp, paths)
    }

    #[test]
    fn test_clone_full() {
        let (_tmp, paths) = setup_clone_test();
        let result = clone_environment(&paths, "source", "target", &CloneFilter::Full, &[]).unwrap();

        assert_eq!(result.files_copied, 2); // CLAUDE.md + settings.json
        assert_eq!(result.dirs_copied, 2); // hooks + skills
        assert!(paths.env_dir("target").join("CLAUDE.md").exists());
        assert!(paths.env_dir("target").join("hooks/test.mjs").exists());
    }

    #[test]
    fn test_clone_exclude_hooks() {
        let (_tmp, paths) = setup_clone_test();
        let result = clone_environment(
            &paths,
            "source",
            "target",
            &CloneFilter::Exclude(vec![ResourceType::Hooks]),
            &[],
        )
        .unwrap();

        assert!(paths.env_dir("target").join("CLAUDE.md").exists());
        assert!(!paths.env_dir("target").join("hooks").exists());
        assert!(result.resources_skipped.contains(&"hooks".to_string()));
    }

    #[test]
    fn test_clone_only_settings() {
        let (_tmp, paths) = setup_clone_test();
        let result = clone_environment(
            &paths,
            "source",
            "target",
            &CloneFilter::Only(vec![ResourceType::Settings]),
            &[],
        )
        .unwrap();

        assert!(paths.env_dir("target").join("settings.json").exists());
        assert!(!paths.env_dir("target").join("CLAUDE.md").exists());
        assert_eq!(result.files_copied, 1);
    }

    #[test]
    fn test_clone_strip_plugin() {
        let (_tmp, paths) = setup_clone_test();
        let result = clone_environment(
            &paths,
            "source",
            "target",
            &CloneFilter::Full,
            &["omc".to_string()],
        )
        .unwrap();

        let md = fs::read_to_string(paths.env_dir("target").join("CLAUDE.md")).unwrap();
        assert!(md.contains("User content"));
        assert!(!md.contains("OMC:START"));
        assert_eq!(result.plugins_stripped, vec!["omc"]);
    }

    #[test]
    fn test_clone_nonexistent_source() {
        let (_tmp, paths) = setup_clone_test();
        let result = clone_environment(&paths, "nonexistent", "target", &CloneFilter::Full, &[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_resource_types() {
        let types = parse_resource_types("hooks,skills,agents").unwrap();
        assert_eq!(types.len(), 3);
        assert!(types.contains(&ResourceType::Hooks));
        assert!(types.contains(&ResourceType::Skills));
        assert!(types.contains(&ResourceType::Agents));
    }
}
