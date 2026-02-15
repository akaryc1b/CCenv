// Plugin CLI command handlers

use crate::display;
use ccenv_core::core::plugin_manager::PluginManager;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;
use colored::Colorize;

fn make_manager() -> PluginManager {
    PluginManager::new(CcenvPaths::default())
}

/// Scan current ~/.claude/ and register detected plugins
pub fn scan() -> Result<()> {
    let mgr = make_manager();
    let result = mgr.scan()?;

    display::print_success(&format!(
        "Scanned environment '{}': {} plugin(s) found ({} added, {} updated)",
        result.env_name, result.plugins_found, result.plugins_added, result.plugins_updated,
    ));
    Ok(())
}

/// List all plugins in the active environment
pub fn list() -> Result<()> {
    let mgr = make_manager();
    let plugins = mgr.list()?;

    if plugins.is_empty() {
        display::print_info("No plugins registered. Run `ccenv plugin scan` to discover plugins.");
        return Ok(());
    }

    display::print_plugin_list(&plugins);
    Ok(())
}

/// Show detailed plugin information
pub fn info(plugin_id: &str) -> Result<()> {
    let mgr = make_manager();
    let info = mgr.info(plugin_id)?;

    display::print_plugin_info(&info);
    Ok(())
}

/// Enable a plugin in settings.json
pub fn enable(plugin_id: &str) -> Result<()> {
    let mgr = make_manager();
    mgr.enable(plugin_id)?;

    display::print_success(&format!("Enabled plugin '{}'", plugin_id));
    display::print_info("Restart your Claude Code session to apply changes.");
    Ok(())
}

/// Disable a plugin in settings.json
pub fn disable(plugin_id: &str) -> Result<()> {
    let mgr = make_manager();
    mgr.disable(plugin_id)?;

    display::print_success(&format!("Disabled plugin '{}'", plugin_id));
    display::print_info("Restart your Claude Code session to apply changes.");
    Ok(())
}

/// Remove a plugin from the active environment's tracking
pub fn remove(plugin_id: &str) -> Result<()> {
    let mgr = make_manager();
    mgr.remove(plugin_id)?;

    display::print_success(&format!(
        "Removed plugin '{}' from environment tracking",
        plugin_id
    ));
    Ok(())
}

/// Sync: reconcile live detection with DB records
pub fn sync() -> Result<()> {
    let mgr = make_manager();
    let result = mgr.sync()?;

    println!("\n{}", "Plugin Sync Results".bold().underline());
    println!("  Environment: {}", result.env_name.green().bold());
    println!();

    if !result.added.is_empty() {
        println!("  {} Added:", "+".green().bold());
        for id in &result.added {
            println!("    {} {}", "+".green(), id);
        }
    }

    if !result.removed.is_empty() {
        println!("  {} Removed:", "-".red().bold());
        for id in &result.removed {
            println!("    {} {}", "-".red(), id);
        }
    }

    if !result.updated.is_empty() {
        println!("  {} Updated:", "~".yellow().bold());
        for id in &result.updated {
            println!("    {} {}", "~".yellow(), id);
        }
    }

    if result.added.is_empty() && result.removed.is_empty() && result.updated.is_empty() {
        display::print_info("No changes detected.");
    } else {
        println!();
        display::print_success(&format!(
            "Sync complete: {} added, {} removed, {} updated",
            result.added.len(),
            result.removed.len(),
            result.updated.len(),
        ));
    }

    Ok(())
}
