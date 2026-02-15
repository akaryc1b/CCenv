// Plugin model

use serde::{Deserialize, Serialize};

/// Plugin type classification
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginType {
    /// File-level plugin with hooks/skills/CLAUDE.md injection (e.g., OMC, ensoai)
    FileBased,
    /// Declaration-only plugin, just an on/off in enabledPlugins (e.g., context7)
    DeclarationOnly,
}

impl PluginType {
    pub fn as_str(&self) -> &str {
        match self {
            PluginType::FileBased => "file_based",
            PluginType::DeclarationOnly => "declaration_only",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "file_based" => Some(PluginType::FileBased),
            "declaration_only" => Some(PluginType::DeclarationOnly),
            _ => None,
        }
    }
}

/// Hook registration mode
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HookRegistration {
    /// Registered in settings.json hooks field (e.g., ensoai)
    SettingsRegistered {
        event: String,
        hooks: Vec<serde_json::Value>,
    },
    /// File-based hooks in ~/.claude/hooks/, auto-discovered by plugin system (e.g., OMC)
    FileBased {
        files: Vec<String>,
        lib_dir: Option<String>,
    },
}

/// Plugin status
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginStatus {
    Enabled,
    Disabled,
}

impl PluginStatus {
    pub fn as_str(&self) -> &str {
        match self {
            PluginStatus::Enabled => "enabled",
            PluginStatus::Disabled => "disabled",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s {
            "disabled" => PluginStatus::Disabled,
            _ => PluginStatus::Enabled,
        }
    }
}

/// Resource type for selective cloning
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    Plugins,
}

/// Clone filter for selective environment cloning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CloneFilter {
    /// Full copy
    Full,
    /// Exclude specified resource types
    Exclude(Vec<ResourceType>),
    /// Only keep specified resource types
    Only(Vec<ResourceType>),
    /// Strip specific plugin injections but keep user files
    StripPlugin(Vec<String>),
    /// Interactive per-item selection
    Interactive,
}

/// File source tracking
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FileSource {
    User,
    Plugin(String),
    CcSwitch,
}

impl FileSource {
    pub fn as_str(&self) -> &str {
        match self {
            FileSource::User => "user",
            FileSource::Plugin(_) => "plugin",
            FileSource::CcSwitch => "cc-switch",
        }
    }
}
