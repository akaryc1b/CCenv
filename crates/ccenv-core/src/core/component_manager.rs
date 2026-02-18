// Component Manager — environment-level component operations
//
// Components (hooks, skills, commands, agents) are environment-level resources,
// NOT plugin-level resources. The filesystem (~/.claude/hooks/ etc.) uses flat
// shared namespaces without per-plugin partitioning.
//
// This module provides:
// - list_components(): enumerate all components in an environment
// - copy_components(): copy specific components between environments

use crate::models::managed_paths::is_passthrough_path;
use crate::storage::filesystem::{copy_dir_deref, copy_file_deref};
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use crate::utils::lock::FileLock;
use std::path::Path;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// Component types in an environment
#[derive(Debug, Clone, PartialEq)]
pub enum ComponentType {
    Hook,    // hooks/<name>  (file)
    Skill,   // skills/<name> (directory)
    Command, // commands/<name> (directory)
    Agent,   // agents/<name> (directory)
}

impl ComponentType {
    pub fn dir_name(&self) -> &'static str {
        match self {
            ComponentType::Hook => "hooks",
            ComponentType::Skill => "skills",
            ComponentType::Command => "commands",
            ComponentType::Agent => "agents",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "hooks" | "hook" => Some(Self::Hook),
            "skills" | "skill" => Some(Self::Skill),
            "commands" | "command" => Some(Self::Command),
            "agents" | "agent" => Some(Self::Agent),
            _ => None,
        }
    }
}

/// A single component entry
#[derive(Debug, Clone)]
pub struct ComponentEntry {
    pub component_type: ComponentType,
    pub name: String,            // Original name without .disabled suffix
    pub is_passthrough: bool,    // e.g., skills/skill-creator
    pub is_disabled: bool,       // Whether the component has a .disabled suffix
}

/// Full component inventory for an environment
#[derive(Debug, Clone)]
pub struct EnvironmentComponents {
    pub env_name: String,
    pub hooks: Vec<ComponentEntry>,
    pub skills: Vec<ComponentEntry>,
    pub commands: Vec<ComponentEntry>,
    pub agents: Vec<ComponentEntry>,
}

/// Result of a component copy operation
#[derive(Debug)]
pub struct CopyComponentsResult {
    pub copied: Vec<String>,           // "hooks/keyword-detector.mjs"
    pub skipped: Vec<String>,          // already exists, overwrite=false
    pub failed: Vec<(String, String)>, // (path, reason)
}

// ---------------------------------------------------------------------------
// ComponentManager
// ---------------------------------------------------------------------------

pub struct ComponentManager {
    paths: CcenvPaths,
}

impl ComponentManager {
    pub fn new(paths: CcenvPaths) -> Self {
        Self { paths }
    }

    /// List all components in an environment.
    ///
    /// For the active environment: scans ~/.claude/ directly.
    /// For non-active environments: scans ~/.ccenv/envs/<name>/.
    pub fn list_components(&self, env_name: &str) -> Result<EnvironmentComponents> {
        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;

        let scan_dir = if env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(env_name)
        };

        Ok(EnvironmentComponents {
            env_name: env_name.to_string(),
            hooks: self.scan_components(&scan_dir, ComponentType::Hook),
            skills: self.scan_components(&scan_dir, ComponentType::Skill),
            commands: self.scan_components(&scan_dir, ComponentType::Command),
            agents: self.scan_components(&scan_dir, ComponentType::Agent),
        })
    }

    /// Copy specific components between environments.
    ///
    /// Security: validates component names against path traversal.
    /// Passthrough: refuses to copy passthrough paths.
    /// File ops: delegates to filesystem.rs copy_file_deref / copy_dir_deref.
    pub fn copy_components(
        &self,
        from_env: &str,
        to_env: &str,
        components: &[(String, String)], // [(type, name), ...]
        overwrite: bool,
    ) -> Result<CopyComponentsResult> {
        // Prevent same-environment copy
        if from_env == to_env {
            return Err(CcenvError::InvalidInput(
                "Cannot copy components within the same environment".to_string(),
            ));
        }

        let db = self.open_db()?;
        let src_env = db
            .get_environment(from_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(from_env.to_string()))?;
        let dst_env = db
            .get_environment(to_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(to_env.to_string()))?;

        // Resolve source/destination base dirs
        let src_base = if src_env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(from_env)
        };
        let dst_base = if dst_env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(to_env)
        };

        let mut result = CopyComponentsResult {
            copied: Vec::new(),
            skipped: Vec::new(),
            failed: Vec::new(),
        };

        for (type_str, name) in components {
            let rel_path = format!("{}/{}", type_str, name);

            // 1. Validate component type
            let comp_type = match ComponentType::from_str(type_str) {
                Some(ct) => ct,
                None => {
                    result
                        .failed
                        .push((rel_path, "invalid component type".into()));
                    continue;
                }
            };

            // 2. Security: path traversal validation
            if !is_safe_component_name(name) {
                result
                    .failed
                    .push((rel_path, "invalid component name (path traversal)".into()));
                continue;
            }

            // 3. Passthrough check
            if is_passthrough_path(&rel_path) {
                result.failed.push((
                    rel_path,
                    "passthrough path, managed by cc-switch".into(),
                ));
                continue;
            }

            // 4. Resolve source path and verify existence (check normal then disabled)
            let normal_src = src_base.join(comp_type.dir_name()).join(name);
            let disabled_src = src_base
                .join(comp_type.dir_name())
                .join(format!("{}.disabled", name));
            let (src_path, is_src_disabled) = if normal_src.exists() {
                (normal_src, false)
            } else if disabled_src.exists() {
                (disabled_src, true)
            } else {
                result
                    .failed
                    .push((rel_path, "source not found".into()));
                continue;
            };

            // 5. Check destination (preserve disabled state from source)
            let dst_name = if is_src_disabled {
                format!("{}.disabled", name)
            } else {
                name.to_string()
            };
            let dst_path = dst_base.join(comp_type.dir_name()).join(&dst_name);
            if dst_path.exists() && !overwrite {
                result.skipped.push(rel_path);
                continue;
            }

            // 6. Perform copy using filesystem.rs utilities
            let copy_result = match comp_type {
                ComponentType::Hook => {
                    // Hooks are files
                    if let Some(parent) = dst_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    copy_file_deref(&src_path, &dst_path)
                }
                ComponentType::Skill | ComponentType::Command | ComponentType::Agent => {
                    // Skills/commands/agents are directories
                    if dst_path.exists() {
                        std::fs::remove_dir_all(&dst_path)?;
                    }
                    copy_dir_deref(&src_path, &dst_path)
                }
            };

            match copy_result {
                Ok(()) => result.copied.push(rel_path),
                Err(e) => result.failed.push((rel_path, e.to_string())),
            }
        }

        // 7. If target is active env, sync copied paths to snapshot dir.
        //    Failure is non-fatal (main copy already succeeded).
        if dst_env.is_active && !result.copied.is_empty() {
            if let Err(e) = self.sync_copied_to_snapshot(to_env, &result.copied) {
                log::warn!("snapshot sync failed (non-fatal): {}", e);
            }
        }

        Ok(result)
    }

    /// Enable or disable a component by renaming with .disabled suffix.
    ///
    /// - Disable: hooks/my-hook.mjs -> hooks/my-hook.mjs.disabled
    /// - Enable:  hooks/my-hook.mjs.disabled -> hooks/my-hook.mjs
    pub fn set_component_enabled(
        &self,
        env_name: &str,
        component_type: &str,
        name: &str,
        enabled: bool,
    ) -> Result<()> {
        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;

        // 1. Validate component type
        let comp_type = ComponentType::from_str(component_type)
            .ok_or_else(|| CcenvError::Config(format!("Invalid component type: {}", component_type)))?;

        // 2. Validate component name (original name, no .disabled suffix)
        if !is_safe_component_name(name) {
            return Err(CcenvError::Config(format!("Invalid component name: {}", name)));
        }

        // 3. Check passthrough — refuse toggle
        let rel_path = format!("{}/{}", comp_type.dir_name(), name);
        if is_passthrough_path(&rel_path) {
            return Err(CcenvError::Config(
                "Cannot toggle passthrough components".into(),
            ));
        }

        // 4. Determine scan directory
        let scan_dir = if env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(env_name)
        };

        // 5. Calculate source and target paths
        let base = scan_dir.join(comp_type.dir_name());
        let normal_path = base.join(name);
        let disabled_path = base.join(format!("{}.disabled", name));

        if enabled {
            // Enable: rename .disabled -> normal
            if !disabled_path.exists() {
                if normal_path.exists() {
                    return Ok(()); // Already enabled, noop
                }
                return Err(CcenvError::Config(format!(
                    "Component not found: {}",
                    rel_path
                )));
            }
            std::fs::rename(&disabled_path, &normal_path)?;
        } else {
            // Disable: rename normal -> .disabled
            if !normal_path.exists() {
                if disabled_path.exists() {
                    return Ok(()); // Already disabled, noop
                }
                return Err(CcenvError::Config(format!(
                    "Component not found: {}",
                    rel_path
                )));
            }
            std::fs::rename(&normal_path, &disabled_path)?;
        }

        // 6. If active env: sync change to snapshot directory
        if env.is_active {
            let env_dir = self.paths.env_dir(env_name);
            let env_base = env_dir.join(comp_type.dir_name());
            std::fs::create_dir_all(&env_base)?;

            let env_normal = env_base.join(name);
            let env_disabled = env_base.join(format!("{}.disabled", name));

            if enabled {
                // Sync: remove disabled, copy normal
                if env_disabled.exists() {
                    if env_disabled.is_dir() {
                        std::fs::remove_dir_all(&env_disabled)?;
                    } else {
                        std::fs::remove_file(&env_disabled)?;
                    }
                }
                // Copy from claude_dir to env_dir
                if normal_path.is_dir() {
                    if env_normal.exists() {
                        std::fs::remove_dir_all(&env_normal)?;
                    }
                    copy_dir_deref(&normal_path, &env_normal)?;
                } else {
                    copy_file_deref(&normal_path, &env_normal)?;
                }
            } else {
                // Sync: remove normal, copy disabled
                if env_normal.exists() {
                    if env_normal.is_dir() {
                        std::fs::remove_dir_all(&env_normal)?;
                    } else {
                        std::fs::remove_file(&env_normal)?;
                    }
                }
                if disabled_path.is_dir() {
                    if env_disabled.exists() {
                        std::fs::remove_dir_all(&env_disabled)?;
                    }
                    copy_dir_deref(&disabled_path, &env_disabled)?;
                } else {
                    copy_file_deref(&disabled_path, &env_disabled)?;
                }
            }
        }

        Ok(())
    }

    // --- Internal helpers ---

    fn scan_components(&self, base_dir: &Path, comp_type: ComponentType) -> Vec<ComponentEntry> {
        let dir = base_dir.join(comp_type.dir_name());
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let mut components = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let is_match = match comp_type {
                ComponentType::Hook => path.is_file(),
                _ => path.is_dir(),
            };
            if !is_match {
                continue;
            }
            if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                // Detect .disabled suffix and strip it for the canonical name
                let (original_name, is_disabled) =
                    if let Some(stripped) = file_name.strip_suffix(".disabled") {
                        (stripped.to_string(), true)
                    } else {
                        (file_name.to_string(), false)
                    };

                let rel = format!("{}/{}", comp_type.dir_name(), original_name);
                components.push(ComponentEntry {
                    component_type: comp_type.clone(),
                    name: original_name,
                    is_passthrough: is_passthrough_path(&rel),
                    is_disabled,
                });
            }
        }
        components.sort_by(|a, b| a.name.cmp(&b.name));
        components
    }

    fn sync_copied_to_snapshot(&self, env_name: &str, copied: &[String]) -> Result<()> {
        let claude_dir = self.paths.claude_dir();
        let env_dir = self.paths.env_dir(env_name);
        for rel_path in copied {
            let src = claude_dir.join(rel_path);
            let dst = env_dir.join(rel_path);
            if src.is_file() {
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                copy_file_deref(&src, &dst)?;
            } else if src.is_dir() {
                if dst.exists() {
                    std::fs::remove_dir_all(&dst)?;
                }
                copy_dir_deref(&src, &dst)?;
            }
        }
        Ok(())
    }

    fn open_db(&self) -> Result<crate::storage::database::Database> {
        if !self.paths.is_initialized() {
            return Err(CcenvError::DatabaseNotInitialized);
        }
        crate::storage::database::Database::open(&self.paths)
    }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Validate component name to prevent path traversal attacks.
///
/// Rejects: "..", absolute paths, path separators, null bytes,
/// hidden files (. prefix), dash prefix, empty/whitespace-only, >255 chars.
fn is_safe_component_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    if name.trim().is_empty() {
        return false;
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') || name.contains('\0') {
        return false;
    }
    if name.starts_with('.') || name.starts_with('-') {
        return false;
    }
    true
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::env_manager::EnvManager;
    use std::fs;
    use tempfile::TempDir;

    fn setup_test_env() -> (TempDir, CcenvPaths) {
        let tmp = TempDir::new().unwrap();
        let base_dir = tmp.path().join("ccenv");
        let claude_dir = tmp.path().join("claude");

        fs::create_dir_all(&claude_dir).unwrap();

        // Minimal CLAUDE.md + settings.json for init
        fs::write(claude_dir.join("CLAUDE.md"), "# Test").unwrap();
        fs::write(
            claude_dir.join("settings.json"),
            r#"{"enabledPlugins": {}}"#,
        )
        .unwrap();

        // Create component directories
        let hooks_dir = claude_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        fs::write(hooks_dir.join("keyword-detector.mjs"), "// hook").unwrap();
        fs::write(hooks_dir.join("persistent-mode.mjs"), "// hook").unwrap();
        fs::write(hooks_dir.join("custom-hook.mjs"), "// custom").unwrap();

        let skills_dir = claude_dir.join("skills");
        fs::create_dir_all(skills_dir.join("autopilot")).unwrap();
        fs::create_dir_all(skills_dir.join("ralph")).unwrap();
        fs::create_dir_all(skills_dir.join("skill-creator")).unwrap(); // passthrough

        let commands_dir = claude_dir.join("commands");
        fs::create_dir_all(commands_dir.join("cancel")).unwrap();

        let agents_dir = claude_dir.join("agents");
        fs::create_dir_all(agents_dir.join("executor")).unwrap();

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        (tmp, paths)
    }

    fn init_env(paths: &CcenvPaths) {
        let mgr = EnvManager::new(paths.clone());
        mgr.init().unwrap();
    }

    // --- is_safe_component_name tests ---

    #[test]
    fn test_safe_component_name_valid() {
        assert!(is_safe_component_name("keyword-detector.mjs"));
        assert!(is_safe_component_name("autopilot"));
        assert!(is_safe_component_name("my_hook_v2.js"));
    }

    #[test]
    fn test_safe_component_name_path_traversal() {
        assert!(!is_safe_component_name("../etc/passwd"));
        assert!(!is_safe_component_name("foo/bar"));
        assert!(!is_safe_component_name("foo\\bar"));
    }

    #[test]
    fn test_safe_component_name_empty() {
        assert!(!is_safe_component_name(""));
    }

    #[test]
    fn test_safe_component_name_hidden() {
        assert!(!is_safe_component_name(".hidden"));
    }

    #[test]
    fn test_safe_component_name_null_byte() {
        assert!(!is_safe_component_name("foo\0bar"));
    }

    #[test]
    fn test_safe_component_name_whitespace_only() {
        assert!(!is_safe_component_name("   "));
    }

    #[test]
    fn test_safe_component_name_too_long() {
        let long_name = "a".repeat(256);
        assert!(!is_safe_component_name(&long_name));
        let ok_name = "a".repeat(255);
        assert!(is_safe_component_name(&ok_name));
    }

    #[test]
    fn test_safe_component_name_dash_prefix() {
        assert!(!is_safe_component_name("-flag"));
    }

    // --- scan_components tests ---

    #[test]
    fn test_scan_components_empty_dir() {
        let tmp = TempDir::new().unwrap();
        let mgr = ComponentManager::new(CcenvPaths::with_dirs(
            tmp.path().join("base"),
            tmp.path().join("claude"),
        ));
        let result = mgr.scan_components(tmp.path(), ComponentType::Hook);
        assert!(result.is_empty());
    }

    #[test]
    fn test_scan_components_hooks() {
        let (tmp, paths) = setup_test_env();
        let mgr = ComponentManager::new(paths.clone());
        let hooks = mgr.scan_components(tmp.path().join("claude").as_path(), ComponentType::Hook);
        assert_eq!(hooks.len(), 3);
        assert!(hooks.iter().any(|h| h.name == "keyword-detector.mjs"));
        assert!(hooks.iter().any(|h| h.name == "persistent-mode.mjs"));
        assert!(hooks.iter().any(|h| h.name == "custom-hook.mjs"));
        // Hooks are files, not passthrough
        assert!(hooks.iter().all(|h| !h.is_passthrough));
    }

    #[test]
    fn test_scan_components_skills_with_passthrough() {
        let (tmp, paths) = setup_test_env();
        let mgr = ComponentManager::new(paths.clone());
        let skills =
            mgr.scan_components(tmp.path().join("claude").as_path(), ComponentType::Skill);
        assert_eq!(skills.len(), 3);

        let creator = skills.iter().find(|s| s.name == "skill-creator").unwrap();
        assert!(creator.is_passthrough);

        let autopilot = skills.iter().find(|s| s.name == "autopilot").unwrap();
        assert!(!autopilot.is_passthrough);
    }

    // --- list_components integration test ---

    #[test]
    fn test_list_components_active_env() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = ComponentManager::new(paths.clone());
        let components = mgr.list_components("default").unwrap();

        assert_eq!(components.env_name, "default");
        assert_eq!(components.hooks.len(), 3);
        assert_eq!(components.skills.len(), 3);
        assert_eq!(components.commands.len(), 1);
        assert_eq!(components.agents.len(), 1);
    }

    #[test]
    fn test_list_components_env_not_found() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr.list_components("nonexistent");
        assert!(result.is_err());
    }

    // --- copy_components tests ---

    #[test]
    fn test_copy_components_same_env_rejected() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr.copy_components(
            "default",
            "default",
            &[("hooks".into(), "custom-hook.mjs".into())],
            false,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_copy_components_passthrough_rejected() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        // Create a second env
        let env_mgr = EnvManager::new(paths.clone());
        env_mgr
            .create("test-target", Some("default"), false, None)
            .unwrap();

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr
            .copy_components(
                "default",
                "test-target",
                &[("skills".into(), "skill-creator".into())],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert_eq!(result.failed.len(), 1);
        assert!(result.failed[0].1.contains("passthrough"));
    }

    #[test]
    fn test_copy_components_invalid_name_rejected() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let env_mgr = EnvManager::new(paths.clone());
        env_mgr
            .create("test-target", Some("default"), false, None)
            .unwrap();

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr
            .copy_components(
                "default",
                "test-target",
                &[("hooks".into(), "../etc/passwd".into())],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert_eq!(result.failed.len(), 1);
        assert!(result.failed[0].1.contains("path traversal"));
    }

    #[test]
    fn test_copy_components_invalid_type_rejected() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let env_mgr = EnvManager::new(paths.clone());
        env_mgr
            .create("test-target", Some("default"), false, None)
            .unwrap();

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr
            .copy_components(
                "default",
                "test-target",
                &[("invalid_type".into(), "some-file".into())],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert_eq!(result.failed.len(), 1);
        assert!(result.failed[0].1.contains("invalid component type"));
    }

    #[test]
    fn test_copy_components_source_not_found() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let env_mgr = EnvManager::new(paths.clone());
        env_mgr
            .create("test-target", Some("default"), false, None)
            .unwrap();

        let mgr = ComponentManager::new(paths.clone());
        let result = mgr
            .copy_components(
                "default",
                "test-target",
                &[("hooks".into(), "nonexistent.mjs".into())],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert_eq!(result.failed.len(), 1);
        assert!(result.failed[0].1.contains("source not found"));
    }
}
