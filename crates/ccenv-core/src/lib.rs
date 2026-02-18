// ccenv-core: Core library for Claude Code Plugin Environment Manager
//
// Provides environment isolation, plugin management, and safe switching
// for Claude Code plugin ecosystems.

pub mod core;
pub mod models;
pub mod parsers;
pub mod storage;
pub mod utils;

pub use core::component_manager::ComponentManager;
pub use core::mcp_manager::{CopyMcpResult, McpManager, McpServerWithStatus};
pub use core::plugin_manager::PluginManager;
pub use core::transaction_engine::TransactionEngine;
pub use models::environment::Environment;
pub use models::environment::validate_template_name;
pub use models::managed_paths::{ManagedPath, EXCLUDED_PATHS, MANAGED_PATHS, PASSTHROUGH_PATHS};
pub use parsers::claude_md;
pub use storage::database::Database;
pub use storage::paths::CcenvPaths;
pub use utils::error::{CcenvError, Result};
pub use utils::lock::FileLock;
