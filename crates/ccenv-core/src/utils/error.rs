// Error types for ccenv operations

use std::path::PathBuf;
use thiserror::Error;

/// Unified result type for ccenv operations
pub type Result<T> = std::result::Result<T, CcenvError>;

#[derive(Error, Debug)]
pub enum CcenvError {
    // --- Database errors ---
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Database not initialized. Run `ccenv init` first.")]
    DatabaseNotInitialized,

    // --- IO errors ---
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Failed to operate on path: {path}: {reason}")]
    PathError { path: PathBuf, reason: String },

    // --- Lock errors ---
    #[error("Another ccenv operation is in progress. If this is incorrect, remove {lock_path}")]
    ConcurrentOperation { lock_path: PathBuf },

    // --- Environment errors ---
    #[error("Environment not found: {0}")]
    EnvironmentNotFound(String),

    #[error("Environment already exists: {0}")]
    EnvironmentAlreadyExists(String),

    #[error("Cannot delete the active environment: {0}. Switch to another environment first.")]
    ActiveEnvironmentDeletion(String),

    #[error("Invalid environment name: {name}. {reason}")]
    InvalidEnvironmentName { name: String, reason: String },

    #[error("No active environment. Run `ccenv init` to initialize.")]
    NoActiveEnvironment,

    // --- Transaction errors ---
    #[error("Transaction error during phase '{phase}': {reason}")]
    Transaction { phase: String, reason: String },

    #[error(
        "Incomplete transaction detected from previous operation. Run `ccenv doctor` to recover."
    )]
    IncompleteTransaction,

    // --- Snapshot errors ---
    #[error("Snapshot error: {0}")]
    Snapshot(String),

    #[error("Claude Code directory not found at {0}")]
    ClaudeDirNotFound(PathBuf),

    // --- Config errors ---
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Failed to parse JSON: {0}")]
    JsonParse(#[from] serde_json::Error),

    #[error("Failed to parse TOML: {0}")]
    TomlParse(#[from] toml::de::Error),

    // --- Plugin errors ---
    #[error("Plugin not found: {0}")]
    PluginNotFound(String),

    #[error("Plugin already installed in this environment: {0}")]
    PluginAlreadyInstalled(String),

    // --- Template errors ---
    #[error("Template not found: {0}")]
    TemplateNotFound(String),

    #[error("Template already exists: {0}")]
    TemplateAlreadyExists(String),

    #[error("Invalid template name: {name}. {reason}")]
    InvalidTemplateName { name: String, reason: String },

    #[error("Cannot modify builtin template: {0}")]
    BuiltinTemplateModification(String),

    // --- Component errors ---
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}
