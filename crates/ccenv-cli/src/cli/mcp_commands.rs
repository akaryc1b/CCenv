// MCP server management CLI commands

use crate::display;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;
use ccenv_core::{CcenvError, Database, McpManager};

fn make_mcp_manager() -> McpManager {
    McpManager::new(CcenvPaths::default())
}

/// Get the current active environment name
fn get_current_env_name() -> Result<String> {
    let paths = CcenvPaths::default();
    if !paths.is_initialized() {
        return Err(CcenvError::DatabaseNotInitialized);
    }
    let db = Database::open(&paths)?;
    let envs = db.list_environments()?;
    envs.into_iter()
        .find(|e| e.is_active)
        .map(|e| e.name)
        .ok_or(CcenvError::NoActiveEnvironment)
}

/// List MCP servers in current environment
pub fn list() -> Result<()> {
    let mgr = make_mcp_manager();
    let current = get_current_env_name()?;
    let servers = mgr.list_mcp_servers(&current)?;

    if servers.is_empty() {
        display::print_info("No MCP servers configured.");
        return Ok(());
    }

    // Display servers with status
    for server in &servers {
        let status = if server.is_disabled {
            "disabled"
        } else {
            "enabled"
        };
        let type_info = &server.server_type;
        let detail = server
            .command
            .as_deref()
            .or(server.url.as_deref())
            .unwrap_or("(no command/url)");
        println!(
            "  {} [{}] ({}) - {}",
            server.name, type_info, status, detail
        );
    }

    println!("\n  {} MCP server(s) total", servers.len());
    Ok(())
}

/// Enable an MCP server
pub fn enable(name: &str) -> Result<()> {
    let mgr = make_mcp_manager();
    let current = get_current_env_name()?;
    mgr.toggle_mcp_server(&current, name, true)?;
    display::print_success(&format!("Enabled MCP server: {}", name));
    Ok(())
}

/// Disable an MCP server
pub fn disable(name: &str) -> Result<()> {
    let mgr = make_mcp_manager();
    let current = get_current_env_name()?;
    mgr.toggle_mcp_server(&current, name, false)?;
    display::print_success(&format!("Disabled MCP server: {}", name));
    Ok(())
}

/// Copy MCP servers between environments
pub fn copy(names: &[String], all: bool, from: &str, to: &str, overwrite: bool) -> Result<()> {
    let mgr = make_mcp_manager();

    let server_names: Vec<String> = if all {
        let servers = mgr.list_mcp_servers(from)?;
        if servers.is_empty() {
            display::print_info(&format!(
                "No MCP servers found in environment '{}'.",
                from
            ));
            return Ok(());
        }
        servers.into_iter().map(|s| s.name).collect()
    } else {
        if names.is_empty() {
            return Err(CcenvError::Config(
                "No server names specified. Use --all or provide server names.".to_string(),
            ));
        }
        names.to_vec()
    };

    let result = mgr.copy_mcp_servers(from, to, &server_names, overwrite)?;

    if !result.copied.is_empty() {
        display::print_success(&format!(
            "Copied {} MCP server(s) from '{}' to '{}':",
            result.copied.len(),
            from,
            to
        ));
        for name in &result.copied {
            println!("  + {}", name);
        }
    }

    if !result.skipped.is_empty() {
        display::print_info(&format!(
            "Skipped {} server(s) (already exist, use --overwrite):",
            result.skipped.len()
        ));
        for name in &result.skipped {
            println!("  ~ {}", name);
        }
    }

    if !result.failed.is_empty() {
        for (name, reason) in &result.failed {
            println!("  ! {} — {}", name, reason);
        }
    }

    Ok(())
}
