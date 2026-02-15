// SQLite database management with schema migration

use crate::models::environment::Environment;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use chrono::{TimeZone, Utc};
use rusqlite::{params, Connection};


/// Current schema version
const CURRENT_SCHEMA_VERSION: i32 = 1;

/// Database wrapper for ccenv SQLite operations
pub struct Database {
    conn: Connection,
}

/// Plugin record from the database
#[derive(Debug, Clone)]
pub struct PluginRecord {
    pub id: i64,
    pub plugin_id: String,
    pub env_id: String,
    pub display_name: String,
    pub version: Option<String>,
    pub source: Option<String>,
    pub plugin_type: String,
    pub status: String,
    pub claude_md_lines: i32,
    pub hooks_count: i32,
    pub skills_count: i32,
    pub commands_count: i32,
    pub agents_count: i32,
    pub priority: i32,
    pub installed_at: i64,
}

/// File entry from the file_registry table
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub id: i64,
    pub env_id: String,
    pub plugin_id: Option<String>,
    pub file_type: String,
    pub relative_path: String,
    pub checksum: Option<String>,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
    pub source: String,
}

impl Database {
    /// Open or create the database, running migrations as needed
    pub fn open(paths: &CcenvPaths) -> Result<Self> {
        paths.ensure_dirs()?;
        let db_path = paths.database();
        let conn = Connection::open(&db_path)?;

        // Enable WAL mode for better concurrent read performance
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;

        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Open an in-memory database (for testing)
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Run schema migrations
    fn migrate(&mut self) -> Result<()> {
        let version = self.get_schema_version()?;

        if version < 1 {
            self.migrate_v1()?;
        }

        // Future migrations:
        // if version < 2 { self.migrate_v2()?; }

        Ok(())
    }

    /// Get current schema version (0 if not initialized)
    fn get_schema_version(&self) -> Result<i32> {
        // Check if schema_version table exists
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_version')",
            [],
            |row| row.get(0),
        )?;

        if !exists {
            return Ok(0);
        }

        let version: i32 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )?;

        Ok(version)
    }

    /// Schema version 1: Initial schema
    fn migrate_v1(&mut self) -> Result<()> {
        log::info!("Running migration v1: initial schema");

        let tx = self.conn.transaction()?;

        tx.execute_batch(
            "
            -- Schema version tracking
            CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER NOT NULL,
                applied_at INTEGER NOT NULL
            );

            -- Environment table
            CREATE TABLE IF NOT EXISTS environments (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                description TEXT,
                is_active INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                last_used_at INTEGER,
                storage_path TEXT NOT NULL,
                parent_env TEXT
            );

            -- Plugin registry
            CREATE TABLE IF NOT EXISTS plugins (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                plugin_id TEXT NOT NULL,
                env_id TEXT NOT NULL,
                display_name TEXT NOT NULL,
                version TEXT,
                source TEXT,
                plugin_type TEXT NOT NULL DEFAULT 'file_based',
                status TEXT NOT NULL DEFAULT 'enabled',
                claude_md_lines INTEGER DEFAULT 0,
                hooks_count INTEGER DEFAULT 0,
                skills_count INTEGER DEFAULT 0,
                commands_count INTEGER DEFAULT 0,
                agents_count INTEGER DEFAULT 0,
                priority INTEGER DEFAULT 100,
                installed_at INTEGER NOT NULL,
                FOREIGN KEY (env_id) REFERENCES environments(id) ON DELETE CASCADE,
                UNIQUE(env_id, plugin_id)
            );

            -- File registry
            CREATE TABLE IF NOT EXISTS file_registry (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                env_id TEXT NOT NULL,
                plugin_id TEXT,
                file_type TEXT NOT NULL,
                relative_path TEXT NOT NULL,
                checksum TEXT,
                is_symlink INTEGER DEFAULT 0,
                symlink_target TEXT,
                source TEXT DEFAULT 'user',
                FOREIGN KEY (env_id) REFERENCES environments(id) ON DELETE CASCADE,
                UNIQUE(env_id, relative_path)
            );
            ",
        )?;

        // Record migration
        tx.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, strftime('%s', 'now'))",
            params![CURRENT_SCHEMA_VERSION],
        )?;

        tx.commit()?;
        Ok(())
    }

    // === Environment CRUD ===

    /// Insert a new environment
    pub fn insert_environment(&self, env: &Environment) -> Result<()> {
        self.conn.execute(
            "INSERT INTO environments (id, name, description, is_active, created_at, updated_at, last_used_at, storage_path, parent_env)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                env.id,
                env.name,
                env.description,
                env.is_active as i32,
                env.created_at.timestamp(),
                env.updated_at.timestamp(),
                env.last_used_at.map(|t| t.timestamp()),
                env.storage_path,
                env.parent_env,
            ],
        )?;
        Ok(())
    }

    /// Get all environments
    pub fn list_environments(&self) -> Result<Vec<Environment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, is_active, created_at, updated_at, last_used_at, storage_path, parent_env
             FROM environments ORDER BY name",
        )?;

        let envs = stmt
            .query_map([], |row| {
                let created_ts: i64 = row.get(4)?;
                let updated_ts: i64 = row.get(5)?;
                let last_used_ts: Option<i64> = row.get(6)?;
                let is_active: i32 = row.get(3)?;

                Ok(Environment {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    is_active: is_active != 0,
                    created_at: Utc.timestamp_opt(created_ts, 0).unwrap(),
                    updated_at: Utc.timestamp_opt(updated_ts, 0).unwrap(),
                    last_used_at: last_used_ts.map(|ts| Utc.timestamp_opt(ts, 0).unwrap()),
                    storage_path: row.get(7)?,
                    parent_env: row.get(8)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(envs)
    }

    /// Get a single environment by name
    pub fn get_environment(&self, name: &str) -> Result<Option<Environment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, is_active, created_at, updated_at, last_used_at, storage_path, parent_env
             FROM environments WHERE name = ?1",
        )?;

        let mut rows = stmt.query_map(params![name], |row| {
            let created_ts: i64 = row.get(4)?;
            let updated_ts: i64 = row.get(5)?;
            let last_used_ts: Option<i64> = row.get(6)?;
            let is_active: i32 = row.get(3)?;

            Ok(Environment {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                is_active: is_active != 0,
                created_at: Utc.timestamp_opt(created_ts, 0).unwrap(),
                updated_at: Utc.timestamp_opt(updated_ts, 0).unwrap(),
                last_used_at: last_used_ts.map(|ts| Utc.timestamp_opt(ts, 0).unwrap()),
                storage_path: row.get(7)?,
                parent_env: row.get(8)?,
            })
        })?;

        match rows.next() {
            Some(Ok(env)) => Ok(Some(env)),
            Some(Err(e)) => Err(CcenvError::Database(e)),
            None => Ok(None),
        }
    }

    /// Get the currently active environment
    pub fn get_active_environment(&self) -> Result<Option<Environment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, is_active, created_at, updated_at, last_used_at, storage_path, parent_env
             FROM environments WHERE is_active = 1",
        )?;

        let mut rows = stmt.query_map([], |row| {
            let created_ts: i64 = row.get(4)?;
            let updated_ts: i64 = row.get(5)?;
            let last_used_ts: Option<i64> = row.get(6)?;

            Ok(Environment {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                is_active: true,
                created_at: Utc.timestamp_opt(created_ts, 0).unwrap(),
                updated_at: Utc.timestamp_opt(updated_ts, 0).unwrap(),
                last_used_at: last_used_ts.map(|ts| Utc.timestamp_opt(ts, 0).unwrap()),
                storage_path: row.get(7)?,
                parent_env: row.get(8)?,
            })
        })?;

        match rows.next() {
            Some(Ok(env)) => Ok(Some(env)),
            Some(Err(e)) => Err(CcenvError::Database(e)),
            None => Ok(None),
        }
    }

    /// Set an environment as active (deactivate all others)
    pub fn set_active_environment(&self, env_name: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;

        // Deactivate all
        tx.execute("UPDATE environments SET is_active = 0", [])?;

        // Activate target
        let now = Utc::now().timestamp();
        let affected = tx.execute(
            "UPDATE environments SET is_active = 1, last_used_at = ?1, updated_at = ?1 WHERE name = ?2",
            params![now, env_name],
        )?;

        if affected == 0 {
            return Err(CcenvError::EnvironmentNotFound(env_name.to_string()));
        }

        tx.commit()?;
        Ok(())
    }

    /// Delete an environment by name
    pub fn delete_environment(&self, name: &str) -> Result<()> {
        let affected = self.conn.execute(
            "DELETE FROM environments WHERE name = ?1",
            params![name],
        )?;

        if affected == 0 {
            return Err(CcenvError::EnvironmentNotFound(name.to_string()));
        }

        Ok(())
    }

    /// Check if an environment exists
    pub fn environment_exists(&self, name: &str) -> Result<bool> {
        let count: i32 = self.conn.query_row(
            "SELECT COUNT(*) FROM environments WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Rename an environment (update name and storage_path)
    pub fn rename_environment(&self, old_name: &str, new_name: &str, new_path: &str) -> Result<()> {
        let affected = self.conn.execute(
            "UPDATE environments SET name = ?1, storage_path = ?2 WHERE name = ?3",
            params![new_name, new_path, old_name],
        )?;

        if affected == 0 {
            return Err(CcenvError::EnvironmentNotFound(old_name.to_string()));
        }

        // Update plugin records that reference this environment
        self.conn.execute(
            "UPDATE plugins SET env_id = ?1 WHERE env_id = ?2",
            params![new_name, old_name],
        )?;

        // Update file_registry records
        self.conn.execute(
            "UPDATE file_registry SET env_id = ?1 WHERE env_id = ?2",
            params![new_name, old_name],
        )?;

        Ok(())
    }

    // === Plugin CRUD ===

    /// Insert a plugin record for an environment
    pub fn insert_plugin(
        &self,
        env_id: &str,
        plugin_id: &str,
        display_name: &str,
        version: Option<&str>,
        source: Option<&str>,
        plugin_type: &str,
        claude_md_lines: i32,
        hooks_count: i32,
        skills_count: i32,
        commands_count: i32,
        agents_count: i32,
        priority: i32,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO plugins (plugin_id, env_id, display_name, version, source, plugin_type, status, claude_md_lines, hooks_count, skills_count, commands_count, agents_count, priority, installed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'enabled', ?7, ?8, ?9, ?10, ?11, ?12, strftime('%s', 'now'))",
            params![plugin_id, env_id, display_name, version, source, plugin_type, claude_md_lines, hooks_count, skills_count, commands_count, agents_count, priority],
        )?;
        Ok(())
    }

    /// List all plugins for an environment
    pub fn list_plugins(&self, env_id: &str) -> Result<Vec<PluginRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, plugin_id, env_id, display_name, version, source, plugin_type, status, claude_md_lines, hooks_count, skills_count, commands_count, agents_count, priority, installed_at
             FROM plugins WHERE env_id = ?1 ORDER BY priority, plugin_id",
        )?;

        let plugins = stmt
            .query_map(params![env_id], |row| {
                Ok(PluginRecord {
                    id: row.get(0)?,
                    plugin_id: row.get(1)?,
                    env_id: row.get(2)?,
                    display_name: row.get(3)?,
                    version: row.get(4)?,
                    source: row.get(5)?,
                    plugin_type: row.get(6)?,
                    status: row.get(7)?,
                    claude_md_lines: row.get(8)?,
                    hooks_count: row.get(9)?,
                    skills_count: row.get(10)?,
                    commands_count: row.get(11)?,
                    agents_count: row.get(12)?,
                    priority: row.get(13)?,
                    installed_at: row.get(14)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(plugins)
    }

    /// Get a specific plugin by plugin_id and env_id
    pub fn get_plugin(&self, env_id: &str, plugin_id: &str) -> Result<Option<PluginRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, plugin_id, env_id, display_name, version, source, plugin_type, status, claude_md_lines, hooks_count, skills_count, commands_count, agents_count, priority, installed_at
             FROM plugins WHERE env_id = ?1 AND plugin_id = ?2",
        )?;

        let mut rows = stmt.query_map(params![env_id, plugin_id], |row| {
            Ok(PluginRecord {
                id: row.get(0)?,
                plugin_id: row.get(1)?,
                env_id: row.get(2)?,
                display_name: row.get(3)?,
                version: row.get(4)?,
                source: row.get(5)?,
                plugin_type: row.get(6)?,
                status: row.get(7)?,
                claude_md_lines: row.get(8)?,
                hooks_count: row.get(9)?,
                skills_count: row.get(10)?,
                commands_count: row.get(11)?,
                agents_count: row.get(12)?,
                priority: row.get(13)?,
                installed_at: row.get(14)?,
            })
        })?;

        match rows.next() {
            Some(Ok(p)) => Ok(Some(p)),
            Some(Err(e)) => Err(CcenvError::Database(e)),
            None => Ok(None),
        }
    }

    /// Update plugin status (enable/disable)
    pub fn update_plugin_status(&self, env_id: &str, plugin_id: &str, status: &str) -> Result<()> {
        let affected = self.conn.execute(
            "UPDATE plugins SET status = ?1 WHERE env_id = ?2 AND plugin_id = ?3",
            params![status, env_id, plugin_id],
        )?;
        if affected == 0 {
            return Err(CcenvError::PluginNotFound(plugin_id.to_string()));
        }
        Ok(())
    }

    /// Update plugin metadata (counts, version, etc.)
    pub fn update_plugin_metadata(
        &self,
        env_id: &str,
        plugin_id: &str,
        version: Option<&str>,
        claude_md_lines: i32,
        hooks_count: i32,
        skills_count: i32,
        commands_count: i32,
        agents_count: i32,
    ) -> Result<()> {
        let affected = self.conn.execute(
            "UPDATE plugins SET version = ?1, claude_md_lines = ?2, hooks_count = ?3, skills_count = ?4, commands_count = ?5, agents_count = ?6
             WHERE env_id = ?7 AND plugin_id = ?8",
            params![version, claude_md_lines, hooks_count, skills_count, commands_count, agents_count, env_id, plugin_id],
        )?;
        if affected == 0 {
            return Err(CcenvError::PluginNotFound(plugin_id.to_string()));
        }
        Ok(())
    }

    /// Delete a plugin from an environment
    pub fn delete_plugin(&self, env_id: &str, plugin_id: &str) -> Result<()> {
        let affected = self.conn.execute(
            "DELETE FROM plugins WHERE env_id = ?1 AND plugin_id = ?2",
            params![env_id, plugin_id],
        )?;
        if affected == 0 {
            return Err(CcenvError::PluginNotFound(plugin_id.to_string()));
        }
        Ok(())
    }

    /// Delete all plugins for an environment
    pub fn delete_all_plugins(&self, env_id: &str) -> Result<usize> {
        let affected = self.conn.execute(
            "DELETE FROM plugins WHERE env_id = ?1",
            params![env_id],
        )?;
        Ok(affected)
    }

    // === File Registry ===

    /// Insert a file registry entry
    pub fn insert_file_entry(
        &self,
        env_id: &str,
        plugin_id: Option<&str>,
        file_type: &str,
        relative_path: &str,
        checksum: Option<&str>,
        is_symlink: bool,
        symlink_target: Option<&str>,
        source: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO file_registry (env_id, plugin_id, file_type, relative_path, checksum, is_symlink, symlink_target, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![env_id, plugin_id, file_type, relative_path, checksum, is_symlink as i32, symlink_target, source],
        )?;
        Ok(())
    }

    /// List all file entries for an environment
    pub fn list_file_entries(&self, env_id: &str) -> Result<Vec<FileEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, env_id, plugin_id, file_type, relative_path, checksum, is_symlink, symlink_target, source
             FROM file_registry WHERE env_id = ?1 ORDER BY relative_path",
        )?;

        let entries = stmt
            .query_map(params![env_id], |row| {
                let is_symlink: i32 = row.get(6)?;
                Ok(FileEntry {
                    id: row.get(0)?,
                    env_id: row.get(1)?,
                    plugin_id: row.get(2)?,
                    file_type: row.get(3)?,
                    relative_path: row.get(4)?,
                    checksum: row.get(5)?,
                    is_symlink: is_symlink != 0,
                    symlink_target: row.get(7)?,
                    source: row.get(8)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    /// List file entries for a specific plugin in an environment
    pub fn list_plugin_files(&self, env_id: &str, plugin_id: &str) -> Result<Vec<FileEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, env_id, plugin_id, file_type, relative_path, checksum, is_symlink, symlink_target, source
             FROM file_registry WHERE env_id = ?1 AND plugin_id = ?2 ORDER BY relative_path",
        )?;

        let entries = stmt
            .query_map(params![env_id, plugin_id], |row| {
                let is_symlink: i32 = row.get(6)?;
                Ok(FileEntry {
                    id: row.get(0)?,
                    env_id: row.get(1)?,
                    plugin_id: row.get(2)?,
                    file_type: row.get(3)?,
                    relative_path: row.get(4)?,
                    checksum: row.get(5)?,
                    is_symlink: is_symlink != 0,
                    symlink_target: row.get(7)?,
                    source: row.get(8)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    /// Delete all file entries for a plugin in an environment
    pub fn delete_plugin_files(&self, env_id: &str, plugin_id: &str) -> Result<usize> {
        let affected = self.conn.execute(
            "DELETE FROM file_registry WHERE env_id = ?1 AND plugin_id = ?2",
            params![env_id, plugin_id],
        )?;
        Ok(affected)
    }

    /// Delete all file entries for an environment
    pub fn delete_all_file_entries(&self, env_id: &str) -> Result<usize> {
        let affected = self.conn.execute(
            "DELETE FROM file_registry WHERE env_id = ?1",
            params![env_id],
        )?;
        Ok(affected)
    }

    /// Get the raw connection (for advanced operations)
    pub fn conn(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_database_creation_and_migration() {
        let db = Database::open_in_memory().unwrap();
        let version: i32 = db
            .conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn test_environment_crud() {
        let db = Database::open_in_memory().unwrap();

        // Insert
        let env = Environment::new("test-env".to_string(), "/tmp/envs/test-env".to_string());
        db.insert_environment(&env).unwrap();

        // Get
        let fetched = db.get_environment("test-env").unwrap().unwrap();
        assert_eq!(fetched.name, "test-env");
        assert!(!fetched.is_active);

        // List
        let all = db.list_environments().unwrap();
        assert_eq!(all.len(), 1);

        // Set active
        db.set_active_environment("test-env").unwrap();
        let active = db.get_active_environment().unwrap().unwrap();
        assert_eq!(active.name, "test-env");
        assert!(active.is_active);

        // Delete
        db.delete_environment("test-env").unwrap();
        let all = db.list_environments().unwrap();
        assert_eq!(all.len(), 0);
    }

    #[test]
    fn test_duplicate_environment_name() {
        let db = Database::open_in_memory().unwrap();

        let env1 = Environment::new("dup".to_string(), "/tmp/1".to_string());
        db.insert_environment(&env1).unwrap();

        let env2 = Environment::new("dup".to_string(), "/tmp/2".to_string());
        assert!(db.insert_environment(&env2).is_err());
    }

    #[test]
    fn test_environment_exists() {
        let db = Database::open_in_memory().unwrap();
        assert!(!db.environment_exists("ghost").unwrap());

        let env = Environment::new("real".to_string(), "/tmp/real".to_string());
        db.insert_environment(&env).unwrap();
        assert!(db.environment_exists("real").unwrap());
    }

    #[test]
    fn test_plugin_crud() {
        let db = Database::open_in_memory().unwrap();

        // Create an environment first
        let env = Environment::new("test-env".to_string(), "/tmp/test".to_string());
        db.insert_environment(&env).unwrap();

        // Insert plugin
        db.insert_plugin(
            &env.id, "omc", "oh-my-claudecode", Some("4.2.7"), None,
            "file_based", 348, 7, 4, 2, 1, 100,
        ).unwrap();

        // List
        let plugins = db.list_plugins(&env.id).unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].plugin_id, "omc");
        assert_eq!(plugins[0].hooks_count, 7);

        // Get
        let p = db.get_plugin(&env.id, "omc").unwrap().unwrap();
        assert_eq!(p.display_name, "oh-my-claudecode");
        assert_eq!(p.version, Some("4.2.7".to_string()));

        // Update status
        db.update_plugin_status(&env.id, "omc", "disabled").unwrap();
        let p = db.get_plugin(&env.id, "omc").unwrap().unwrap();
        assert_eq!(p.status, "disabled");

        // Delete
        db.delete_plugin(&env.id, "omc").unwrap();
        assert!(db.get_plugin(&env.id, "omc").unwrap().is_none());
    }

    #[test]
    fn test_file_registry() {
        let db = Database::open_in_memory().unwrap();

        let env = Environment::new("test-env".to_string(), "/tmp/test".to_string());
        db.insert_environment(&env).unwrap();

        // Insert file entries
        db.insert_file_entry(&env.id, Some("omc"), "hook", "hooks/keyword-detector.mjs", Some("abc123"), false, None, "plugin").unwrap();
        db.insert_file_entry(&env.id, Some("omc"), "hook", "hooks/session-start.mjs", Some("def456"), false, None, "plugin").unwrap();
        db.insert_file_entry(&env.id, None, "skill", "skills/my-skill/", None, true, Some("/custom/path"), "user").unwrap();

        // List all
        let all = db.list_file_entries(&env.id).unwrap();
        assert_eq!(all.len(), 3);

        // List by plugin
        let omc_files = db.list_plugin_files(&env.id, "omc").unwrap();
        assert_eq!(omc_files.len(), 2);

        // Delete plugin files
        let deleted = db.delete_plugin_files(&env.id, "omc").unwrap();
        assert_eq!(deleted, 2);

        let remaining = db.list_file_entries(&env.id).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].source, "user");
    }
}
