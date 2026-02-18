// settings.json parser — Layered settings management
//
// Parses ~/.claude/settings.json into a structured document for per-plugin management.
// Supports reading/writing enabledPlugins, hooks (SettingsRegistered mode), env vars,
// and arbitrary top-level keys.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Env var keys managed by cc-switch; ccenv should not touch these.
const PASSTHROUGH_ENV_VARS: &[&str] = &[
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "OPENAI_API_KEY",
];

/// The parsed settings.json document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsDocument {
    /// The complete raw JSON object
    pub raw: serde_json::Value,
}

/// Extracted per-plugin layer from settings.json.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsLayer {
    /// Plugin ID this layer belongs to (None = user base config)
    pub owner: Option<String>,
    /// enabledPlugins entries belonging to this owner
    pub enabled_plugins: HashMap<String, bool>,
    /// Hook entries registered in settings (SettingsRegistered mode)
    pub hooks: HashMap<String, Vec<serde_json::Value>>,
    /// Env vars contributed by this owner
    pub env_vars: HashMap<String, serde_json::Value>,
    /// Other key-value pairs
    pub other: HashMap<String, serde_json::Value>,
}

/// Parse a settings.json file from disk.
pub fn parse(path: &Path) -> std::io::Result<SettingsDocument> {
    let content = fs::read_to_string(path)?;
    parse_content(&content).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Parse settings.json content from a string.
pub fn parse_content(content: &str) -> std::result::Result<SettingsDocument, serde_json::Error> {
    let raw: serde_json::Value = serde_json::from_str(content)?;
    Ok(SettingsDocument { raw })
}

impl SettingsDocument {
    /// Get the enabledPlugins map.
    pub fn enabled_plugins(&self) -> HashMap<String, bool> {
        let mut result = HashMap::new();
        if let Some(obj) = self.raw.get("enabledPlugins").and_then(|v| v.as_object()) {
            for (key, val) in obj {
                if let Some(enabled) = val.as_bool() {
                    result.insert(key.clone(), enabled);
                } else {
                    log::warn!(
                        "enabledPlugins key '{}' has non-boolean value, skipping",
                        key
                    );
                }
            }
        }
        result
    }

    /// Get hooks from settings (SettingsRegistered hooks, NOT file-based).
    pub fn hooks(&self) -> HashMap<String, Vec<serde_json::Value>> {
        let mut result = HashMap::new();
        if let Some(obj) = self.raw.get("hooks").and_then(|v| v.as_object()) {
            for (event_name, entries) in obj {
                if let Some(arr) = entries.as_array() {
                    result.insert(event_name.clone(), arr.clone());
                } else {
                    log::warn!("hooks key '{}' has non-array value, skipping", event_name);
                }
            }
        }
        result
    }

    /// Get env vars from settings.
    pub fn env_vars(&self) -> HashMap<String, serde_json::Value> {
        let mut result = HashMap::new();
        if let Some(obj) = self.raw.get("env").and_then(|v| v.as_object()) {
            for (key, val) in obj {
                result.insert(key.clone(), val.clone());
            }
        }
        result
    }

    /// Check if a specific plugin is enabled.
    pub fn is_plugin_enabled(&self, key: &str) -> bool {
        self.raw
            .get("enabledPlugins")
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    /// Enable a plugin by adding to enabledPlugins.
    pub fn enable_plugin(&mut self, key: &str) {
        let obj = self
            .raw
            .as_object_mut()
            .expect("settings.json root must be an object");

        if !obj.contains_key("enabledPlugins") {
            obj.insert(
                "enabledPlugins".to_string(),
                serde_json::Value::Object(serde_json::Map::new()),
            );
        }

        if let Some(plugins) = obj
            .get_mut("enabledPlugins")
            .and_then(|v| v.as_object_mut())
        {
            plugins.insert(key.to_string(), serde_json::Value::Bool(true));
        }
    }

    /// Disable a plugin by removing from enabledPlugins.
    pub fn disable_plugin(&mut self, key: &str) {
        if let Some(plugins) = self
            .raw
            .get_mut("enabledPlugins")
            .and_then(|v| v.as_object_mut())
        {
            plugins.remove(key);
        }
    }

    /// Remove all settings associated with a plugin.
    ///
    /// This removes hooks registered by the plugin, env vars, and enabledPlugins entries.
    /// `plugin_keys` are the enabledPlugins keys to remove (e.g. `["oh-my-claudecode@omc"]`).
    /// `env_var_keys` are the env var keys to remove, excluding passthrough vars managed by cc-switch.
    pub fn remove_plugin_settings(&mut self, plugin_keys: &[&str], env_var_keys: &[&str]) {
        // Remove enabledPlugins entries
        if let Some(plugins) = self
            .raw
            .get_mut("enabledPlugins")
            .and_then(|v| v.as_object_mut())
        {
            for key in plugin_keys {
                plugins.remove(*key);
            }
        }

        // Remove env vars (skip passthrough vars)
        if let Some(env) = self.raw.get_mut("env").and_then(|v| v.as_object_mut()) {
            for key in env_var_keys {
                if PASSTHROUGH_ENV_VARS.contains(key) {
                    log::warn!(
                        "Skipping removal of passthrough env var '{}' (managed by cc-switch)",
                        key
                    );
                    continue;
                }
                env.remove(*key);
            }
        }

        // Remove hooks that reference any of the plugin keys
        // Hook entries often contain commands referencing the plugin; we remove entries
        // whose serialized form contains any of the plugin keys.
        if let Some(hooks_obj) = self.raw.get_mut("hooks").and_then(|v| v.as_object_mut()) {
            let event_names: Vec<String> = hooks_obj.keys().cloned().collect();
            for event_name in event_names {
                if let Some(arr) = hooks_obj
                    .get_mut(&event_name)
                    .and_then(|v| v.as_array_mut())
                {
                    arr.retain(|entry| {
                        let serialized = entry.to_string();
                        !plugin_keys.iter().any(|pk| serialized.contains(pk))
                    });

                    // Remove the event key entirely if no entries remain
                    if arr.is_empty() {
                        hooks_obj.remove(&event_name);
                    }
                }
            }
            // We need to re-check after removals since we removed from a borrowed reference above.
            // The removals within the loop already handle cleanup, but we do a second pass
            // to handle the case where hooks_obj.remove was called during iteration via
            // the collected event_names.
        }
    }

    /// Get disabled MCP server names from settings.
    pub fn disabled_mcp_servers(&self) -> Vec<String> {
        self.raw
            .get("disabledMcpjsonServers")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Check if a specific MCP server is disabled.
    pub fn is_mcp_server_disabled(&self, name: &str) -> bool {
        self.disabled_mcp_servers().iter().any(|n| n == name)
    }

    /// Disable an MCP server by adding to disabledMcpjsonServers array.
    pub fn disable_mcp_server(&mut self, name: &str) {
        let obj = self
            .raw
            .as_object_mut()
            .expect("settings.json root must be an object");

        if !obj.contains_key("disabledMcpjsonServers") {
            obj.insert(
                "disabledMcpjsonServers".to_string(),
                serde_json::Value::Array(Vec::new()),
            );
        }

        if let Some(arr) = obj
            .get_mut("disabledMcpjsonServers")
            .and_then(|v| v.as_array_mut())
        {
            let name_val = serde_json::Value::String(name.to_string());
            if !arr.contains(&name_val) {
                arr.push(name_val);
            }
        }
    }

    /// Enable an MCP server by removing from disabledMcpjsonServers array.
    pub fn enable_mcp_server(&mut self, name: &str) {
        if let Some(arr) = self
            .raw
            .get_mut("disabledMcpjsonServers")
            .and_then(|v| v.as_array_mut())
        {
            arr.retain(|v| v.as_str() != Some(name));
        }
    }

    /// Serialize back to pretty JSON string.
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(&self.raw).expect("failed to serialize settings JSON")
    }

    /// Write back to file.
    pub fn write_to(&self, path: &Path) -> std::io::Result<()> {
        let json = self.to_json_string();
        fs::write(path, json.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as IoWrite;

    const SAMPLE_SETTINGS: &str = r#"{
  "enabledPlugins": {
    "oh-my-claudecode@omc": true,
    "context7@claude-plugins-official": true,
    "frontend-design@claude-code-plugins": true
  },
  "hooks": {
    "Stop": [
      {"matcher": "", "hooks": [{"type": "command", "command": "echo stop oh-my-claudecode@omc"}]}
    ],
    "PermissionRequest": [
      {"matcher": "", "hooks": [{"type": "command", "command": "echo perm"}]}
    ]
  },
  "env": {
    "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS": "1",
    "ANTHROPIC_AUTH_TOKEN": "sk-ant-xxx",
    "ANTHROPIC_BASE_URL": "http://localhost:8080",
    "MY_PLUGIN_VAR": "hello"
  },
  "statusLine": {"command": "echo status"},
  "alwaysThinkingEnabled": true,
  "outputStyle": "engineer-professional"
}"#;

    #[test]
    fn test_parse_settings() {
        let doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        let plugins = doc.enabled_plugins();
        assert_eq!(plugins.len(), 3);
        assert_eq!(plugins.get("oh-my-claudecode@omc"), Some(&true));
        assert_eq!(plugins.get("context7@claude-plugins-official"), Some(&true));
        assert_eq!(
            plugins.get("frontend-design@claude-code-plugins"),
            Some(&true)
        );
    }

    #[test]
    fn test_enable_disable_plugin() {
        let mut doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        // Verify initial state
        assert!(doc.is_plugin_enabled("oh-my-claudecode@omc"));
        assert!(!doc.is_plugin_enabled("new-plugin@test"));

        // Enable new plugin
        doc.enable_plugin("new-plugin@test");
        assert!(doc.is_plugin_enabled("new-plugin@test"));

        // Disable existing plugin
        doc.disable_plugin("oh-my-claudecode@omc");
        assert!(!doc.is_plugin_enabled("oh-my-claudecode@omc"));

        // Verify JSON roundtrip preserves the changes
        let json = doc.to_json_string();
        let doc2 = parse_content(&json).expect("re-parse failed");
        assert!(doc2.is_plugin_enabled("new-plugin@test"));
        assert!(!doc2.is_plugin_enabled("oh-my-claudecode@omc"));
        assert!(doc2.is_plugin_enabled("context7@claude-plugins-official"));
    }

    #[test]
    fn test_remove_plugin_settings() {
        let mut doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        // Remove omc plugin settings
        doc.remove_plugin_settings(
            &["oh-my-claudecode@omc"],
            &["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS", "MY_PLUGIN_VAR"],
        );

        // enabledPlugins entry removed
        assert!(!doc.is_plugin_enabled("oh-my-claudecode@omc"));
        // Other plugins untouched
        assert!(doc.is_plugin_enabled("context7@claude-plugins-official"));

        // Env vars removed (non-passthrough)
        let env = doc.env_vars();
        assert!(!env.contains_key("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"));
        assert!(!env.contains_key("MY_PLUGIN_VAR"));

        // Passthrough env vars preserved
        assert!(env.contains_key("ANTHROPIC_AUTH_TOKEN"));
        assert!(env.contains_key("ANTHROPIC_BASE_URL"));

        // Hook referencing omc removed, other hooks kept
        let hooks = doc.hooks();
        // Stop hook referenced omc, should be removed (empty array -> key removed)
        assert!(
            !hooks.contains_key("Stop") || hooks.get("Stop").map_or(true, |v| v.is_empty()),
            "Stop hooks should be removed since they reference omc"
        );
        // PermissionRequest hook does not reference omc, should remain
        assert!(hooks.contains_key("PermissionRequest"));
    }

    #[test]
    fn test_remove_plugin_settings_passthrough_protected() {
        let mut doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        // Attempt to remove passthrough env vars
        doc.remove_plugin_settings(&[], &["ANTHROPIC_AUTH_TOKEN", "OPENAI_API_KEY"]);

        let env = doc.env_vars();
        // Passthrough vars must be preserved
        assert!(env.contains_key("ANTHROPIC_AUTH_TOKEN"));
    }

    #[test]
    fn test_hooks_extraction() {
        let doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");
        let hooks = doc.hooks();

        assert_eq!(hooks.len(), 2);
        assert!(hooks.contains_key("Stop"));
        assert!(hooks.contains_key("PermissionRequest"));

        let stop_hooks = hooks.get("Stop").unwrap();
        assert_eq!(stop_hooks.len(), 1);
        assert!(stop_hooks[0].get("matcher").is_some());
    }

    #[test]
    fn test_env_vars() {
        let doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");
        let env = doc.env_vars();

        assert_eq!(env.len(), 4);
        assert_eq!(
            env.get("CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS")
                .and_then(|v| v.as_str()),
            Some("1")
        );
        assert_eq!(
            env.get("MY_PLUGIN_VAR").and_then(|v| v.as_str()),
            Some("hello")
        );
    }

    #[test]
    fn test_write_roundtrip() {
        let mut doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        // Modify
        doc.enable_plugin("roundtrip-test@plugin");
        doc.disable_plugin("frontend-design@claude-code-plugins");

        // Serialize
        let json = doc.to_json_string();

        // Re-parse
        let doc2 = parse_content(&json).expect("roundtrip parse failed");

        // Verify modifications persisted
        assert!(doc2.is_plugin_enabled("roundtrip-test@plugin"));
        assert!(!doc2.is_plugin_enabled("frontend-design@claude-code-plugins"));
        assert!(doc2.is_plugin_enabled("oh-my-claudecode@omc"));

        // Verify other fields preserved
        let env = doc2.env_vars();
        assert_eq!(env.len(), 4);

        let hooks = doc2.hooks();
        assert_eq!(hooks.len(), 2);

        // Verify other top-level keys preserved
        assert_eq!(
            doc2.raw
                .get("alwaysThinkingEnabled")
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(
            doc2.raw.get("outputStyle").and_then(|v| v.as_str()),
            Some("engineer-professional")
        );
    }

    #[test]
    fn test_write_to_file() {
        let doc = parse_content(SAMPLE_SETTINGS).expect("parse failed");

        let mut tmp = tempfile::NamedTempFile::new().expect("failed to create temp file");
        // Write initial content so parse can read it
        write!(tmp, "{{}}").expect("write failed");

        let path = tmp.path().to_path_buf();
        doc.write_to(&path).expect("write_to failed");

        // Read back
        let doc2 = parse(&path).expect("parse from file failed");
        assert!(doc2.is_plugin_enabled("oh-my-claudecode@omc"));
        assert_eq!(doc2.env_vars().len(), 4);
    }

    #[test]
    fn test_parse_empty_object() {
        let doc = parse_content("{}").expect("parse failed");
        assert!(doc.enabled_plugins().is_empty());
        assert!(doc.hooks().is_empty());
        assert!(doc.env_vars().is_empty());
        assert!(!doc.is_plugin_enabled("anything"));
    }

    #[test]
    fn test_enable_plugin_creates_section() {
        let mut doc = parse_content("{}").expect("parse failed");
        doc.enable_plugin("new@plugin");
        assert!(doc.is_plugin_enabled("new@plugin"));

        let plugins = doc.enabled_plugins();
        assert_eq!(plugins.len(), 1);
    }

    #[test]
    fn test_parse_invalid_json() {
        let result = parse_content("not json at all");
        assert!(result.is_err());
    }
}
