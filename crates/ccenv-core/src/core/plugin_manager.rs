// Plugin Manager — CRUD operations for plugins within environments
//
// Coordinates plugin detection, settings.json manipulation, database persistence,
// and CLAUDE.md section management. Acts as the bridge between:
// - plugin_detector (scan/discover)
// - settings_json (enable/disable in settings)
// - database (persist plugin records + file registry)
// - claude_md (section analysis)

use crate::parsers::plugin_detector::{self, DetectionSource};
use crate::parsers::settings_json;
use crate::storage::database::{Database, PluginRecord};
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};

/// Result of a plugin scan operation
#[derive(Debug)]
pub struct ScanResult {
    pub env_name: String,
    pub plugins_found: usize,
    pub plugins_added: usize,
    pub plugins_updated: usize,
}

/// Result of a plugin sync operation
#[derive(Debug)]
pub struct SyncResult {
    pub env_name: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub updated: Vec<String>,
}

/// Result of cross-environment plugin copy
#[derive(Debug)]
pub struct CopyPluginsResult {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
}

/// Plugin info combining DB record with live detection data
#[derive(Debug)]
pub struct PluginInfo {
    pub plugin_id: String,
    pub display_name: String,
    pub version: Option<String>,
    pub plugin_type: String,
    pub status: String,
    pub detection_sources: Vec<String>,
    pub claude_md_lines: usize,
    pub hooks_count: usize,
    pub skills_count: usize,
    pub commands_count: usize,
    pub agents_count: usize,
    pub settings_keys: Vec<String>,
    /// Specific hook file names attributed to this plugin (from known_files)
    pub hooks: Vec<String>,
    /// Specific skill names attributed to this plugin (from known_files)
    pub skills: Vec<String>,
    /// Specific command names attributed to this plugin (from known_files)
    pub commands: Vec<String>,
    /// Specific agent names attributed to this plugin (from known_files)
    pub agents: Vec<String>,
}

/// High-level plugin management operations
pub struct PluginManager {
    paths: CcenvPaths,
}

impl PluginManager {
    pub fn new(paths: CcenvPaths) -> Self {
        Self { paths }
    }

    /// Scan current ~/.claude/ for plugins and register them in the active environment's DB.
    ///
    /// This is the primary discovery mechanism. It uses plugin_detector to find plugins,
    /// then upserts them into the database.
    pub fn scan(&self) -> Result<ScanResult> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        let detected = plugin_detector::scan_plugins(self.paths.claude_dir());

        let mut added = 0usize;
        let mut updated = 0usize;

        for dp in &detected {
            let existing = db.get_plugin(&active.id, &dp.plugin_id)?;

            if let Some(_record) = existing {
                // Update metadata
                db.update_plugin_metadata(
                    &active.id,
                    &dp.plugin_id,
                    dp.version.as_deref(),
                    dp.claude_md_lines as i32,
                    dp.hooks.len() as i32,
                    dp.skills.len() as i32,
                    dp.commands.len() as i32,
                    dp.agents.len() as i32,
                )?;
                updated += 1;
            } else {
                // Insert new plugin
                let source = detection_sources_str(&dp.detection_sources);
                db.insert_plugin(
                    &active.id,
                    &dp.plugin_id,
                    &dp.display_name,
                    dp.version.as_deref(),
                    Some(&source),
                    dp.plugin_type.as_str(),
                    dp.claude_md_lines as i32,
                    dp.hooks.len() as i32,
                    dp.skills.len() as i32,
                    dp.commands.len() as i32,
                    dp.agents.len() as i32,
                    100, // default priority
                )?;
                added += 1;
            }
        }

        // Clean up orphan records: remove DB entries that are no longer detected.
        // This handles plugin_id renames (e.g. "oh-my-claudecode" -> "omc").
        let detected_ids: std::collections::HashSet<&str> =
            detected.iter().map(|dp| dp.plugin_id.as_str()).collect();
        let db_plugins = db.list_plugins(&active.id)?;
        for db_plugin in &db_plugins {
            if !detected_ids.contains(db_plugin.plugin_id.as_str()) {
                db.delete_plugin_files(&active.id, &db_plugin.plugin_id)?;
                db.delete_plugin(&active.id, &db_plugin.plugin_id)?;
            }
        }

        Ok(ScanResult {
            env_name: active.name,
            plugins_found: detected.len(),
            plugins_added: added,
            plugins_updated: updated,
        })
    }

    /// List all plugins in the active environment (from DB).
    pub fn list(&self) -> Result<Vec<PluginRecord>> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        db.list_plugins(&active.id)
    }

    /// Get detailed info about a specific plugin.
    ///
    /// Combines DB record with live detection data for a comprehensive view.
    pub fn info(&self, plugin_id: &str) -> Result<PluginInfo> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        // Try DB first
        let record = db.get_plugin(&active.id, plugin_id)?;

        // Also do a live scan to get detection sources and settings keys
        let detected = plugin_detector::scan_plugins(self.paths.claude_dir());
        let live = detected.iter().find(|d| d.plugin_id == plugin_id);

        match (record, live) {
            (Some(rec), Some(det)) => Ok(PluginInfo {
                plugin_id: rec.plugin_id,
                display_name: rec.display_name,
                version: rec.version.or(det.version.clone()),
                plugin_type: rec.plugin_type,
                status: rec.status,
                detection_sources: det
                    .detection_sources
                    .iter()
                    .map(detection_source_label)
                    .collect(),
                claude_md_lines: det.claude_md_lines,
                hooks_count: det.hooks.len(),
                skills_count: det.skills.len(),
                commands_count: det.commands.len(),
                agents_count: det.agents.len(),
                settings_keys: det.settings_keys.clone(),
                hooks: det.hooks.clone(),
                skills: det.skills.clone(),
                commands: det.commands.clone(),
                agents: det.agents.clone(),
            }),
            (Some(rec), None) => Ok(PluginInfo {
                plugin_id: rec.plugin_id,
                display_name: rec.display_name,
                version: rec.version,
                plugin_type: rec.plugin_type,
                status: rec.status,
                detection_sources: vec![],
                claude_md_lines: rec.claude_md_lines as usize,
                hooks_count: rec.hooks_count as usize,
                skills_count: rec.skills_count as usize,
                commands_count: rec.commands_count as usize,
                agents_count: rec.agents_count as usize,
                settings_keys: vec![],
                hooks: vec![],
                skills: vec![],
                commands: vec![],
                agents: vec![],
            }),
            (None, Some(det)) => Ok(PluginInfo {
                plugin_id: det.plugin_id.clone(),
                display_name: det.display_name.clone(),
                version: det.version.clone(),
                plugin_type: det.plugin_type.as_str().to_string(),
                status: "detected".to_string(),
                detection_sources: det
                    .detection_sources
                    .iter()
                    .map(detection_source_label)
                    .collect(),
                claude_md_lines: det.claude_md_lines,
                hooks_count: det.hooks.len(),
                skills_count: det.skills.len(),
                commands_count: det.commands.len(),
                agents_count: det.agents.len(),
                settings_keys: det.settings_keys.clone(),
                hooks: det.hooks.clone(),
                skills: det.skills.clone(),
                commands: det.commands.clone(),
                agents: det.agents.clone(),
            }),
            (None, None) => Err(CcenvError::PluginNotFound(plugin_id.to_string())),
        }
    }

    /// Enable a plugin in settings.json (for declaration-only plugins).
    ///
    /// Adds the plugin key to enabledPlugins in ~/.claude/settings.json.
    pub fn enable(&self, plugin_id: &str) -> Result<()> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        // Find the settings key for this plugin
        let settings_key = self.resolve_settings_key(plugin_id)?;

        // Update settings.json
        let settings_path = self.paths.claude_path("settings.json");
        if settings_path.exists() {
            let mut doc = settings_json::parse(&settings_path)
                .map_err(|e| CcenvError::Config(format!("Failed to parse settings.json: {}", e)))?;
            doc.enable_plugin(&settings_key);
            doc.write_to(&settings_path)
                .map_err(|e| CcenvError::Config(format!("Failed to write settings.json: {}", e)))?;
        }

        // Update DB status if plugin is registered
        if db.get_plugin(&active.id, plugin_id)?.is_some() {
            db.update_plugin_status(&active.id, plugin_id, "enabled")?;
        }

        // Also update env snapshot
        self.snapshot_settings_to_env(&active.name)?;

        Ok(())
    }

    /// Disable a plugin in settings.json.
    ///
    /// Removes the plugin key from enabledPlugins.
    pub fn disable(&self, plugin_id: &str) -> Result<()> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        let settings_key = self.resolve_settings_key(plugin_id)?;

        // Update settings.json
        let settings_path = self.paths.claude_path("settings.json");
        if settings_path.exists() {
            let mut doc = settings_json::parse(&settings_path)
                .map_err(|e| CcenvError::Config(format!("Failed to parse settings.json: {}", e)))?;
            doc.disable_plugin(&settings_key);
            doc.write_to(&settings_path)
                .map_err(|e| CcenvError::Config(format!("Failed to write settings.json: {}", e)))?;
        }

        // Update DB status
        if db.get_plugin(&active.id, plugin_id)?.is_some() {
            db.update_plugin_status(&active.id, plugin_id, "disabled")?;
        }

        // Sync env snapshot
        self.snapshot_settings_to_env(&active.name)?;

        Ok(())
    }

    /// List plugins for a specific environment by name (read-only, no active env requirement).
    pub fn list_for_env(&self, env_name: &str) -> Result<Vec<PluginRecord>> {
        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;
        db.list_plugins(&env.id)
    }

    /// Set plugin status for a specific environment.
    ///
    /// For the active environment, delegates to existing `enable()`/`disable()` which handle
    /// `~/.claude/settings.json` + DB + env snapshot.
    ///
    /// For non-active environments, directly modifies:
    /// 1. DB plugin status
    /// 2. The env's snapshot settings.json at `~/.ccenv/envs/<env>/settings.json`
    ///
    /// This ensures TransactionEngine will restore the correct state when switching.
    pub fn set_plugin_status_for_env(
        &self,
        env_name: &str,
        plugin_id: &str,
        status: &str,
    ) -> Result<()> {
        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;

        // If this is the active environment, delegate to existing enable/disable
        // which also updates ~/.claude/settings.json
        if env.is_active {
            return match status {
                "enabled" => self.enable(plugin_id),
                "disabled" => self.disable(plugin_id),
                _ => Err(CcenvError::Config(format!("Invalid status: {}", status))),
            };
        }

        // Non-active environment: update DB + snapshot settings.json
        let settings_key = self.resolve_settings_key(plugin_id)?;

        // 1. Update DB status
        if db.get_plugin(&env.id, plugin_id)?.is_none() {
            return Err(CcenvError::PluginNotFound(plugin_id.to_string()));
        }
        db.update_plugin_status(&env.id, plugin_id, status)?;

        // 2. Update the env's snapshot settings.json
        let env_settings_path = self.paths.env_dir(env_name).join("settings.json");
        if env_settings_path.exists() {
            let mut doc = settings_json::parse(&env_settings_path).map_err(|e| {
                CcenvError::Config(format!(
                    "Failed to parse {}/settings.json: {}",
                    env_name, e
                ))
            })?;
            match status {
                "enabled" => doc.enable_plugin(&settings_key),
                "disabled" => doc.disable_plugin(&settings_key),
                _ => {}
            }
            doc.write_to(&env_settings_path).map_err(|e| {
                CcenvError::Config(format!(
                    "Failed to write {}/settings.json: {}",
                    env_name, e
                ))
            })?;
        }

        Ok(())
    }

    /// Copy plugin records from source env to target env (plugins table only, no file_registry).
    ///
    /// Uses a transaction to ensure atomicity. When overwrite=true, also cleans up
    /// associated file_registry entries for the overwritten plugin in the target env.
    ///
    /// After copying, the target env should run `scan` to rebuild file_registry.
    pub fn copy_plugins(
        &self,
        from_env: &str,
        to_env: &str,
        plugin_ids: &[String],
        overwrite: bool,
    ) -> Result<CopyPluginsResult> {
        let db = self.open_db()?;
        let src = db
            .get_environment(from_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(from_env.to_string()))?;
        let dst = db
            .get_environment(to_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(to_env.to_string()))?;

        let conn = db.conn();
        let tx = conn.unchecked_transaction()?;

        let mut copied = Vec::new();
        let mut skipped = Vec::new();

        for pid in plugin_ids {
            let src_plugin = db
                .get_plugin(&src.id, pid)?
                .ok_or_else(|| CcenvError::PluginNotFound(pid.clone()))?;
            let existing = db.get_plugin(&dst.id, pid)?;

            if existing.is_some() && !overwrite {
                skipped.push(pid.clone());
                continue;
            }

            if existing.is_some() {
                // Clean up associated file_registry entries first
                db.delete_plugin_files(&dst.id, pid)?;
                // Then delete the plugin record
                db.delete_plugin(&dst.id, pid)?;
            }

            db.insert_plugin(
                &dst.id,
                &src_plugin.plugin_id,
                &src_plugin.display_name,
                src_plugin.version.as_deref(),
                src_plugin.source.as_deref(),
                src_plugin.plugin_type.as_str(),
                src_plugin.claude_md_lines,
                src_plugin.hooks_count,
                src_plugin.skills_count,
                src_plugin.commands_count,
                src_plugin.agents_count,
                src_plugin.priority,
            )?;
            // Preserve original status (insert_plugin defaults to 'enabled')
            if src_plugin.status != "enabled" {
                db.update_plugin_status(&dst.id, pid, &src_plugin.status)?;
            }
            copied.push(pid.clone());
        }

        tx.commit()?;

        Ok(CopyPluginsResult { copied, skipped })
    }

    /// Remove a plugin completely from the active environment's DB record.
    ///
    /// This does NOT uninstall the plugin from Claude Code. It only removes
    /// the ccenv tracking record. The plugin's settings.json entries are also
    /// cleaned up.
    pub fn remove(&self, plugin_id: &str) -> Result<()> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        // Verify plugin exists in DB
        let _record = db
            .get_plugin(&active.id, plugin_id)?
            .ok_or_else(|| CcenvError::PluginNotFound(plugin_id.to_string()))?;

        // Clean up settings.json references
        if let Ok(settings_key) = self.resolve_settings_key(plugin_id) {
            let settings_path = self.paths.claude_path("settings.json");
            if settings_path.exists() {
                if let Ok(mut doc) = settings_json::parse(&settings_path) {
                    // Find env vars associated with this plugin from signatures
                    let signatures = plugin_detector::default_signatures();
                    let env_var_keys: Vec<&str> = signatures
                        .iter()
                        .find(|s| s.id == plugin_id)
                        .map(|s| s.env_vars.iter().map(|v| v.as_str()).collect())
                        .unwrap_or_default();

                    doc.remove_plugin_settings(&[settings_key.as_str()], &env_var_keys);
                    let _ = doc.write_to(&settings_path);
                }
            }
        }

        // Remove file registry entries
        db.delete_plugin_files(&active.id, plugin_id)?;

        // Remove plugin record
        db.delete_plugin(&active.id, plugin_id)?;

        // Sync env snapshot
        self.snapshot_settings_to_env(&active.name)?;

        Ok(())
    }

    /// Sync: compare live detection with DB records, updating the database.
    ///
    /// Returns what was added, removed, and updated.
    pub fn sync(&self) -> Result<SyncResult> {
        let db = self.open_db()?;
        let active = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        let detected = plugin_detector::scan_plugins(self.paths.claude_dir());
        let db_plugins = db.list_plugins(&active.id)?;

        let detected_ids: Vec<&str> = detected.iter().map(|d| d.plugin_id.as_str()).collect();
        let db_ids: Vec<&str> = db_plugins.iter().map(|p| p.plugin_id.as_str()).collect();

        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut updated = Vec::new();

        // Add newly detected plugins
        for dp in &detected {
            if !db_ids.contains(&dp.plugin_id.as_str()) {
                let source = detection_sources_str(&dp.detection_sources);
                db.insert_plugin(
                    &active.id,
                    &dp.plugin_id,
                    &dp.display_name,
                    dp.version.as_deref(),
                    Some(&source),
                    dp.plugin_type.as_str(),
                    dp.claude_md_lines as i32,
                    dp.hooks.len() as i32,
                    dp.skills.len() as i32,
                    dp.commands.len() as i32,
                    dp.agents.len() as i32,
                    100,
                )?;
                added.push(dp.plugin_id.clone());
            } else {
                // Update existing
                db.update_plugin_metadata(
                    &active.id,
                    &dp.plugin_id,
                    dp.version.as_deref(),
                    dp.claude_md_lines as i32,
                    dp.hooks.len() as i32,
                    dp.skills.len() as i32,
                    dp.commands.len() as i32,
                    dp.agents.len() as i32,
                )?;
                updated.push(dp.plugin_id.clone());
            }
        }

        // Remove plugins no longer detected
        for db_plugin in &db_plugins {
            if !detected_ids.contains(&db_plugin.plugin_id.as_str()) {
                db.delete_plugin_files(&active.id, &db_plugin.plugin_id)?;
                db.delete_plugin(&active.id, &db_plugin.plugin_id)?;
                removed.push(db_plugin.plugin_id.clone());
            }
        }

        Ok(SyncResult {
            env_name: active.name,
            added,
            removed,
            updated,
        })
    }

    // --- Internal helpers ---

    fn open_db(&self) -> Result<Database> {
        if !self.paths.is_initialized() {
            return Err(CcenvError::DatabaseNotInitialized);
        }
        Database::open(&self.paths)
    }

    /// Resolve a plugin_id to its settings.json enabledPlugins key.
    ///
    /// Uses known signatures first, then falls back to live detection.
    fn resolve_settings_key(&self, plugin_id: &str) -> Result<String> {
        // Check known signatures
        let signatures = plugin_detector::default_signatures();
        if let Some(sig) = signatures.iter().find(|s| s.id == plugin_id) {
            if let Some(key) = &sig.settings_key {
                return Ok(key.clone());
            }
        }

        // Fall back to live scan
        let detected = plugin_detector::scan_plugins(self.paths.claude_dir());
        if let Some(dp) = detected.iter().find(|d| d.plugin_id == plugin_id) {
            if let Some(key) = dp.settings_keys.first() {
                return Ok(key.clone());
            }
        }

        // Last resort: use plugin_id as key
        Ok(plugin_id.to_string())
    }

    /// Copy settings.json from ~/.claude/ to the active env directory
    fn snapshot_settings_to_env(&self, env_name: &str) -> Result<()> {
        let src = self.paths.claude_path("settings.json");
        let dst = self.paths.env_dir(env_name).join("settings.json");
        if src.exists() {
            std::fs::copy(&src, &dst)?;
        }
        Ok(())
    }
}

// --- Utility functions ---

fn detection_sources_str(sources: &[DetectionSource]) -> String {
    sources
        .iter()
        .map(detection_source_label)
        .collect::<Vec<_>>()
        .join(",")
}

fn detection_source_label(source: &DetectionSource) -> String {
    match source {
        DetectionSource::PluginJson => "plugin.json".to_string(),
        DetectionSource::EnabledPlugins => "settings".to_string(),
        DetectionSource::ClaudeMdMarkers => "claude.md".to_string(),
        DetectionSource::Fingerprints => "fingerprint".to_string(),
    }
}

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

        // Create mock Claude Code directory with plugin artifacts
        fs::create_dir_all(&claude_dir).unwrap();

        // CLAUDE.md with OMC markers
        let claude_md = r#"Always respond in Chinese-simplified
<!-- OMC:START -->
<!-- OMC:VERSION:4.2.7 -->
# oh-my-claudecode
Plugin content here
<!-- OMC:END -->
"#;
        fs::write(claude_dir.join("CLAUDE.md"), claude_md).unwrap();

        // settings.json with enabled plugins
        let settings = serde_json::json!({
            "enabledPlugins": {
                "oh-my-claudecode@omc": true,
                "context7@claude-plugins-official": true
            },
            "alwaysThinkingEnabled": true
        });
        fs::write(
            claude_dir.join("settings.json"),
            serde_json::to_string_pretty(&settings).unwrap(),
        )
        .unwrap();

        // Hooks directory with OMC hooks
        let hooks_dir = claude_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        fs::write(hooks_dir.join("keyword-detector.mjs"), "// hook").unwrap();
        fs::write(hooks_dir.join("persistent-mode.mjs"), "// hook").unwrap();

        // Skills directory
        let skills_dir = claude_dir.join("skills");
        fs::create_dir_all(skills_dir.join("autopilot")).unwrap();
        fs::create_dir_all(skills_dir.join("ralph")).unwrap();

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        (tmp, paths)
    }

    fn init_env(paths: &CcenvPaths) {
        let mgr = EnvManager::new(paths.clone());
        mgr.init().unwrap();
    }

    #[test]
    fn test_scan_discovers_plugins() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        let result = pm.scan().unwrap();

        assert_eq!(result.env_name, "default");
        assert!(
            result.plugins_found >= 2,
            "Should find at least omc and context7 (after normalization fix, omc is one entry)"
        );
        assert!(
            result.plugins_added >= 2,
            "Should add newly discovered plugins"
        );
        assert_eq!(
            result.plugins_updated, 0,
            "First scan should have no updates"
        );
    }

    #[test]
    fn test_scan_then_rescan_updates() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        let first = pm.scan().unwrap();
        let second = pm.scan().unwrap();

        // Second scan should update existing plugins, not add new ones
        assert_eq!(second.plugins_added, 0, "No new plugins on rescan");
        assert_eq!(
            second.plugins_updated, first.plugins_found,
            "All plugins should be updated on rescan"
        );
    }

    #[test]
    fn test_list_plugins() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        pm.scan().unwrap();

        let plugins = pm.list().unwrap();
        assert!(!plugins.is_empty(), "Should list scanned plugins");
    }

    #[test]
    fn test_info_returns_details() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        pm.scan().unwrap();

        let info = pm.info("omc").unwrap();
        assert_eq!(info.plugin_id, "omc");
        assert_eq!(info.display_name, "oh-my-claudecode");
        assert_eq!(info.version, Some("4.2.7".to_string()));
        assert!(info.claude_md_lines > 0);
        // hooks_count reflects known_files only (2 hooks in omc signature)
        assert_eq!(info.hooks_count, 2);
        assert_eq!(info.hooks.len(), 2);
        assert!(info.hooks.contains(&"keyword-detector.mjs".to_string()));
        assert!(info.hooks.contains(&"persistent-mode.mjs".to_string()));
        // No skills/commands/agents in omc's known_files
        assert_eq!(info.skills_count, 0);
        assert_eq!(info.commands_count, 0);
        assert_eq!(info.agents_count, 0);
    }

    #[test]
    fn test_info_not_found() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        let result = pm.info("nonexistent-plugin");
        assert!(result.is_err());
    }

    #[test]
    fn test_enable_disable_plugin() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        pm.scan().unwrap();

        // Disable context7
        pm.disable("context7").unwrap();

        // Verify in settings.json
        let settings_path = paths.claude_path("settings.json");
        let doc = settings_json::parse(&settings_path).unwrap();
        assert!(
            !doc.is_plugin_enabled("context7@claude-plugins-official"),
            "context7 should be disabled in settings.json"
        );

        // Re-enable
        pm.enable("context7").unwrap();
        let doc = settings_json::parse(&settings_path).unwrap();
        assert!(
            doc.is_plugin_enabled("context7@claude-plugins-official"),
            "context7 should be re-enabled"
        );
    }

    #[test]
    fn test_remove_plugin() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());
        pm.scan().unwrap();

        // Verify plugin exists
        assert!(pm.info("omc").is_ok());

        // Remove it
        pm.remove("omc").unwrap();

        // Verify removed from DB
        let plugins = pm.list().unwrap();
        assert!(
            !plugins.iter().any(|p| p.plugin_id == "omc"),
            "omc should be removed from DB"
        );
    }

    #[test]
    fn test_sync_detects_changes() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());

        // Initial sync adds everything
        let result = pm.sync().unwrap();
        assert!(!result.added.is_empty(), "Initial sync should add plugins");
        assert!(result.removed.is_empty(), "Nothing to remove initially");

        // Second sync should only update
        let result2 = pm.sync().unwrap();
        assert!(result2.added.is_empty(), "No new plugins on second sync");
        assert!(result2.removed.is_empty(), "Nothing removed on second sync");
        assert!(
            !result2.updated.is_empty(),
            "Should update existing plugins"
        );
    }

    #[test]
    fn test_resolve_settings_key() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let pm = PluginManager::new(paths.clone());

        // Known signature
        let key = pm.resolve_settings_key("omc").unwrap();
        assert_eq!(key, "oh-my-claudecode@omc");

        let key = pm.resolve_settings_key("context7").unwrap();
        assert_eq!(key, "context7@claude-plugins-official");

        // Unknown plugin falls back to plugin_id
        let key = pm.resolve_settings_key("unknown-plugin").unwrap();
        assert_eq!(key, "unknown-plugin");
    }
}
