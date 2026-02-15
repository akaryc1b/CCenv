// Environment manager — CRUD operations for ccenv environments

use crate::core::transaction_engine::TransactionEngine;
use crate::models::environment::{validate_env_name, Environment};
use crate::storage::database::Database;
use crate::storage::filesystem::{restore_managed_files, snapshot_managed_files};
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use crate::utils::lock::FileLock;
use std::fs;

/// Result of an environment switch operation
#[derive(Debug)]
pub struct SwitchResult {
    pub from_env: String,
    pub to_env: String,
    pub was_noop: bool,
    pub recovery_msg: Option<String>,
}

/// High-level environment management operations
pub struct EnvManager {
    paths: CcenvPaths,
}

impl EnvManager {
    pub fn new(paths: CcenvPaths) -> Self {
        Self { paths }
    }

    /// Initialize ccenv: scan ~/.claude/ managed files and create "default" environment.
    /// This is the entry point for first-time setup.
    pub fn init(&self) -> Result<Environment> {
        // Verify Claude Code directory exists
        if !self.paths.claude_dir_exists() {
            return Err(CcenvError::ClaudeDirNotFound(
                self.paths.claude_dir().to_path_buf(),
            ));
        }

        let _lock = FileLock::acquire(&self.paths)?;

        // Create base directory structure
        self.paths.ensure_dirs()?;

        // Open/create database
        let db = Database::open(&self.paths)?;

        // Check if already initialized
        if db.environment_exists("default")? {
            return Err(CcenvError::EnvironmentAlreadyExists("default".to_string()));
        }

        // Create default environment directory
        let env_dir = self.paths.env_dir("default");
        fs::create_dir_all(&env_dir)?;

        // Snapshot current ~/.claude/ managed files to default env
        let result = snapshot_managed_files(self.paths.claude_dir(), &env_dir)?;
        log::info!(
            "Snapshotted {} files, {} dirs to default environment",
            result.files_copied,
            result.dirs_copied
        );

        // Create environment record
        let mut env = Environment::new(
            "default".to_string(),
            env_dir.to_string_lossy().to_string(),
        );
        env.description = Some("Default environment created from current ~/.claude/ configuration".to_string());
        env.is_active = true;

        db.insert_environment(&env)?;
        db.set_active_environment("default")?;

        // Write initial config
        self.write_config("default")?;

        Ok(env)
    }

    /// Create a new environment
    pub fn create(
        &self,
        name: &str,
        from: Option<&str>,
        empty: bool,
        description: Option<&str>,
    ) -> Result<Environment> {
        // Validate name
        validate_env_name(name).map_err(|reason| CcenvError::InvalidEnvironmentName {
            name: name.to_string(),
            reason,
        })?;

        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;

        // Check for duplicates
        if db.environment_exists(name)? {
            return Err(CcenvError::EnvironmentAlreadyExists(name.to_string()));
        }

        let env_dir = self.paths.env_dir(name);
        fs::create_dir_all(&env_dir)?;

        let mut env = if empty {
            // Empty environment — just create the directory
            Environment::new(name.to_string(), env_dir.to_string_lossy().to_string())
        } else if let Some(source_name) = from {
            // Clone from existing environment
            let source_env = db
                .get_environment(source_name)?
                .ok_or_else(|| CcenvError::EnvironmentNotFound(source_name.to_string()))?;

            let source_dir = self.paths.env_dir(source_name);
            if source_dir.exists() {
                snapshot_managed_files(&source_dir, &env_dir)?;
            }

            Environment::new_from_parent(
                name.to_string(),
                env_dir.to_string_lossy().to_string(),
                &source_env.name,
            )
        } else {
            // Default: clone from "default" environment
            let default_dir = self.paths.env_dir("default");
            if default_dir.exists() {
                snapshot_managed_files(&default_dir, &env_dir)?;
            }

            Environment::new_from_parent(
                name.to_string(),
                env_dir.to_string_lossy().to_string(),
                "default",
            )
        };

        if let Some(desc) = description {
            env.description = Some(desc.to_string());
        }

        db.insert_environment(&env)?;

        Ok(env)
    }

    /// List all environments
    pub fn list(&self) -> Result<Vec<Environment>> {
        let db = self.open_db()?;
        db.list_environments()
    }

    /// Get a specific environment by name
    pub fn get(&self, name: &str) -> Result<Environment> {
        let db = self.open_db()?;
        db.get_environment(name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(name.to_string()))
    }

    /// Get the currently active environment
    pub fn current(&self) -> Result<Environment> {
        let db = self.open_db()?;
        db.get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)
    }

    /// Delete an environment
    pub fn delete(&self, name: &str) -> Result<()> {
        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;

        // Verify environment exists
        let env = db
            .get_environment(name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(name.to_string()))?;

        // Prevent deleting active environment
        if env.is_active {
            return Err(CcenvError::ActiveEnvironmentDeletion(name.to_string()));
        }

        // Remove filesystem
        let env_dir = self.paths.env_dir(name);
        if env_dir.exists() {
            fs::remove_dir_all(&env_dir)?;
        }

        // Remove from database (cascades to plugins and file_registry)
        db.delete_environment(name)?;

        Ok(())
    }

    /// Snapshot current ~/.claude/ managed files into the active environment
    pub fn snapshot(&self) -> Result<Environment> {
        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;

        let env = db
            .get_active_environment()?
            .ok_or(CcenvError::NoActiveEnvironment)?;

        let env_dir = self.paths.env_dir(&env.name);
        let result = snapshot_managed_files(self.paths.claude_dir(), &env_dir)?;

        log::info!(
            "Snapshot to '{}': {} files, {} dirs copied",
            env.name,
            result.files_copied,
            result.dirs_copied
        );

        Ok(env)
    }

    /// Switch to a different environment using Transaction Engine (safe atomic swap)
    pub fn use_env(&self, name: &str) -> Result<SwitchResult> {
        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;

        // Check for incomplete transactions and recover
        let engine = TransactionEngine::new(&self.paths);
        if let Some(recovery_msg) = engine.recover()? {
            log::warn!("Recovery performed: {}", recovery_msg);
        }

        // Validate target environment exists
        let _target = db
            .get_environment(name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(name.to_string()))?;

        // Check if already active
        if let Some(active) = db.get_active_environment()? {
            if active.name == name {
                return Ok(SwitchResult {
                    from_env: name.to_string(),
                    to_env: name.to_string(),
                    was_noop: true,
                    recovery_msg: None,
                });
            }

            // Perform the switch
            let from_name = active.name.clone();
            engine.switch(&from_name, name, &db)?;

            Ok(SwitchResult {
                from_env: from_name,
                to_env: name.to_string(),
                was_noop: false,
                recovery_msg: None,
            })
        } else {
            Err(CcenvError::NoActiveEnvironment)
        }
    }

    /// Check for and recover from incomplete transactions
    pub fn recover(&self) -> Result<Option<String>> {
        let engine = TransactionEngine::new(&self.paths);
        engine.recover()
    }

    /// Restore environment files to ~/.claude/ (basic restore, no transaction)
    pub fn restore(&self, env_name: &str) -> Result<()> {
        let env_dir = self.paths.env_dir(env_name);
        if !env_dir.exists() {
            return Err(CcenvError::EnvironmentNotFound(env_name.to_string()));
        }

        restore_managed_files(&env_dir, self.paths.claude_dir())?;
        Ok(())
    }

    /// Rename an environment
    pub fn rename(&self, old_name: &str, new_name: &str) -> Result<()> {
        validate_env_name(new_name).map_err(|reason| CcenvError::InvalidEnvironmentName {
            name: new_name.to_string(),
            reason,
        })?;

        let _lock = FileLock::acquire(&self.paths)?;
        let db = self.open_db()?;

        // Verify source exists
        let _env = db
            .get_environment(old_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(old_name.to_string()))?;

        // Verify target doesn't exist
        if db.environment_exists(new_name)? {
            return Err(CcenvError::EnvironmentAlreadyExists(new_name.to_string()));
        }

        // Rename filesystem directory
        let old_dir = self.paths.env_dir(old_name);
        let new_dir = self.paths.env_dir(new_name);
        if old_dir.exists() {
            fs::rename(&old_dir, &new_dir)?;
        }

        // Update database
        db.rename_environment(old_name, new_name, &new_dir.to_string_lossy())?;

        // Update config if this is the active environment
        if _env.is_active {
            self.write_config(new_name)?;
        }

        Ok(())
    }

    // --- Internal helpers ---

    fn open_db(&self) -> Result<Database> {
        if !self.paths.is_initialized() {
            return Err(CcenvError::DatabaseNotInitialized);
        }
        Database::open(&self.paths)
    }

    fn write_config(&self, current_env: &str) -> Result<()> {
        let config = format!(
            "# ccenv configuration\n\
             # Auto-generated, do not edit manually\n\
             \n\
             [general]\n\
             current_env = \"{}\"\n",
            current_env
        );
        fs::write(self.paths.config_file(), config)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_test_env() -> (TempDir, CcenvPaths) {
        let tmp = TempDir::new().unwrap();
        let base_dir = tmp.path().join("ccenv");
        let claude_dir = tmp.path().join("claude");

        // Create mock Claude Code directory
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(claude_dir.join("CLAUDE.md"), "# My Config\nAlways respond in Chinese").unwrap();
        fs::write(
            claude_dir.join("settings.json"),
            r#"{"alwaysThinkingEnabled": true}"#,
        )
        .unwrap();
        fs::create_dir_all(claude_dir.join("hooks")).unwrap();
        fs::write(claude_dir.join("hooks/test.mjs"), "// test hook").unwrap();
        // Excluded runtime data
        fs::write(claude_dir.join("history.jsonl"), "runtime data").unwrap();

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        (tmp, paths)
    }

    #[test]
    fn test_init() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths.clone());

        let env = mgr.init().unwrap();
        assert_eq!(env.name, "default");
        assert!(env.is_active);

        // Verify default env directory has managed files
        let env_dir = paths.env_dir("default");
        assert!(env_dir.join("CLAUDE.md").exists());
        assert!(env_dir.join("settings.json").exists());
        assert!(env_dir.join("hooks/test.mjs").exists());
        // Excluded files should not be present
        assert!(!env_dir.join("history.jsonl").exists());
    }

    #[test]
    fn test_init_twice_fails() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths);

        mgr.init().unwrap();
        assert!(mgr.init().is_err());
    }

    #[test]
    fn test_create_from_default() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths.clone());

        mgr.init().unwrap();
        let env = mgr.create("omc-full", None, false, Some("OMC environment")).unwrap();
        assert_eq!(env.name, "omc-full");
        assert_eq!(env.parent_env.as_deref(), Some("default"));

        // Verify cloned files
        let env_dir = paths.env_dir("omc-full");
        assert!(env_dir.join("CLAUDE.md").exists());
    }

    #[test]
    fn test_create_empty() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths.clone());

        mgr.init().unwrap();
        let env = mgr.create("minimal", None, true, None).unwrap();
        assert_eq!(env.name, "minimal");
        assert!(env.parent_env.is_none());

        // Empty env should not have managed files
        let env_dir = paths.env_dir("minimal");
        assert!(!env_dir.join("CLAUDE.md").exists());
    }

    #[test]
    fn test_list_environments() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths);

        mgr.init().unwrap();
        mgr.create("env-a", None, true, None).unwrap();
        mgr.create("env-b", None, true, None).unwrap();

        let envs = mgr.list().unwrap();
        assert_eq!(envs.len(), 3); // default + env-a + env-b
    }

    #[test]
    fn test_delete_environment() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths.clone());

        mgr.init().unwrap();
        mgr.create("to-delete", None, true, None).unwrap();

        mgr.delete("to-delete").unwrap();
        assert!(!paths.env_dir("to-delete").exists());

        let envs = mgr.list().unwrap();
        assert_eq!(envs.len(), 1); // only default remains
    }

    #[test]
    fn test_delete_active_env_fails() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths);

        mgr.init().unwrap();

        let result = mgr.delete("default");
        assert!(result.is_err());
        match result.unwrap_err() {
            CcenvError::ActiveEnvironmentDeletion(_) => {}
            other => panic!("Expected ActiveEnvironmentDeletion, got: {other}"),
        }
    }

    #[test]
    fn test_invalid_env_name() {
        let (_tmp, paths) = setup_test_env();
        let mgr = EnvManager::new(paths);

        mgr.init().unwrap();

        assert!(mgr.create("has spaces", None, true, None).is_err());
        assert!(mgr.create("-bad-start", None, true, None).is_err());
        assert!(mgr.create("", None, true, None).is_err());
    }
}
