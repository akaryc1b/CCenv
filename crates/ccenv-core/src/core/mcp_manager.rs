// MCP Manager — List and toggle MCP servers within environments
//
// Coordinates .mcp.json parsing (read-only) with settings.json manipulation
// for disabledMcpjsonServers. Acts as the bridge between:
// - mcp_json (read server definitions from .mcp.json)
// - settings_json (read/write disabled state via disabledMcpjsonServers)
// - database (resolve environment active/inactive status)

use crate::parsers::{mcp_json, settings_json};
use crate::storage::database::Database;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use crate::utils::lock::FileLock;
use std::collections::HashMap;

/// MCP server info combining .mcp.json entry with disabled status from settings.json.
#[derive(Debug, Clone, serde::Serialize)]
pub struct McpServerWithStatus {
    pub name: String,
    pub server_type: String,
    pub command: Option<String>,
    pub url: Option<String>,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub is_disabled: bool,
}

/// Result of copying MCP servers between environments.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CopyMcpResult {
    pub copied: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// High-level MCP server management operations.
pub struct McpManager {
    paths: CcenvPaths,
}

impl McpManager {
    pub fn new(paths: CcenvPaths) -> Self {
        Self { paths }
    }

    /// List MCP servers for a given environment, merging .mcp.json entries
    /// with disabled status from settings.json.
    pub fn list_mcp_servers(&self, env_name: &str) -> Result<Vec<McpServerWithStatus>> {
        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;

        // Determine scan directory based on active status
        let scan_dir = if env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(env_name)
        };

        // Read .mcp.json (if it exists)
        let mcp_path = scan_dir.join(".mcp.json");
        if !mcp_path.exists() {
            log::info!(
                "No .mcp.json found at {}, returning empty list",
                mcp_path.display()
            );
            return Ok(Vec::new());
        }

        let mcp_doc = mcp_json::parse(&mcp_path).map_err(|e| {
            CcenvError::Config(format!("Failed to parse .mcp.json: {}", e))
        })?;
        let entries = mcp_doc.list_servers();

        // Read settings.json for disabled list
        let settings_path = scan_dir.join("settings.json");
        let disabled_names: Vec<String> = if settings_path.exists() {
            match settings_json::parse(&settings_path) {
                Ok(doc) => doc.disabled_mcp_servers(),
                Err(e) => {
                    log::warn!(
                        "Failed to parse settings.json at {}: {}. Assuming no disabled servers.",
                        settings_path.display(),
                        e
                    );
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };

        // Merge entries with disabled status
        let servers = entries
            .into_iter()
            .map(|entry| McpServerWithStatus {
                is_disabled: disabled_names.contains(&entry.name),
                name: entry.name,
                server_type: entry.server_type,
                command: entry.command,
                url: entry.url,
                args: entry.args,
                env: entry.env,
            })
            .collect();

        Ok(servers)
    }

    /// Toggle MCP server enabled/disabled status in settings.json.
    pub fn toggle_mcp_server(
        &self,
        env_name: &str,
        server_name: &str,
        enabled: bool,
    ) -> Result<()> {
        let _lock = FileLock::acquire(&self.paths)?;

        let db = self.open_db()?;
        let env = db
            .get_environment(env_name)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(env_name.to_string()))?;

        // Determine settings.json path based on active status
        let settings_path = if env.is_active {
            self.paths.claude_path("settings.json")
        } else {
            self.paths.env_dir(env_name).join("settings.json")
        };

        // Parse or create settings.json
        let mut doc = if settings_path.exists() {
            settings_json::parse(&settings_path).map_err(|e| {
                CcenvError::Config(format!("Failed to parse settings.json: {}", e))
            })?
        } else {
            settings_json::parse_content("{}").map_err(|e| {
                CcenvError::Config(format!("Failed to create empty settings: {}", e))
            })?
        };

        // Toggle the server
        if enabled {
            doc.enable_mcp_server(server_name);
        } else {
            doc.disable_mcp_server(server_name);
        }

        // Write back
        doc.write_to(&settings_path).map_err(|e| {
            CcenvError::Config(format!("Failed to write settings.json: {}", e))
        })?;

        // If active env, snapshot settings to env directory
        if env.is_active {
            self.snapshot_settings_to_env(env_name)?;
        }

        log::info!(
            "MCP server '{}' {} in environment '{}'",
            server_name,
            if enabled { "enabled" } else { "disabled" },
            env_name
        );

        Ok(())
    }

    /// Copy MCP servers from one environment to another.
    ///
    /// Copies selected server entries from source .mcp.json to target .mcp.json,
    /// and synchronizes disabled status from source settings.json to target settings.json.
    pub fn copy_mcp_servers(
        &self,
        from_env: &str,
        to_env: &str,
        server_names: &[String],
        overwrite: bool,
    ) -> Result<CopyMcpResult> {
        if from_env == to_env {
            return Err(CcenvError::Config(
                "Cannot copy MCP servers to the same environment".to_string(),
            ));
        }

        let _lock = FileLock::acquire(&self.paths)?;

        let db = self.open_db()?;
        let src_env = db
            .get_environment(from_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(from_env.to_string()))?;
        let dst_env = db
            .get_environment(to_env)?
            .ok_or_else(|| CcenvError::EnvironmentNotFound(to_env.to_string()))?;

        // Determine directories
        let src_dir = if src_env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(from_env)
        };
        let dst_dir = if dst_env.is_active {
            self.paths.claude_dir().to_path_buf()
        } else {
            self.paths.env_dir(to_env)
        };

        // Parse source .mcp.json
        let src_mcp_path = src_dir.join(".mcp.json");
        if !src_mcp_path.exists() {
            return Err(CcenvError::Config(format!(
                "Source environment '{}' has no .mcp.json",
                from_env
            )));
        }
        let src_mcp_raw: serde_json::Value = {
            let content = std::fs::read_to_string(&src_mcp_path)?;
            serde_json::from_str(&content).map_err(|e| {
                CcenvError::Config(format!("Failed to parse source .mcp.json: {}", e))
            })?
        };

        // Parse source settings.json for disabled list
        let src_settings_path = src_dir.join("settings.json");
        let src_disabled: Vec<String> = if src_settings_path.exists() {
            match settings_json::parse(&src_settings_path) {
                Ok(doc) => doc.disabled_mcp_servers(),
                Err(_) => Vec::new(),
            }
        } else {
            Vec::new()
        };

        // Parse or create target .mcp.json
        let dst_mcp_path = dst_dir.join(".mcp.json");
        let mut dst_mcp_raw: serde_json::Value = if dst_mcp_path.exists() {
            let content = std::fs::read_to_string(&dst_mcp_path)?;
            serde_json::from_str(&content).map_err(|e| {
                CcenvError::Config(format!("Failed to parse target .mcp.json: {}", e))
            })?
        } else {
            serde_json::json!({"mcpServers": {}})
        };

        // Parse or create target settings.json
        let dst_settings_path = dst_dir.join("settings.json");
        let mut dst_settings = if dst_settings_path.exists() {
            settings_json::parse(&dst_settings_path).map_err(|e| {
                CcenvError::Config(format!("Failed to parse target settings.json: {}", e))
            })?
        } else {
            settings_json::parse_content("{}").map_err(|e| {
                CcenvError::Config(format!("Failed to create empty settings: {}", e))
            })?
        };

        // Ensure dst has mcpServers object
        if dst_mcp_raw.get("mcpServers").is_none() {
            dst_mcp_raw
                .as_object_mut()
                .expect("root must be object")
                .insert(
                    "mcpServers".to_string(),
                    serde_json::Value::Object(serde_json::Map::new()),
                );
        }

        let mut result = CopyMcpResult {
            copied: Vec::new(),
            skipped: Vec::new(),
            failed: Vec::new(),
        };

        let src_servers = src_mcp_raw
            .get("mcpServers")
            .and_then(|v| v.as_object());

        for name in server_names {
            // Extract source server config
            let src_config = match src_servers.and_then(|s| s.get(name)) {
                Some(config) => config.clone(),
                None => {
                    result
                        .failed
                        .push((name.clone(), format!("Server '{}' not found in source", name)));
                    continue;
                }
            };

            // Check target for existing server
            let dst_servers = dst_mcp_raw
                .get("mcpServers")
                .and_then(|v| v.as_object())
                .unwrap();
            if dst_servers.contains_key(name) && !overwrite {
                result.skipped.push(name.clone());
                continue; // skip — do NOT modify disabled state
            }

            // Insert/replace server entry in target
            dst_mcp_raw
                .get_mut("mcpServers")
                .and_then(|v| v.as_object_mut())
                .unwrap()
                .insert(name.clone(), src_config);

            // Sync disabled state (only for non-skipped servers)
            let is_src_disabled = src_disabled.iter().any(|n| n == name);
            if is_src_disabled {
                dst_settings.disable_mcp_server(name);
            } else {
                dst_settings.enable_mcp_server(name);
            }

            result.copied.push(name.clone());
        }

        // Early return if nothing was copied (avoid unnecessary I/O)
        if result.copied.is_empty() {
            return Ok(result);
        }

        // Write target .mcp.json (via temp file + rename for atomicity)
        let dst_mcp_tmp = dst_mcp_path.with_extension("json.tmp");
        let mcp_json_str = serde_json::to_string_pretty(&dst_mcp_raw)
            .map_err(|e| CcenvError::Config(format!("Failed to serialize .mcp.json: {}", e)))?;
        std::fs::write(&dst_mcp_tmp, mcp_json_str.as_bytes())?;
        std::fs::rename(&dst_mcp_tmp, &dst_mcp_path)?;

        // Write target settings.json (via temp file + rename)
        let dst_settings_tmp = dst_settings_path.with_extension("json.tmp");
        dst_settings.write_to(&dst_settings_tmp)?;
        std::fs::rename(&dst_settings_tmp, &dst_settings_path)?;

        // Snapshot sync if target is active environment
        if dst_env.is_active {
            self.snapshot_mcp_files_to_env(to_env)?;
        }

        log::info!(
            "Copied {} MCP servers from '{}' to '{}' (skipped: {}, failed: {})",
            result.copied.len(),
            from_env,
            to_env,
            result.skipped.len(),
            result.failed.len(),
        );

        Ok(result)
    }

    // --- Internal helpers ---

    fn open_db(&self) -> Result<Database> {
        if !self.paths.is_initialized() {
            return Err(CcenvError::DatabaseNotInitialized);
        }
        Database::open(&self.paths)
    }

    /// Copy settings.json from ~/.claude/ to the active env directory.
    fn snapshot_settings_to_env(&self, env_name: &str) -> Result<()> {
        let src = self.paths.claude_path("settings.json");
        let dst = self.paths.env_dir(env_name).join("settings.json");
        if src.exists() {
            std::fs::copy(&src, &dst)?;
        }
        Ok(())
    }

    /// Copy both .mcp.json and settings.json from ~/.claude/ to the active env directory.
    fn snapshot_mcp_files_to_env(&self, env_name: &str) -> Result<()> {
        let env_dir = self.paths.env_dir(env_name);

        let mcp_src = self.paths.claude_path(".mcp.json");
        let mcp_dst = env_dir.join(".mcp.json");
        if mcp_src.exists() {
            std::fs::copy(&mcp_src, &mcp_dst)?;
        }

        let settings_src = self.paths.claude_path("settings.json");
        let settings_dst = env_dir.join("settings.json");
        if settings_src.exists() {
            std::fs::copy(&settings_src, &settings_dst)?;
        }

        Ok(())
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

        fs::create_dir_all(&claude_dir).unwrap();

        // Minimal CLAUDE.md
        fs::write(claude_dir.join("CLAUDE.md"), "# Test").unwrap();

        // settings.json with some disabled MCP servers
        let settings = serde_json::json!({
            "enabledPlugins": {},
            "disabledMcpjsonServers": ["disabled-server"]
        });
        fs::write(
            claude_dir.join("settings.json"),
            serde_json::to_string_pretty(&settings).unwrap(),
        )
        .unwrap();

        // .mcp.json with server entries
        let mcp = serde_json::json!({
            "mcpServers": {
                "filesystem": {
                    "type": "stdio",
                    "command": "npx",
                    "args": ["-y", "@modelcontextprotocol/server-filesystem"],
                    "env": { "NODE_ENV": "production" }
                },
                "disabled-server": {
                    "type": "sse",
                    "url": "http://localhost:3000/sse"
                },
                "active-server": {
                    "type": "http",
                    "url": "http://localhost:8080/mcp"
                }
            }
        });
        fs::write(
            claude_dir.join(".mcp.json"),
            serde_json::to_string_pretty(&mcp).unwrap(),
        )
        .unwrap();

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        (tmp, paths)
    }

    fn init_env(paths: &CcenvPaths) {
        let mgr = EnvManager::new(paths.clone());
        mgr.init().unwrap();
    }

    #[test]
    fn test_list_mcp_servers() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mm = McpManager::new(paths.clone());
        let servers = mm.list_mcp_servers("default").unwrap();

        assert_eq!(servers.len(), 3);

        let fs_server = servers.iter().find(|s| s.name == "filesystem").unwrap();
        assert_eq!(fs_server.server_type, "stdio");
        assert!(!fs_server.is_disabled);

        let disabled = servers
            .iter()
            .find(|s| s.name == "disabled-server")
            .unwrap();
        assert!(disabled.is_disabled);

        let active = servers
            .iter()
            .find(|s| s.name == "active-server")
            .unwrap();
        assert!(!active.is_disabled);
    }

    #[test]
    fn test_toggle_mcp_server_disable() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mm = McpManager::new(paths.clone());

        // Disable filesystem server
        mm.toggle_mcp_server("default", "filesystem", false)
            .unwrap();

        let servers = mm.list_mcp_servers("default").unwrap();
        let fs_server = servers.iter().find(|s| s.name == "filesystem").unwrap();
        assert!(fs_server.is_disabled);
    }

    #[test]
    fn test_toggle_mcp_server_enable() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mm = McpManager::new(paths.clone());

        // Enable previously disabled server
        mm.toggle_mcp_server("default", "disabled-server", true)
            .unwrap();

        let servers = mm.list_mcp_servers("default").unwrap();
        let server = servers
            .iter()
            .find(|s| s.name == "disabled-server")
            .unwrap();
        assert!(!server.is_disabled);
    }

    #[test]
    fn test_list_no_mcp_json() {
        let tmp = TempDir::new().unwrap();
        let base_dir = tmp.path().join("ccenv");
        let claude_dir = tmp.path().join("claude");
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(claude_dir.join("CLAUDE.md"), "# Test").unwrap();
        fs::write(claude_dir.join("settings.json"), "{}").unwrap();
        // No .mcp.json

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        init_env(&paths);

        let mm = McpManager::new(paths.clone());
        let servers = mm.list_mcp_servers("default").unwrap();
        assert!(servers.is_empty());
    }

    #[test]
    fn test_list_env_not_found() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mm = McpManager::new(paths.clone());
        let result = mm.list_mcp_servers("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_copy_mcp_servers_basic() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        // Create an empty target environment (no .mcp.json)
        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", None, true, None).unwrap();

        let mm = McpManager::new(paths.clone());
        let result = mm
            .copy_mcp_servers(
                "default",
                "target",
                &["filesystem".to_string(), "active-server".to_string()],
                false,
            )
            .unwrap();

        assert_eq!(result.copied.len(), 2);
        assert!(result.skipped.is_empty());
        assert!(result.failed.is_empty());

        // Verify servers exist in target
        let target_servers = mm.list_mcp_servers("target").unwrap();
        assert!(target_servers.iter().any(|s| s.name == "filesystem"));
        assert!(target_servers.iter().any(|s| s.name == "active-server"));
    }

    #[test]
    fn test_copy_mcp_servers_skip_existing() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", Some("default"), false, None).unwrap();

        let mm = McpManager::new(paths.clone());

        // target already has all servers from default (cloned via create --from)
        let result = mm
            .copy_mcp_servers(
                "default",
                "target",
                &["filesystem".to_string()],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert_eq!(result.skipped.len(), 1);
        assert_eq!(result.skipped[0], "filesystem");
    }

    #[test]
    fn test_copy_mcp_servers_overwrite() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", Some("default"), false, None).unwrap();

        let mm = McpManager::new(paths.clone());
        let result = mm
            .copy_mcp_servers(
                "default",
                "target",
                &["filesystem".to_string()],
                true, // overwrite
            )
            .unwrap();

        assert_eq!(result.copied.len(), 1);
        assert!(result.skipped.is_empty());
    }

    #[test]
    fn test_copy_mcp_servers_disabled_state() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", None, true, None).unwrap(); // empty env

        let mm = McpManager::new(paths.clone());
        let result = mm
            .copy_mcp_servers(
                "default",
                "target",
                &["disabled-server".to_string(), "filesystem".to_string()],
                false,
            )
            .unwrap();

        assert_eq!(result.copied.len(), 2);

        // Verify disabled state was carried over
        let target_servers = mm.list_mcp_servers("target").unwrap();
        let disabled = target_servers
            .iter()
            .find(|s| s.name == "disabled-server")
            .unwrap();
        assert!(disabled.is_disabled);

        let enabled = target_servers
            .iter()
            .find(|s| s.name == "filesystem")
            .unwrap();
        assert!(!enabled.is_disabled);
    }

    #[test]
    fn test_copy_mcp_servers_not_found() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", None, true, None).unwrap();

        let mm = McpManager::new(paths.clone());
        let result = mm
            .copy_mcp_servers(
                "default",
                "target",
                &["nonexistent-server".to_string()],
                false,
            )
            .unwrap();

        assert!(result.copied.is_empty());
        assert!(result.skipped.is_empty());
        assert_eq!(result.failed.len(), 1);
        assert_eq!(result.failed[0].0, "nonexistent-server");
    }

    #[test]
    fn test_copy_mcp_servers_same_env_error() {
        let (_tmp, paths) = setup_test_env();
        init_env(&paths);

        let mm = McpManager::new(paths.clone());
        let result = mm.copy_mcp_servers(
            "default",
            "default",
            &["filesystem".to_string()],
            false,
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_copy_mcp_servers_no_source_mcp() {
        let tmp = TempDir::new().unwrap();
        let base_dir = tmp.path().join("ccenv");
        let claude_dir = tmp.path().join("claude");
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(claude_dir.join("CLAUDE.md"), "# Test").unwrap();
        fs::write(claude_dir.join("settings.json"), "{}").unwrap();
        // No .mcp.json

        let paths = CcenvPaths::with_dirs(base_dir, claude_dir);
        init_env(&paths);

        let mgr = EnvManager::new(paths.clone());
        mgr.create("target", None, true, None).unwrap();

        let mm = McpManager::new(paths.clone());
        let result = mm.copy_mcp_servers(
            "default",
            "target",
            &["any".to_string()],
            false,
        );

        assert!(result.is_err());
    }
}
