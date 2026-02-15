// Environment CLI command handlers

use crate::display;
use ccenv_core::core::env_manager::EnvManager;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;

fn make_manager() -> EnvManager {
    EnvManager::new(CcenvPaths::default())
}

/// Initialize ccenv
pub fn init() -> Result<()> {
    let mgr = make_manager();
    let env = mgr.init()?;
    display::print_success(&format!(
        "Initialized ccenv with default environment '{}'\n\
         Managed files snapshotted from ~/.claude/",
        env.name
    ));
    Ok(())
}

/// Create a new environment
pub fn create(
    name: &str,
    from: Option<&str>,
    empty: bool,
    description: Option<&str>,
) -> Result<()> {
    let mgr = make_manager();
    let env = mgr.create(name, from, empty, description)?;

    let source = if empty {
        "empty".to_string()
    } else if let Some(parent) = &env.parent_env {
        format!("cloned from '{}'", parent)
    } else {
        "from default".to_string()
    };

    display::print_success(&format!(
        "Created environment '{}' ({})",
        env.name, source
    ));
    Ok(())
}

/// Switch to a different environment
pub fn use_env(name: &str) -> Result<()> {
    let mgr = make_manager();
    let result = mgr.use_env(name)?;

    if result.was_noop {
        display::print_info(&format!("Already on environment '{}'", name));
    } else {
        display::print_success(&format!(
            "Switched from '{}' to '{}'",
            result.from_env, result.to_env
        ));
        display::print_info("Restart your Claude Code session to apply the new configuration.");
    }

    Ok(())
}

/// List all environments
pub fn list() -> Result<()> {
    let mgr = make_manager();
    let envs = mgr.list()?;

    if envs.is_empty() {
        display::print_info("No environments found. Run `ccenv init` to get started.");
        return Ok(());
    }

    display::print_env_list(&envs);
    Ok(())
}

/// Show current active environment
pub fn current() -> Result<()> {
    let mgr = make_manager();
    let env = mgr.current()?;
    display::print_env_detail(&env);
    Ok(())
}

/// Delete an environment
pub fn delete(name: &str, _force: bool) -> Result<()> {
    let mgr = make_manager();
    mgr.delete(name)?;
    display::print_success(&format!("Deleted environment '{}'", name));
    Ok(())
}

/// Snapshot current ~/.claude/ to active environment
pub fn snapshot() -> Result<()> {
    let mgr = make_manager();
    let env = mgr.snapshot()?;
    display::print_success(&format!(
        "Snapshotted current ~/.claude/ managed files to environment '{}'",
        env.name
    ));
    Ok(())
}
