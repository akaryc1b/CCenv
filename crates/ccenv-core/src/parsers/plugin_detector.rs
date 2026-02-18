// Plugin detection engine — multi-source plugin discovery
//
// Scans ~/.claude/ to identify installed plugins using multiple detection sources:
// 1. enabledPlugins from settings.json
// 2. CLAUDE.md HTML comment markers
// 3. Known plugin fingerprints (built-in signatures)
//
// Detection results from all sources are merged into unified DetectedPlugin structs.

use crate::models::plugin::PluginType;
use crate::parsers::claude_md;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

// ---------------------------------------------------------------------------
// Core types
// ---------------------------------------------------------------------------

/// A plugin detected through one or more sources
#[derive(Debug, Clone)]
pub struct DetectedPlugin {
    pub plugin_id: String,
    pub display_name: String,
    pub plugin_type: PluginType,
    pub version: Option<String>,
    pub detection_sources: Vec<DetectionSource>,
    pub claude_md_lines: usize,
    /// Hook file paths relative to hooks/
    pub hooks: Vec<String>,
    /// Skill directory names
    pub skills: Vec<String>,
    /// Command directory names
    pub commands: Vec<String>,
    /// Agent directory names
    pub agents: Vec<String>,
    /// Keys this plugin contributes to settings.json
    pub settings_keys: Vec<String>,
}

/// How a plugin was detected
#[derive(Debug, Clone, PartialEq)]
pub enum DetectionSource {
    /// ~/.claude/plugins/cache/<org>/<name>/<version>/.claude-plugin/plugin.json
    PluginJson,
    /// settings.json enabledPlugins field
    EnabledPlugins,
    /// CLAUDE.md HTML comment markers
    ClaudeMdMarkers,
    /// Known file patterns from signatures
    Fingerprints,
}

/// A known plugin fingerprint for signature-based detection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSignature {
    pub id: String,
    pub name: String,
    /// "file_based" or "declaration_only"
    pub plugin_type: String,
    /// Start marker like "<!-- OMC:START -->"
    pub claude_md_marker: Option<String>,
    /// Known hook/skill files
    pub known_files: Vec<String>,
    /// enabledPlugins key
    pub settings_key: Option<String>,
    /// Known environment variables
    pub env_vars: Vec<String>,
}

// ---------------------------------------------------------------------------
// Built-in signatures
// ---------------------------------------------------------------------------

/// Returns built-in plugin signatures for known plugins
pub fn default_signatures() -> Vec<PluginSignature> {
    vec![
        PluginSignature {
            id: "omc".to_string(),
            name: "oh-my-claudecode".to_string(),
            plugin_type: "file_based".to_string(),
            claude_md_marker: Some("<!-- OMC:START -->".to_string()),
            known_files: vec![
                "hooks/keyword-detector.mjs".to_string(),
                "hooks/persistent-mode.mjs".to_string(),
            ],
            settings_key: Some("oh-my-claudecode@omc".to_string()),
            env_vars: vec!["DISABLE_OMC".to_string(), "OMC_SKIP_HOOKS".to_string()],
        },
        PluginSignature {
            id: "context7".to_string(),
            name: "Context7".to_string(),
            plugin_type: "declaration_only".to_string(),
            claude_md_marker: None,
            known_files: vec![],
            settings_key: Some("context7@claude-plugins-official".to_string()),
            env_vars: vec![],
        },
        PluginSignature {
            id: "frontend-design".to_string(),
            name: "Frontend Design".to_string(),
            plugin_type: "declaration_only".to_string(),
            claude_md_marker: None,
            known_files: vec![],
            settings_key: Some("frontend-design@claude-code-plugins".to_string()),
            env_vars: vec![],
        },
    ]
}

// ---------------------------------------------------------------------------
// Main scan entry point
// ---------------------------------------------------------------------------

/// Scan the claude_dir for installed plugins.
///
/// Uses multiple detection sources in priority order:
/// 1. enabledPlugins from settings.json
/// 2. CLAUDE.md markers (reuses claude_md parser)
/// 3. Known fingerprints (built-in + user-provided signatures)
///
/// Results from all sources are merged: if the same plugin_id is found by
/// multiple sources, a single `DetectedPlugin` is returned with all sources
/// listed in `detection_sources`.
pub fn scan_plugins(claude_dir: &Path) -> Vec<DetectedPlugin> {
    let signatures = default_signatures();
    let mut plugins: HashMap<String, DetectedPlugin> = HashMap::new();

    // Source 1: enabledPlugins from settings.json
    detect_from_settings(claude_dir, &signatures, &mut plugins);

    // Source 2: CLAUDE.md markers
    detect_from_claude_md(claude_dir, &mut plugins);

    // Source 3: Known fingerprints
    detect_from_fingerprints(claude_dir, &signatures, &mut plugins);

    // Source 4: plugin.json from plugins/cache/
    detect_from_plugin_json(claude_dir, &signatures, &mut plugins);

    // Enrich file-based plugins with known_files from signatures only.
    // NOTE: We intentionally do NOT scan directory contents here.
    // Components (hooks, skills, commands, agents) are environment-level
    // resources — use ComponentManager for full directory listings.
    for plugin in plugins.values_mut() {
        if plugin.plugin_type == PluginType::FileBased {
            enrich_with_known_files(claude_dir, plugin, &signatures);
        }
    }

    let mut result: Vec<DetectedPlugin> = plugins.into_values().collect();
    result.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));
    result
}

// ---------------------------------------------------------------------------
// Source 1: settings.json enabledPlugins
// ---------------------------------------------------------------------------

fn detect_from_settings(
    claude_dir: &Path,
    signatures: &[PluginSignature],
    plugins: &mut HashMap<String, DetectedPlugin>,
) {
    let settings_path = claude_dir.join("settings.json");
    let content = match fs::read_to_string(&settings_path) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("Could not read settings.json at {:?}: {}", settings_path, e);
            return;
        }
    };

    let json: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("Could not parse settings.json: {}", e);
            return;
        }
    };

    let enabled = match json.get("enabledPlugins").and_then(|v| v.as_object()) {
        Some(obj) => obj,
        None => return,
    };

    for (key, value) in enabled {
        // key format: "plugin-name@org" or "oh-my-claudecode@omc"
        let is_enabled = value.as_bool().unwrap_or(false);
        if !is_enabled {
            continue;
        }

        // Try to match against a known signature
        let sig = signatures
            .iter()
            .find(|s| s.settings_key.as_deref() == Some(key));

        // Normalize plugin_id: use signature's canonical id when matched,
        // fall back to extracting from the settings key.
        let plugin_id = if let Some(s) = sig {
            s.id.clone()
        } else {
            extract_plugin_id_from_key(key)
        };

        let entry = plugins.entry(plugin_id.clone()).or_insert_with(|| {
            let (display_name, plugin_type) = if let Some(s) = sig {
                let pt =
                    PluginType::from_str(&s.plugin_type).unwrap_or(PluginType::DeclarationOnly);
                (s.name.clone(), pt)
            } else {
                (plugin_id.clone(), PluginType::DeclarationOnly)
            };
            DetectedPlugin {
                plugin_id: plugin_id.clone(),
                display_name,
                plugin_type,
                version: None,
                detection_sources: Vec::new(),
                claude_md_lines: 0,
                hooks: Vec::new(),
                skills: Vec::new(),
                commands: Vec::new(),
                agents: Vec::new(),
                settings_keys: Vec::new(),
            }
        });

        if !entry
            .detection_sources
            .contains(&DetectionSource::EnabledPlugins)
        {
            entry
                .detection_sources
                .push(DetectionSource::EnabledPlugins);
        }
        if !entry.settings_keys.contains(key) {
            entry.settings_keys.push(key.clone());
        }
    }
}

/// Extract the plugin id from an enabledPlugins key.
///
/// Format: "plugin-name@org" -> "plugin-name"
/// If there's no '@', the whole key is the id.
fn extract_plugin_id_from_key(key: &str) -> String {
    if let Some(pos) = key.find('@') {
        key[..pos].to_string()
    } else {
        key.to_string()
    }
}

// ---------------------------------------------------------------------------
// Source 2: CLAUDE.md markers
// ---------------------------------------------------------------------------

fn detect_from_claude_md(claude_dir: &Path, plugins: &mut HashMap<String, DetectedPlugin>) {
    let claude_md_path = claude_dir.join("CLAUDE.md");
    let content = match fs::read_to_string(&claude_md_path) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("Could not read CLAUDE.md at {:?}: {}", claude_md_path, e);
            return;
        }
    };

    let markers = claude_md::default_markers();
    let doc = claude_md::parse_content(&content, &markers);

    for (plugin_id, line_count) in doc.lines_by_plugin() {
        let entry = plugins
            .entry(plugin_id.clone())
            .or_insert_with(|| DetectedPlugin {
                plugin_id: plugin_id.clone(),
                display_name: plugin_id.clone(),
                plugin_type: PluginType::FileBased,
                version: None,
                detection_sources: Vec::new(),
                claude_md_lines: 0,
                hooks: Vec::new(),
                skills: Vec::new(),
                commands: Vec::new(),
                agents: Vec::new(),
                settings_keys: Vec::new(),
            });

        entry.claude_md_lines = line_count;
        if !entry
            .detection_sources
            .contains(&DetectionSource::ClaudeMdMarkers)
        {
            entry
                .detection_sources
                .push(DetectionSource::ClaudeMdMarkers);
        }
    }

    // Try to extract version from OMC content (<!-- OMC:VERSION:X.Y.Z -->)
    if let Some(plugin) = plugins.get_mut("omc") {
        if let Some(omc_content) = doc.plugin_content("omc") {
            if let Some(version) = extract_omc_version(&omc_content) {
                plugin.version = Some(version);
            }
        }
    }
}

/// Extract version from OMC marker: <!-- OMC:VERSION:4.2.7 -->
fn extract_omc_version(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("<!-- OMC:VERSION:") {
            if let Some(version) = rest.strip_suffix(" -->") {
                return Some(version.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Source 3: Known fingerprints
// ---------------------------------------------------------------------------

fn detect_from_fingerprints(
    claude_dir: &Path,
    signatures: &[PluginSignature],
    plugins: &mut HashMap<String, DetectedPlugin>,
) {
    for sig in signatures {
        // Check if any known files exist
        let mut found_files = false;
        for known_file in &sig.known_files {
            if claude_dir.join(known_file).exists() {
                found_files = true;
                break;
            }
        }

        if !found_files {
            continue;
        }

        let plugin_type = PluginType::from_str(&sig.plugin_type).unwrap_or(PluginType::FileBased);

        let entry = plugins
            .entry(sig.id.clone())
            .or_insert_with(|| DetectedPlugin {
                plugin_id: sig.id.clone(),
                display_name: sig.name.clone(),
                plugin_type,
                version: None,
                detection_sources: Vec::new(),
                claude_md_lines: 0,
                hooks: Vec::new(),
                skills: Vec::new(),
                commands: Vec::new(),
                agents: Vec::new(),
                settings_keys: Vec::new(),
            });

        if !entry
            .detection_sources
            .contains(&DetectionSource::Fingerprints)
        {
            entry.detection_sources.push(DetectionSource::Fingerprints);
        }

        // Update display name if we had a placeholder
        if entry.display_name == entry.plugin_id {
            entry.display_name = sig.name.clone();
        }
    }
}

// ---------------------------------------------------------------------------
// Source 4: plugin.json from plugins/cache/
// ---------------------------------------------------------------------------

/// Normalize a plugin name to its canonical plugin_id using known signatures.
///
/// If the name matches the prefix of a signature's `settings_key` (e.g.
/// "oh-my-claudecode" matches "oh-my-claudecode@omc"), use `sig.id` ("omc").
/// Otherwise return the name as-is.
fn normalize_plugin_id(name: &str, signatures: &[PluginSignature]) -> String {
    for sig in signatures {
        if let Some(ref sk) = sig.settings_key {
            if sk.starts_with(name) && sk[name.len()..].starts_with('@') {
                return sig.id.clone();
            }
        }
    }
    name.to_string()
}

/// Scan `~/.claude/plugins/cache/` for `.claude-plugin/plugin.json` files.
///
/// Directory structure:
/// ```text
/// plugins/cache/{org}/{plugin-name}/{version}/.claude-plugin/plugin.json
/// ```
///
/// Note: version directory name may be a commit hash (not semver).
/// The `version` field inside plugin.json is preferred when available.
/// Some plugin directories may lack `.claude-plugin/plugin.json` entirely.
fn detect_from_plugin_json(
    claude_dir: &Path,
    signatures: &[PluginSignature],
    plugins: &mut HashMap<String, DetectedPlugin>,
) {
    let cache_dir = claude_dir.join("plugins").join("cache");
    if !cache_dir.is_dir() {
        return;
    }

    // Iterate: org -> plugin_name -> version -> .claude-plugin/plugin.json
    let org_entries = match fs::read_dir(&cache_dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for org_entry in org_entries.flatten() {
        if !org_entry.path().is_dir() {
            continue;
        }

        let plugin_name_entries = match fs::read_dir(org_entry.path()) {
            Ok(e) => e,
            Err(_) => continue,
        };

        for plugin_name_entry in plugin_name_entries.flatten() {
            if !plugin_name_entry.path().is_dir() {
                continue;
            }

            let version_entries = match fs::read_dir(plugin_name_entry.path()) {
                Ok(e) => e,
                Err(_) => continue,
            };

            // Take the latest version directory (sorted alphabetically for determinism)
            let mut version_dirs: Vec<std::path::PathBuf> = Vec::new();
            for version_entry in version_entries.flatten() {
                if version_entry.path().is_dir() {
                    version_dirs.push(version_entry.path());
                }
            }
            version_dirs.sort();

            let version_dir = match version_dirs.last() {
                Some(d) => d,
                None => continue,
            };

            let plugin_json_path = version_dir.join(".claude-plugin").join("plugin.json");

            if !plugin_json_path.is_file() {
                continue;
            }

            let content = match fs::read_to_string(&plugin_json_path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            let json: serde_json::Value = match serde_json::from_str(&content) {
                Ok(v) => v,
                Err(_) => continue,
            };

            let name = match json.get("name").and_then(|v| v.as_str()) {
                Some(n) => n.to_string(),
                None => continue,
            };

            let version = json
                .get("version")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let _description = json
                .get("description")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            // Normalize plugin_id using signature table
            let plugin_id = normalize_plugin_id(&name, signatures);

            let entry = plugins
                .entry(plugin_id.clone())
                .or_insert_with(|| DetectedPlugin {
                    plugin_id: plugin_id.clone(),
                    display_name: name.clone(),
                    plugin_type: PluginType::FileBased,
                    version: None,
                    detection_sources: Vec::new(),
                    claude_md_lines: 0,
                    hooks: Vec::new(),
                    skills: Vec::new(),
                    commands: Vec::new(),
                    agents: Vec::new(),
                    settings_keys: Vec::new(),
                });

            if !entry
                .detection_sources
                .contains(&DetectionSource::PluginJson)
            {
                entry.detection_sources.push(DetectionSource::PluginJson);
            }

            // Update version if found in plugin.json and not yet set
            if entry.version.is_none() {
                if let Some(ref v) = version {
                    entry.version = Some(v.clone());
                }
            }

            // Update display name if it was a placeholder
            if entry.display_name == entry.plugin_id {
                entry.display_name = name;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Directory enrichment
// ---------------------------------------------------------------------------

/// Populate hooks, skills, commands, and agents lists using only signature-matched known_files.
///
/// Unlike the previous `enrich_with_directory_contents` which assigned ALL directory
/// contents to EVERY file-based plugin, this function only attributes files that are
/// explicitly listed in the plugin's signature `known_files` and verified to exist on disk.
///
/// Components (hooks, skills, commands, agents) are environment-level shared namespaces.
/// Use `ComponentManager::list_components()` for full directory listings.
fn enrich_with_known_files(
    claude_dir: &Path,
    plugin: &mut DetectedPlugin,
    signatures: &[PluginSignature],
) {
    let sig = match signatures.iter().find(|s| s.id == plugin.plugin_id) {
        Some(s) => s,
        None => return, // No signature → no known_files to attribute
    };

    for known_file in &sig.known_files {
        if !claude_dir.join(known_file).exists() {
            continue;
        }
        // Categorize by prefix: "hooks/...", "skills/...", "commands/...", "agents/..."
        if let Some(name) = known_file.strip_prefix("hooks/") {
            plugin.hooks.push(name.to_string());
        } else if let Some(name) = known_file.strip_prefix("skills/") {
            plugin.skills.push(name.to_string());
        } else if let Some(name) = known_file.strip_prefix("commands/") {
            plugin.commands.push(name.to_string());
        } else if let Some(name) = known_file.strip_prefix("agents/") {
            plugin.agents.push(name.to_string());
        }
    }
}

/// List file names in a directory (non-recursive, used by tests)
#[cfg(test)]
fn list_files_in_dir(dir: &Path) -> Vec<String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                files.push(name.to_string());
            }
        }
    }
    files.sort();
    files
}

/// List subdirectory names in a directory (non-recursive, used by tests)
#[cfg(test)]
fn list_subdirs(dir: &Path) -> Vec<String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                dirs.push(name.to_string());
            }
        }
    }
    dirs.sort();
    dirs
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_default_signatures_exist() {
        let sigs = default_signatures();
        assert!(sigs.len() >= 3, "Expected at least 3 default signatures");

        let ids: Vec<&str> = sigs.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"omc"), "Missing omc signature");
        assert!(ids.contains(&"context7"), "Missing context7 signature");
        assert!(
            ids.contains(&"frontend-design"),
            "Missing frontend-design signature"
        );

        // Verify omc signature details
        let omc = sigs.iter().find(|s| s.id == "omc").unwrap();
        assert_eq!(omc.plugin_type, "file_based");
        assert_eq!(omc.claude_md_marker, Some("<!-- OMC:START -->".to_string()));
        assert!(!omc.known_files.is_empty());
        assert_eq!(omc.settings_key, Some("oh-my-claudecode@omc".to_string()));

        // Verify declaration-only plugins
        let ctx7 = sigs.iter().find(|s| s.id == "context7").unwrap();
        assert_eq!(ctx7.plugin_type, "declaration_only");
        assert!(ctx7.known_files.is_empty());
    }

    #[test]
    fn test_extract_plugin_id_from_key() {
        assert_eq!(
            extract_plugin_id_from_key("oh-my-claudecode@omc"),
            "oh-my-claudecode"
        );
        assert_eq!(
            extract_plugin_id_from_key("context7@claude-plugins-official"),
            "context7"
        );
        assert_eq!(extract_plugin_id_from_key("bare-plugin"), "bare-plugin");
        assert_eq!(extract_plugin_id_from_key("a@b@c"), "a"); // first @ wins
    }

    #[test]
    fn test_detect_from_settings() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        let settings = serde_json::json!({
            "enabledPlugins": {
                "oh-my-claudecode@omc": true,
                "context7@claude-plugins-official": true,
                "disabled-plugin@org": false
            }
        });
        fs::write(
            claude_dir.join("settings.json"),
            serde_json::to_string_pretty(&settings).unwrap(),
        )
        .unwrap();

        let sigs = default_signatures();
        let mut plugins = HashMap::new();
        detect_from_settings(claude_dir, &sigs, &mut plugins);

        // Two enabled plugins detected
        assert_eq!(plugins.len(), 2);
        assert!(plugins.contains_key("omc"));
        assert!(plugins.contains_key("context7"));

        // Disabled plugin should not appear
        assert!(!plugins.contains_key("disabled-plugin"));

        // Verify detection source — "oh-my-claudecode@omc" normalizes to "omc"
        let omc = &plugins["omc"];
        assert!(omc
            .detection_sources
            .contains(&DetectionSource::EnabledPlugins));
        assert!(omc
            .settings_keys
            .contains(&"oh-my-claudecode@omc".to_string()));

        // Verify display name from signature
        let ctx7 = &plugins["context7"];
        assert_eq!(ctx7.display_name, "Context7");
        assert_eq!(ctx7.plugin_type, PluginType::DeclarationOnly);
    }

    #[test]
    fn test_detect_from_claude_md() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        let claude_md = r#"User content here
<!-- OMC:START -->
<!-- OMC:VERSION:4.2.7 -->
# oh-my-claudecode
Some plugin content
<!-- OMC:END -->
More user content
"#;
        fs::write(claude_dir.join("CLAUDE.md"), claude_md).unwrap();

        let mut plugins = HashMap::new();
        detect_from_claude_md(claude_dir, &mut plugins);

        assert_eq!(plugins.len(), 1);
        let omc = &plugins["omc"];
        assert!(omc
            .detection_sources
            .contains(&DetectionSource::ClaudeMdMarkers));
        assert!(omc.claude_md_lines > 0);
        assert_eq!(omc.version, Some("4.2.7".to_string()));
    }

    #[test]
    fn test_detect_from_fingerprints() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        // Create a known hook file to trigger fingerprint detection
        let hooks_dir = claude_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        fs::write(hooks_dir.join("keyword-detector.mjs"), "// hook").unwrap();

        let sigs = default_signatures();
        let mut plugins = HashMap::new();
        detect_from_fingerprints(claude_dir, &sigs, &mut plugins);

        assert_eq!(plugins.len(), 1);
        let omc = &plugins["omc"];
        assert!(omc
            .detection_sources
            .contains(&DetectionSource::Fingerprints));
        assert_eq!(omc.display_name, "oh-my-claudecode");
    }

    #[test]
    fn test_merge_detections() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        // Set up all three detection sources for omc
        let settings = serde_json::json!({
            "enabledPlugins": {
                "oh-my-claudecode@omc": true
            }
        });
        fs::write(
            claude_dir.join("settings.json"),
            serde_json::to_string_pretty(&settings).unwrap(),
        )
        .unwrap();

        let claude_md = r#"<!-- OMC:START -->
<!-- OMC:VERSION:4.2.7 -->
# oh-my-claudecode
Content
<!-- OMC:END -->
"#;
        fs::write(claude_dir.join("CLAUDE.md"), claude_md).unwrap();

        let hooks_dir = claude_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        fs::write(hooks_dir.join("keyword-detector.mjs"), "// hook").unwrap();
        fs::write(hooks_dir.join("persistent-mode.mjs"), "// hook").unwrap();

        let skills_dir = claude_dir.join("skills");
        fs::create_dir_all(skills_dir.join("autopilot")).unwrap();
        fs::create_dir_all(skills_dir.join("ralph")).unwrap();

        let commands_dir = claude_dir.join("commands");
        fs::create_dir_all(commands_dir.join("cancel")).unwrap();

        let agents_dir = claude_dir.join("agents");
        fs::create_dir_all(agents_dir.join("executor")).unwrap();

        // Run full scan
        let detected = scan_plugins(claude_dir);

        // omc should appear with merged sources
        let omc = detected.iter().find(|p| p.plugin_id == "omc");
        assert!(omc.is_some(), "omc should be detected");
        let omc = omc.unwrap();

        // After normalization fix, settings key "oh-my-claudecode@omc" maps to
        // plugin_id "omc", so all three detection sources merge into one entry.
        assert!(
            omc.detection_sources
                .contains(&DetectionSource::EnabledPlugins),
            "Should detect from settings.json"
        );
        assert!(
            omc.detection_sources
                .contains(&DetectionSource::ClaudeMdMarkers),
            "Should detect from CLAUDE.md"
        );
        assert!(
            omc.detection_sources
                .contains(&DetectionSource::Fingerprints),
            "Should detect from fingerprints"
        );
        assert_eq!(omc.version, Some("4.2.7".to_string()));
        assert!(omc.claude_md_lines > 0);

        // File-based enrichment — now only known_files from signatures
        assert_eq!(
            omc.hooks.len(),
            2,
            "Should find known hook files from signature"
        );
        assert!(omc.hooks.contains(&"keyword-detector.mjs".to_string()));
        assert!(omc.hooks.contains(&"persistent-mode.mjs".to_string()));
        // Skills/commands/agents are NOT in omc's known_files, so remain empty
        assert!(omc.skills.is_empty(), "No skills in omc known_files");
        assert!(omc.commands.is_empty(), "No commands in omc known_files");
        assert!(omc.agents.is_empty(), "No agents in omc known_files");

        // No separate "oh-my-claudecode" entry should exist — it merged into "omc"
        let omc_legacy = detected.iter().find(|p| p.plugin_id == "oh-my-claudecode");
        assert!(
            omc_legacy.is_none(),
            "oh-my-claudecode should not exist as separate entry after normalization"
        );
    }

    #[test]
    fn test_extract_omc_version() {
        assert_eq!(
            extract_omc_version("<!-- OMC:VERSION:4.2.7 -->"),
            Some("4.2.7".to_string())
        );
        assert_eq!(
            extract_omc_version("some text\n<!-- OMC:VERSION:1.0.0 -->\nmore text"),
            Some("1.0.0".to_string())
        );
        assert_eq!(extract_omc_version("no version here"), None);
    }

    #[test]
    fn test_scan_empty_dir() {
        let tmp = TempDir::new().unwrap();
        let detected = scan_plugins(tmp.path());
        assert!(detected.is_empty(), "Empty dir should yield no plugins");
    }

    #[test]
    fn test_list_files_in_dir() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("hooks");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.mjs"), "").unwrap();
        fs::write(dir.join("b.mjs"), "").unwrap();
        fs::create_dir_all(dir.join("subdir")).unwrap(); // should be excluded

        let files = list_files_in_dir(&dir);
        assert_eq!(files, vec!["a.mjs", "b.mjs"]);
    }

    #[test]
    fn test_list_subdirs() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("skills");
        fs::create_dir_all(dir.join("alpha")).unwrap();
        fs::create_dir_all(dir.join("beta")).unwrap();
        fs::write(dir.join("file.txt"), "").unwrap(); // should be excluded

        let dirs = list_subdirs(&dir);
        assert_eq!(dirs, vec!["alpha", "beta"]);
    }

    #[test]
    fn test_enrich_with_known_files_multi_plugin_mutual_exclusion() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        // Create hooks from multiple plugins
        let hooks_dir = claude_dir.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        fs::write(hooks_dir.join("keyword-detector.mjs"), "// omc hook").unwrap();
        fs::write(hooks_dir.join("persistent-mode.mjs"), "// omc hook").unwrap();
        fs::write(hooks_dir.join("other-hook.mjs"), "// other plugin hook").unwrap();

        // Create two file_based plugins with distinct known_files
        let signatures = vec![
            PluginSignature {
                id: "omc".to_string(),
                name: "oh-my-claudecode".to_string(),
                plugin_type: "file_based".to_string(),
                claude_md_marker: Some("<!-- OMC:START -->".to_string()),
                known_files: vec![
                    "hooks/keyword-detector.mjs".to_string(),
                    "hooks/persistent-mode.mjs".to_string(),
                ],
                settings_key: Some("oh-my-claudecode@omc".to_string()),
                env_vars: vec![],
            },
            PluginSignature {
                id: "other".to_string(),
                name: "other-plugin".to_string(),
                plugin_type: "file_based".to_string(),
                claude_md_marker: None,
                known_files: vec!["hooks/other-hook.mjs".to_string()],
                settings_key: Some("other-plugin@org".to_string()),
                env_vars: vec![],
            },
        ];

        let mut omc_plugin = DetectedPlugin {
            plugin_id: "omc".to_string(),
            display_name: "oh-my-claudecode".to_string(),
            plugin_type: PluginType::FileBased,
            version: None,
            detection_sources: vec![],
            claude_md_lines: 0,
            hooks: Vec::new(),
            skills: Vec::new(),
            commands: Vec::new(),
            agents: Vec::new(),
            settings_keys: Vec::new(),
        };

        let mut other_plugin = DetectedPlugin {
            plugin_id: "other".to_string(),
            display_name: "other-plugin".to_string(),
            plugin_type: PluginType::FileBased,
            version: None,
            detection_sources: vec![],
            claude_md_lines: 0,
            hooks: Vec::new(),
            skills: Vec::new(),
            commands: Vec::new(),
            agents: Vec::new(),
            settings_keys: Vec::new(),
        };

        enrich_with_known_files(claude_dir, &mut omc_plugin, &signatures);
        enrich_with_known_files(claude_dir, &mut other_plugin, &signatures);

        // omc gets ONLY its known hooks, NOT other-hook.mjs
        assert_eq!(omc_plugin.hooks.len(), 2);
        assert!(omc_plugin
            .hooks
            .contains(&"keyword-detector.mjs".to_string()));
        assert!(omc_plugin
            .hooks
            .contains(&"persistent-mode.mjs".to_string()));
        assert!(!omc_plugin.hooks.contains(&"other-hook.mjs".to_string()));

        // other gets ONLY its known hook, NOT omc hooks
        assert_eq!(other_plugin.hooks.len(), 1);
        assert!(other_plugin.hooks.contains(&"other-hook.mjs".to_string()));
        assert!(!other_plugin
            .hooks
            .contains(&"keyword-detector.mjs".to_string()));
    }

    #[test]
    fn test_normalize_plugin_id() {
        let sigs = default_signatures();

        // "oh-my-claudecode" matches settings_key "oh-my-claudecode@omc" → "omc"
        assert_eq!(normalize_plugin_id("oh-my-claudecode", &sigs), "omc");

        // "context7" matches settings_key "context7@claude-plugins-official" → "context7"
        assert_eq!(normalize_plugin_id("context7", &sigs), "context7");

        // Unknown name falls through unchanged
        assert_eq!(
            normalize_plugin_id("some-unknown-plugin", &sigs),
            "some-unknown-plugin"
        );
    }

    #[test]
    fn test_detect_from_plugin_json() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path();

        // Set up plugins/cache/{org}/{name}/{version}/.claude-plugin/plugin.json
        let omc_plugin_dir = claude_dir
            .join("plugins")
            .join("cache")
            .join("omc")
            .join("oh-my-claudecode")
            .join("4.2.7")
            .join(".claude-plugin");
        fs::create_dir_all(&omc_plugin_dir).unwrap();
        fs::write(
            omc_plugin_dir.join("plugin.json"),
            r#"{"name": "oh-my-claudecode", "version": "4.2.7", "description": "Multi-agent orchestration"}"#,
        )
        .unwrap();

        let ctx7_plugin_dir = claude_dir
            .join("plugins")
            .join("cache")
            .join("claude-plugins-official")
            .join("context7")
            .join("abc123")
            .join(".claude-plugin");
        fs::create_dir_all(&ctx7_plugin_dir).unwrap();
        fs::write(
            ctx7_plugin_dir.join("plugin.json"),
            r#"{"name": "context7", "description": "Context7 MCP server"}"#,
        )
        .unwrap();

        let sigs = default_signatures();
        let mut plugins = HashMap::new();
        detect_from_plugin_json(claude_dir, &sigs, &mut plugins);

        // omc: name "oh-my-claudecode" normalizes to "omc"
        assert!(
            plugins.contains_key("omc"),
            "omc should be detected via plugin.json"
        );
        let omc = &plugins["omc"];
        assert!(omc.detection_sources.contains(&DetectionSource::PluginJson));
        assert_eq!(omc.version, Some("4.2.7".to_string()));

        // context7: name "context7" stays "context7"
        assert!(
            plugins.contains_key("context7"),
            "context7 should be detected via plugin.json"
        );
        let ctx7 = &plugins["context7"];
        assert!(ctx7
            .detection_sources
            .contains(&DetectionSource::PluginJson));
        assert_eq!(ctx7.version, None); // no version in plugin.json

        // No "oh-my-claudecode" key should exist
        assert!(!plugins.contains_key("oh-my-claudecode"));
    }
}
