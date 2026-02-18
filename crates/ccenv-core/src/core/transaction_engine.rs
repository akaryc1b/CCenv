// Transaction Engine — safe environment switching via staging + atomic swap
//
// Three-phase transaction model:
// Phase 1 (PREPARE): snapshot current env, prepare staging dir
// Phase 2 (SWAP):    atomic rename of managed files
// Phase 3 (COMMIT):  update config/DB, cleanup
// Phase R (RECOVER): auto-detect and recover from interrupted transactions

use crate::models::managed_paths::{is_passthrough_path, MANAGED_PATHS};
use crate::storage::database::Database;
use crate::storage::filesystem::snapshot_managed_files;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Transaction phases
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransactionPhase {
    Prepare,
    Swap,
    Commit,
}

/// Transaction log persisted to .transaction.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionLog {
    pub from_env: String,
    pub to_env: String,
    pub phase: TransactionPhase,
    pub started_at: String,
    pub files_swapped: Vec<String>,
}

impl TransactionLog {
    fn new(from: &str, to: &str) -> Self {
        Self {
            from_env: from.to_string(),
            to_env: to.to_string(),
            phase: TransactionPhase::Prepare,
            started_at: Utc::now().to_rfc3339(),
            files_swapped: Vec::new(),
        }
    }
}

/// Transaction Engine for safe environment switching
pub struct TransactionEngine<'a> {
    paths: &'a CcenvPaths,
}

impl<'a> TransactionEngine<'a> {
    pub fn new(paths: &'a CcenvPaths) -> Self {
        Self { paths }
    }

    /// Execute a full environment switch transaction.
    /// Caller must hold the file lock before calling this.
    pub fn switch(&self, from_env: &str, to_env: &str, db: &Database) -> Result<()> {
        // Phase R: check for incomplete transactions first
        self.recover()?;

        let mut tx_log = TransactionLog::new(from_env, to_env);

        // Phase 1: PREPARE
        self.phase_prepare(from_env, to_env, &mut tx_log)?;

        // Phase 2: SWAP
        self.phase_swap(&mut tx_log)?;

        // Phase 3: COMMIT
        self.phase_commit(to_env, &tx_log, db)?;

        Ok(())
    }

    /// Phase 1 — PREPARE (safe to interrupt)
    /// - Write transaction log
    /// - Snapshot current ~/.claude/ managed files to current env dir
    /// - Prepare target env files in staging directory
    fn phase_prepare(
        &self,
        from_env: &str,
        to_env: &str,
        tx_log: &mut TransactionLog,
    ) -> Result<()> {
        log::info!("Transaction PREPARE: {} -> {}", from_env, to_env);

        tx_log.phase = TransactionPhase::Prepare;
        self.write_tx_log(tx_log)?;

        // Snapshot current ~/.claude/ to from_env directory (save current state)
        let from_dir = self.paths.env_dir(from_env);
        if from_dir.exists() {
            snapshot_managed_files(self.paths.claude_dir(), &from_dir)?;
            log::info!("Saved current state to env '{}'", from_env);
        }

        // Prepare staging directory with target env files
        let staging_dir = self.paths.staging_dir();
        if staging_dir.exists() {
            fs::remove_dir_all(&staging_dir)?;
        }
        fs::create_dir_all(&staging_dir)?;

        let to_dir = self.paths.env_dir(to_env);
        if !to_dir.exists() {
            return Err(CcenvError::EnvironmentNotFound(to_env.to_string()));
        }

        // Copy target env files to staging
        snapshot_managed_files(&to_dir, &staging_dir)?;

        log::info!("Staging prepared for env '{}'", to_env);
        Ok(())
    }

    /// Phase 2 — SWAP (atomic per-file rename)
    /// For each managed path:
    ///   1. rename ~/.claude/<path> → ~/.claude/<path>.bak
    ///   2. rename staging/<path> → ~/.claude/<path>
    ///   3. on success, delete .bak
    fn phase_swap(&self, tx_log: &mut TransactionLog) -> Result<()> {
        log::info!("Transaction SWAP");

        tx_log.phase = TransactionPhase::Swap;
        self.write_tx_log(tx_log)?;

        let claude_dir = self.paths.claude_dir();
        let staging_dir = self.paths.staging_dir();

        for managed in MANAGED_PATHS {
            let rel_path = managed.as_str();

            // Skip passthrough paths
            if is_passthrough_path(rel_path) {
                continue;
            }

            let live_path = claude_dir.join(rel_path);
            let staging_path = staging_dir.join(rel_path);
            let bak_path = claude_dir.join(format!("{}.ccenv-bak", rel_path));

            // Step 1: Backup current live file/dir → .bak
            if live_path.exists() {
                // Remove old bak if exists from previous failed attempt
                if bak_path.exists() {
                    remove_path(&bak_path)?;
                }
                fs::rename(&live_path, &bak_path).map_err(|e| CcenvError::Transaction {
                    phase: "swap".to_string(),
                    reason: format!("Failed to backup {}: {}", rel_path, e),
                })?;
            }

            // Step 2: Move staging file/dir → live
            if staging_path.exists() {
                // Ensure parent directory exists
                if let Some(parent) = live_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&staging_path, &live_path).map_err(|e| CcenvError::Transaction {
                    phase: "swap".to_string(),
                    reason: format!("Failed to install {}: {}", rel_path, e),
                })?;
            }

            // Track swapped file
            tx_log.files_swapped.push(rel_path.to_string());

            // After swapping settings.json, merge env vars from old into new.
            // This preserves API keys and other credentials across environment switches.
            if rel_path == "settings.json" && bak_path.exists() && live_path.exists() {
                self.merge_settings_env(&bak_path, &live_path)?;
            }

            // Step 3: Remove .bak (non-critical, failure here is OK)
            if bak_path.exists() {
                let _ = remove_path(&bak_path);
            }
        }

        // Update tx log with final swapped files list
        self.write_tx_log(tx_log)?;

        log::info!("Swapped {} managed paths", tx_log.files_swapped.len());
        Ok(())
    }

    /// Phase 3 — COMMIT
    /// - Update config.toml
    /// - Update SQLite active environment
    /// - Validate result
    /// - Cleanup staging and transaction log
    fn phase_commit(&self, to_env: &str, tx_log: &TransactionLog, db: &Database) -> Result<()> {
        log::info!("Transaction COMMIT: activating '{}'", to_env);

        // Write commit phase to tx log (so recovery knows swap completed)
        let mut commit_log = tx_log.clone();
        commit_log.phase = TransactionPhase::Commit;
        self.write_tx_log(&commit_log)?;

        // Update config.toml
        let config = format!(
            "# ccenv configuration\n\
             # Auto-generated, do not edit manually\n\
             \n\
             [general]\n\
             current_env = \"{}\"\n",
            to_env
        );
        fs::write(self.paths.config_file(), config)?;

        // Update SQLite
        db.set_active_environment(to_env)?;

        // Validate: check critical files are accessible
        self.validate_result()?;

        // Cleanup
        let staging_dir = self.paths.staging_dir();
        if staging_dir.exists() {
            let _ = fs::remove_dir_all(&staging_dir);
        }

        // Remove remaining .bak files
        self.cleanup_bak_files()?;

        // Remove transaction log (marks completion)
        let tx_path = self.paths.transaction_log();
        if tx_path.exists() {
            fs::remove_file(&tx_path)?;
        }

        log::info!("Transaction committed successfully");
        Ok(())
    }

    /// Phase R — RECOVERY (called on startup or before new transactions)
    /// Detects and recovers from incomplete transactions.
    /// Returns None if no recovery needed, or Some(message) describing what was recovered.
    pub fn recover(&self) -> Result<Option<String>> {
        let tx_path = self.paths.transaction_log();
        if !tx_path.exists() {
            return Ok(None); // No pending transaction
        }

        let content = fs::read_to_string(&tx_path)?;
        let tx_log: TransactionLog =
            serde_json::from_str(&content).map_err(|e| CcenvError::Transaction {
                phase: "recovery".to_string(),
                reason: format!("Corrupt transaction log: {}", e),
            })?;

        log::warn!(
            "Recovering from incomplete transaction: {} -> {} (phase: {:?})",
            tx_log.from_env,
            tx_log.to_env,
            tx_log.phase
        );

        let msg = match tx_log.phase {
            TransactionPhase::Prepare => {
                // Safe: just delete staging, no files were moved
                log::info!("Recovery: cleaning up prepare-phase staging");
                let staging = self.paths.staging_dir();
                if staging.exists() {
                    fs::remove_dir_all(&staging)?;
                }
                format!(
                    "Cleaned up incomplete prepare phase ({} -> {})",
                    tx_log.from_env, tx_log.to_env
                )
            }
            TransactionPhase::Swap => {
                // Critical: some files may have been swapped
                // Restore from .bak files to return to pre-swap state
                log::warn!("Recovery: restoring from .bak files (swap was interrupted)");
                self.restore_from_bak()?;

                // Clean staging
                let staging = self.paths.staging_dir();
                if staging.exists() {
                    fs::remove_dir_all(&staging)?;
                }
                format!(
                    "Restored from interrupted swap ({} -> {}). Environment reverted to '{}'",
                    tx_log.from_env, tx_log.to_env, tx_log.from_env
                )
            }
            TransactionPhase::Commit => {
                // Swap completed successfully, just need cleanup
                log::info!("Recovery: completing interrupted commit (swap was successful)");
                self.cleanup_bak_files()?;

                let staging = self.paths.staging_dir();
                if staging.exists() {
                    fs::remove_dir_all(&staging)?;
                }
                format!(
                    "Completed interrupted commit ({} -> {})",
                    tx_log.from_env, tx_log.to_env
                )
            }
        };

        // Remove transaction log
        fs::remove_file(&tx_path)?;
        log::info!("Recovery completed");

        Ok(Some(msg))
    }

    /// Check if there's an incomplete transaction
    pub fn has_pending_transaction(&self) -> bool {
        self.paths.transaction_log().exists()
    }

    // --- Internal helpers ---

    /// Merge env vars from the previous settings.json (bak) into the new one (live).
    /// Preserves API keys and credentials that exist in the old but not the new settings.
    /// New environment's env vars take precedence for keys that exist in both.
    fn merge_settings_env(&self, bak_path: &Path, live_path: &Path) -> Result<()> {
        let old_content = match fs::read_to_string(bak_path) {
            Ok(c) => c,
            Err(_) => return Ok(()),
        };
        let new_content = match fs::read_to_string(live_path) {
            Ok(c) => c,
            Err(_) => return Ok(()),
        };

        let old_json: serde_json::Value =
            serde_json::from_str(&old_content).unwrap_or_default();
        let mut new_json: serde_json::Value =
            serde_json::from_str(&new_content).unwrap_or_default();

        let old_env = match old_json.get("env").and_then(|v| v.as_object()) {
            Some(env) if !env.is_empty() => env,
            _ => return Ok(()), // No env vars to carry forward
        };

        let new_obj = match new_json.as_object_mut() {
            Some(obj) => obj,
            None => return Ok(()),
        };

        if !new_obj.contains_key("env") {
            new_obj.insert(
                "env".to_string(),
                serde_json::Value::Object(serde_json::Map::new()),
            );
        }

        if let Some(new_env) = new_obj.get_mut("env").and_then(|v| v.as_object_mut()) {
            let mut merged_count = 0;
            for (key, value) in old_env {
                if !new_env.contains_key(key) {
                    log::info!("Preserving env var '{}' from previous environment", key);
                    new_env.insert(key.clone(), value.clone());
                    merged_count += 1;
                }
            }
            if merged_count > 0 {
                let merged = serde_json::to_string_pretty(&new_json)?;
                fs::write(live_path, merged)?;
                log::info!("Merged {} env vars from previous settings", merged_count);
            }
        }

        Ok(())
    }

    fn write_tx_log(&self, log: &TransactionLog) -> Result<()> {
        let content = serde_json::to_string_pretty(log)?;
        fs::write(self.paths.transaction_log(), content)?;
        Ok(())
    }

    /// Validate that critical managed files are accessible after swap
    fn validate_result(&self) -> Result<()> {
        let claude_dir = self.paths.claude_dir();

        // Check settings.json is valid JSON if it exists
        let settings_path = claude_dir.join("settings.json");
        if settings_path.exists() {
            let content =
                fs::read_to_string(&settings_path).map_err(|e| CcenvError::Transaction {
                    phase: "validate".to_string(),
                    reason: format!("Cannot read settings.json: {}", e),
                })?;
            let _: serde_json::Value =
                serde_json::from_str(&content).map_err(|e| CcenvError::Transaction {
                    phase: "validate".to_string(),
                    reason: format!("settings.json is invalid JSON: {}", e),
                })?;
        }

        Ok(())
    }

    /// Restore .bak files to their original locations (undo swap)
    fn restore_from_bak(&self) -> Result<()> {
        let claude_dir = self.paths.claude_dir();

        for managed in MANAGED_PATHS {
            let rel_path = managed.as_str();
            let live_path = claude_dir.join(rel_path);
            let bak_path = claude_dir.join(format!("{}.ccenv-bak", rel_path));

            if bak_path.exists() {
                // Remove any partially-swapped live file
                if live_path.exists() {
                    remove_path(&live_path)?;
                }
                // Restore from backup
                fs::rename(&bak_path, &live_path).map_err(|e| CcenvError::Transaction {
                    phase: "recovery".to_string(),
                    reason: format!("Failed to restore {}: {}", rel_path, e),
                })?;
                log::info!("Restored: {}", rel_path);
            }
        }

        Ok(())
    }

    /// Clean up any remaining .bak files
    fn cleanup_bak_files(&self) -> Result<()> {
        let claude_dir = self.paths.claude_dir();

        for managed in MANAGED_PATHS {
            let bak_path = claude_dir.join(format!("{}.ccenv-bak", managed.as_str()));
            if bak_path.exists() {
                let _ = remove_path(&bak_path);
            }
        }

        Ok(())
    }
}

/// Remove a path (file or directory)
fn remove_path(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::environment::Environment;
    use tempfile::TempDir;

    fn setup_test_env() -> (TempDir, CcenvPaths, Database) {
        let tmp = TempDir::new().unwrap();
        let base_dir = tmp.path().join("ccenv");
        let claude_dir = tmp.path().join("claude");

        // Create mock Claude Code directory with managed files
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(claude_dir.join("CLAUDE.md"), "# Original Content").unwrap();
        fs::write(claude_dir.join("settings.json"), r#"{"original": true}"#).unwrap();
        fs::create_dir_all(claude_dir.join("hooks")).unwrap();
        fs::write(claude_dir.join("hooks/hook-a.mjs"), "// hook A").unwrap();

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        paths.ensure_dirs().unwrap();

        let db = Database::open(&paths).unwrap();

        // Create two environments
        let mut env_a = Environment::new(
            "env-a".to_string(),
            paths.env_dir("env-a").to_string_lossy().to_string(),
        );
        env_a.is_active = true;
        db.insert_environment(&env_a).unwrap();
        db.set_active_environment("env-a").unwrap();

        // Save current state to env-a
        let env_a_dir = paths.env_dir("env-a");
        snapshot_managed_files(paths.claude_dir(), &env_a_dir).unwrap();

        // Create env-b with different content
        let env_b = Environment::new(
            "env-b".to_string(),
            paths.env_dir("env-b").to_string_lossy().to_string(),
        );
        db.insert_environment(&env_b).unwrap();

        let env_b_dir = paths.env_dir("env-b");
        fs::create_dir_all(&env_b_dir).unwrap();
        fs::write(env_b_dir.join("CLAUDE.md"), "# Environment B").unwrap();
        fs::write(env_b_dir.join("settings.json"), r#"{"env": "b"}"#).unwrap();
        fs::create_dir_all(env_b_dir.join("hooks")).unwrap();
        fs::write(env_b_dir.join("hooks/hook-b.mjs"), "// hook B").unwrap();

        (tmp, paths, db)
    }

    #[test]
    fn test_full_switch_transaction() {
        let (_tmp, paths, db) = setup_test_env();
        let engine = TransactionEngine::new(&paths);

        // Switch from env-a to env-b
        engine.switch("env-a", "env-b", &db).unwrap();

        // Verify: CLAUDE.md should now be env-b content
        let content = fs::read_to_string(paths.claude_dir().join("CLAUDE.md")).unwrap();
        assert_eq!(content, "# Environment B");

        // Verify: settings.json should be env-b content
        let settings = fs::read_to_string(paths.claude_dir().join("settings.json")).unwrap();
        assert!(settings.contains("\"env\": \"b\""));

        // Verify: hook-b should exist, hook-a should not
        assert!(paths.claude_dir().join("hooks/hook-b.mjs").exists());
        assert!(!paths.claude_dir().join("hooks/hook-a.mjs").exists());

        // Verify: no transaction log remains
        assert!(!paths.transaction_log().exists());

        // Verify: no staging dir remains
        assert!(!paths.staging_dir().exists());

        // Verify: env-b is now active in DB
        let active = db.get_active_environment().unwrap().unwrap();
        assert_eq!(active.name, "env-b");
    }

    #[test]
    fn test_recovery_from_prepare_phase() {
        let (_tmp, paths, _db) = setup_test_env();
        let engine = TransactionEngine::new(&paths);

        // Simulate interrupted prepare: write tx log + staging
        let tx_log = TransactionLog::new("env-a", "env-b");
        let content = serde_json::to_string_pretty(&tx_log).unwrap();
        fs::write(paths.transaction_log(), content).unwrap();
        fs::create_dir_all(paths.staging_dir()).unwrap();

        // Recovery should clean up staging
        engine.recover().unwrap();

        assert!(!paths.transaction_log().exists());
        assert!(!paths.staging_dir().exists());

        // Original files untouched
        let md = fs::read_to_string(paths.claude_dir().join("CLAUDE.md")).unwrap();
        assert_eq!(md, "# Original Content");
    }

    #[test]
    fn test_recovery_from_swap_phase() {
        let (_tmp, paths, _db) = setup_test_env();
        let engine = TransactionEngine::new(&paths);

        // Simulate interrupted swap: create .bak files
        let claude_dir = paths.claude_dir();
        let bak_path = claude_dir.join("CLAUDE.md.ccenv-bak");
        fs::write(&bak_path, "# Backup Content").unwrap();
        // The live CLAUDE.md might be partially replaced
        fs::write(claude_dir.join("CLAUDE.md"), "# Partial").unwrap();

        let mut tx_log = TransactionLog::new("env-a", "env-b");
        tx_log.phase = TransactionPhase::Swap;
        tx_log.files_swapped.push("CLAUDE.md".to_string());
        fs::write(
            paths.transaction_log(),
            serde_json::to_string_pretty(&tx_log).unwrap(),
        )
        .unwrap();

        // Recovery should restore from .bak
        engine.recover().unwrap();

        let md = fs::read_to_string(claude_dir.join("CLAUDE.md")).unwrap();
        assert_eq!(md, "# Backup Content");
        assert!(!bak_path.exists());
        assert!(!paths.transaction_log().exists());
    }

    #[test]
    fn test_recovery_from_commit_phase() {
        let (_tmp, paths, _db) = setup_test_env();
        let engine = TransactionEngine::new(&paths);

        // Simulate interrupted commit: swap succeeded, just cleanup needed
        let mut tx_log = TransactionLog::new("env-a", "env-b");
        tx_log.phase = TransactionPhase::Commit;
        fs::write(
            paths.transaction_log(),
            serde_json::to_string_pretty(&tx_log).unwrap(),
        )
        .unwrap();
        fs::create_dir_all(paths.staging_dir()).unwrap();

        engine.recover().unwrap();

        assert!(!paths.transaction_log().exists());
        assert!(!paths.staging_dir().exists());
    }

    #[test]
    fn test_no_pending_transaction() {
        let (_tmp, paths, _db) = setup_test_env();
        let engine = TransactionEngine::new(&paths);

        assert!(!engine.has_pending_transaction());
        engine.recover().unwrap(); // Should be a no-op
    }

    #[test]
    fn test_switch_preserves_env_vars() {
        let (_tmp, paths, db) = setup_test_env();

        // Set up env-a with API keys in settings.json
        let env_a_dir = paths.env_dir("env-a");
        fs::write(
            env_a_dir.join("settings.json"),
            r#"{
  "enabledPlugins": {"plugin-a": true},
  "env": {
    "ANTHROPIC_AUTH_TOKEN": "sk-ant-secret",
    "OPENAI_API_KEY": "sk-openai-secret",
    "MY_CUSTOM_VAR": "custom-value"
  }
}"#,
        )
        .unwrap();

        // Also write to live ~/.claude/ so snapshot picks it up
        fs::write(
            paths.claude_dir().join("settings.json"),
            r#"{
  "enabledPlugins": {"plugin-a": true},
  "env": {
    "ANTHROPIC_AUTH_TOKEN": "sk-ant-secret",
    "OPENAI_API_KEY": "sk-openai-secret",
    "MY_CUSTOM_VAR": "custom-value"
  }
}"#,
        )
        .unwrap();

        // env-b has different plugins but no env vars
        let env_b_dir = paths.env_dir("env-b");
        fs::write(
            env_b_dir.join("settings.json"),
            r#"{
  "enabledPlugins": {"plugin-b": true},
  "env": {
    "ENV_B_VAR": "b-value"
  }
}"#,
        )
        .unwrap();

        let engine = TransactionEngine::new(&paths);
        engine.switch("env-a", "env-b", &db).unwrap();

        // Read the resulting settings.json
        let result =
            fs::read_to_string(paths.claude_dir().join("settings.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&result).unwrap();

        // env-b's own env var should be present
        assert_eq!(
            json["env"]["ENV_B_VAR"].as_str(),
            Some("b-value"),
            "Target env's own vars should be present"
        );

        // env-a's env vars should be carried forward (not in env-b)
        assert_eq!(
            json["env"]["ANTHROPIC_AUTH_TOKEN"].as_str(),
            Some("sk-ant-secret"),
            "API key should be preserved from source env"
        );
        assert_eq!(
            json["env"]["OPENAI_API_KEY"].as_str(),
            Some("sk-openai-secret"),
            "OpenAI key should be preserved from source env"
        );
        assert_eq!(
            json["env"]["MY_CUSTOM_VAR"].as_str(),
            Some("custom-value"),
            "Custom env vars should be preserved"
        );

        // env-b's plugins should be active (not env-a's)
        assert_eq!(
            json["enabledPlugins"]["plugin-b"].as_bool(),
            Some(true),
            "Target env's plugins should be used"
        );
        assert!(
            json["enabledPlugins"].get("plugin-a").is_none(),
            "Source env's plugins should NOT carry over"
        );
    }

    #[test]
    fn test_switch_target_env_vars_take_precedence() {
        let (_tmp, paths, db) = setup_test_env();

        // env-a has an env var
        let env_a_dir = paths.env_dir("env-a");
        fs::write(
            env_a_dir.join("settings.json"),
            r#"{"env": {"SHARED_VAR": "old-value", "ONLY_A": "a"}}"#,
        )
        .unwrap();
        fs::write(
            paths.claude_dir().join("settings.json"),
            r#"{"env": {"SHARED_VAR": "old-value", "ONLY_A": "a"}}"#,
        )
        .unwrap();

        // env-b has the same key with different value
        let env_b_dir = paths.env_dir("env-b");
        fs::write(
            env_b_dir.join("settings.json"),
            r#"{"env": {"SHARED_VAR": "new-value"}}"#,
        )
        .unwrap();

        let engine = TransactionEngine::new(&paths);
        engine.switch("env-a", "env-b", &db).unwrap();

        let result =
            fs::read_to_string(paths.claude_dir().join("settings.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&result).unwrap();

        // Target env's value wins for shared keys
        assert_eq!(
            json["env"]["SHARED_VAR"].as_str(),
            Some("new-value"),
            "Target env vars should take precedence"
        );
        // Source-only var carried forward
        assert_eq!(
            json["env"]["ONLY_A"].as_str(),
            Some("a"),
            "Source-only env vars should be preserved"
        );
    }
}
