pub mod advanced_commands;
pub mod component_commands;
pub mod env_commands;
pub mod mcp_commands;
pub mod md_commands;
pub mod plugin_commands;
pub mod project_commands;

use clap::{Parser, Subcommand};

/// ccenv — Claude Code Plugin Environment Manager
///
/// Manage isolated plugin environments for Claude Code.
/// Each environment maintains its own CLAUDE.md, hooks, skills, commands, and settings.
#[derive(Parser)]
#[command(name = "ccenv", version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize ccenv from current ~/.claude/ configuration
    Init,

    /// Create a new environment
    Create {
        /// Environment name
        name: String,

        /// Clone from an existing environment instead of default
        #[arg(long)]
        from: Option<String>,

        /// Create an empty environment (no files copied)
        #[arg(long, conflicts_with = "from")]
        empty: bool,

        /// Environment description
        #[arg(short, long)]
        description: Option<String>,
    },

    /// Switch to a different environment (safe atomic swap)
    Use {
        /// Target environment name
        name: String,
    },

    /// List all environments
    #[command(alias = "ls")]
    List,

    /// Show current active environment
    #[command(alias = "status")]
    Current,

    /// Delete an environment
    #[command(alias = "rm")]
    Delete {
        /// Environment name to delete
        name: String,

        /// Skip confirmation prompt
        #[arg(short, long)]
        force: bool,
    },

    /// Snapshot current ~/.claude/ managed files into active environment
    Snapshot,

    /// Rename an environment
    Rename {
        /// Current environment name
        old_name: String,
        /// New environment name
        new_name: String,
    },

    /// Clone an environment with optional selective copy
    Clone {
        /// Source environment name
        source: String,
        /// Target environment name
        target: String,
        /// Exclude resource types (comma-separated: hooks,skills,commands,agents,rules,hud,output-styles)
        #[arg(long)]
        exclude: Option<String>,
        /// Only include resource types (comma-separated)
        #[arg(long, conflicts_with = "exclude")]
        only: Option<String>,
        /// Strip specific plugin content (comma-separated plugin IDs)
        #[arg(long)]
        strip_plugin: Option<String>,
        /// Environment description
        #[arg(short, long)]
        description: Option<String>,
    },

    /// Compare two environments
    Diff {
        /// First environment name
        env1: String,
        /// Second environment name
        env2: String,
    },

    /// Health check for ccenv and environments
    Doctor,

    /// Export an environment as .tar.gz
    Export {
        /// Environment name to export
        name: String,
        /// Output file path (default: <name>.tar.gz)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Import an environment from .tar.gz
    Import {
        /// Path to the .tar.gz file
        file: String,
        /// Override environment name
        #[arg(long)]
        name: Option<String>,
    },

    /// Generate shell completions
    Completions {
        /// Shell type
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },

    /// Full backup of ~/.claude/ directory
    Backup {
        /// Output file path (default: claude-backup-<date>.tar.gz)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Restore ~/.claude/ from a backup
    Restore {
        /// Path to the backup .tar.gz file
        file: String,
    },

    /// Environment template commands
    #[command(subcommand)]
    Template(TemplateCommands),

    /// CLAUDE.md management commands
    #[command(subcommand)]
    Md(MdCommands),

    /// Plugin management commands
    #[command(subcommand)]
    Plugin(PluginCommands),

    /// Environment management subcommands (alternative namespace)
    #[command(subcommand)]
    Env(EnvCommands),

    /// Project-level .claude/ environment management
    #[command(subcommand)]
    Project(ProjectCommands),

    /// Component management commands (environment-level hooks, skills, commands, agents)
    #[command(subcommand)]
    Component(ComponentCommands),

    /// MCP server management
    #[command(subcommand)]
    Mcp(McpCommands),
}

/// CLAUDE.md subcommands
#[derive(Subcommand)]
pub enum MdCommands {
    /// Show CLAUDE.md structure (sections breakdown)
    Show,
    /// Show CLAUDE.md statistics (line counts, token estimates)
    Stats,
    /// Edit user content in CLAUDE.md (preserves plugin sections)
    EditUser {
        /// New user content inline (if omitted, opens $EDITOR)
        #[arg(long)]
        content: Option<String>,

        /// Read new user content from a file
        #[arg(long, conflicts_with = "content")]
        from_file: Option<String>,
    },
}

/// Plugin subcommands
#[derive(Subcommand)]
pub enum PluginCommands {
    /// Scan current ~/.claude/ and discover installed plugins
    Scan,
    /// List all plugins in the active environment
    #[command(alias = "ls")]
    List,
    /// Show detailed information about a specific plugin
    Info {
        /// Plugin ID (e.g., "omc", "context7")
        plugin_id: String,
    },
    /// Enable a plugin in settings.json
    Enable {
        /// Plugin ID to enable
        plugin_id: String,
    },
    /// Disable a plugin in settings.json
    Disable {
        /// Plugin ID to disable
        plugin_id: String,
    },
    /// Remove a plugin from environment tracking
    #[command(alias = "rm")]
    Remove {
        /// Plugin ID to remove
        plugin_id: String,
    },
    /// Sync live detection with database records
    Sync,
}

/// Template subcommands
#[derive(Subcommand)]
pub enum TemplateCommands {
    /// List available templates
    #[command(alias = "ls")]
    List,
    /// Apply a template to an environment
    Apply {
        /// Template name (minimal, developer, clean)
        template_name: String,
        /// Target environment name
        env_name: String,
    },
}

/// Project-level subcommands (targets .claude/ in current directory)
#[derive(Subcommand)]
pub enum ProjectCommands {
    /// Apply an environment to ./.claude/ in the current project
    Use {
        /// Environment name to apply
        name: String,
    },
    /// Snapshot ./.claude/ into the named environment
    Snapshot {
        /// Environment name to snapshot into
        name: String,
    },
    /// Show what's in ./.claude/ (project-level status)
    Status,
}

/// Component subcommands
#[derive(Subcommand)]
pub enum ComponentCommands {
    /// List all components in an environment
    #[command(alias = "ls")]
    List {
        /// Environment name (defaults to active environment)
        #[arg(short, long)]
        env: Option<String>,
    },
    /// Copy components between environments
    Copy {
        /// Source environment name
        from: String,
        /// Target environment name
        to: String,
        /// Components to copy (format: type/name, e.g., hooks/my-hook.mjs skills/my-skill)
        #[arg(required = true, num_args = 1..)]
        components: Vec<String>,
        /// Overwrite existing components in target
        #[arg(long)]
        overwrite: bool,
    },
    /// Enable a component
    Enable {
        /// Component path (format: type/name, e.g., hooks/keyword-detector.mjs)
        path: String,
    },
    /// Disable a component
    Disable {
        /// Component path (format: type/name, e.g., hooks/keyword-detector.mjs)
        path: String,
    },
}

/// Environment subcommands (accessible via `ccenv env <cmd>`)
#[derive(Subcommand)]
pub enum EnvCommands {
    /// Initialize ccenv
    Init,
    /// Create a new environment
    Create {
        name: String,
        #[arg(long)]
        from: Option<String>,
        #[arg(long, conflicts_with = "from")]
        empty: bool,
        #[arg(short, long)]
        description: Option<String>,
    },
    /// Switch environment
    Use { name: String },
    /// List all environments
    #[command(alias = "ls")]
    List,
    /// Show current environment
    #[command(alias = "status")]
    Current,
    /// Delete an environment
    #[command(alias = "rm")]
    Delete {
        name: String,
        #[arg(short, long)]
        force: bool,
    },
    /// Snapshot current state
    Snapshot,
}

/// MCP server subcommands
#[derive(Subcommand)]
pub enum McpCommands {
    /// List MCP servers in current environment
    #[command(alias = "ls")]
    List,
    /// Enable an MCP server
    Enable {
        /// MCP server name
        name: String,
    },
    /// Disable an MCP server
    Disable {
        /// MCP server name
        name: String,
    },
    /// Copy MCP servers between environments
    Copy {
        /// Server name(s) to copy (or use --all)
        names: Vec<String>,
        /// Copy all MCP servers
        #[arg(long)]
        all: bool,
        /// Source environment name
        #[arg(long)]
        from: String,
        /// Target environment name
        #[arg(long)]
        to: String,
        /// Overwrite existing servers in target
        #[arg(long)]
        overwrite: bool,
    },
}
