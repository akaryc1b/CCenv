// Component management CLI commands

use crate::display;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;
use ccenv_core::{CcenvError, ComponentManager, Database};

fn make_manager() -> ComponentManager {
    ComponentManager::new(CcenvPaths::default())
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

/// List all components in an environment (defaults to active environment)
pub fn list(env_name: Option<&str>) -> Result<()> {
    let mgr = make_manager();

    let name = match env_name {
        Some(n) => n.to_string(),
        None => get_current_env_name()?,
    };

    let components = mgr.list_components(&name)?;
    display::print_component_list(&components);
    Ok(())
}

/// Copy components between environments
pub fn copy(from: &str, to: &str, components: &[String], overwrite: bool) -> Result<()> {
    let mgr = make_manager();

    // Parse "type/name" format
    let refs: Vec<(String, String)> = components
        .iter()
        .map(|c| {
            let parts: Vec<&str> = c.splitn(2, '/').collect();
            if parts.len() != 2 {
                Err(CcenvError::InvalidInput(format!(
                    "Invalid component format '{}'. Expected type/name (e.g., hooks/my-hook.mjs)",
                    c
                )))
            } else {
                Ok((parts[0].to_string(), parts[1].to_string()))
            }
        })
        .collect::<Result<Vec<_>>>()?;

    let result = mgr.copy_components(from, to, &refs, overwrite)?;
    display::print_copy_result(from, to, &result);
    Ok(())
}

/// Parse component path "type/name" into (type, name)
fn parse_component_path(path: &str) -> Result<(String, String)> {
    let parts: Vec<&str> = path.splitn(2, '/').collect();
    if parts.len() != 2 {
        return Err(CcenvError::Config(format!(
            "Invalid component path '{}'. Expected format: type/name (e.g., hooks/my-hook.mjs)",
            path
        )));
    }
    Ok((parts[0].to_string(), parts[1].to_string()))
}

/// Enable a component
pub fn enable_component(path: &str) -> Result<()> {
    let (comp_type, name) = parse_component_path(path)?;
    let mgr = make_manager();
    let current = get_current_env_name()?;
    mgr.set_component_enabled(&current, &comp_type, &name, true)?;
    display::print_success(&format!("Enabled component: {}", path));
    Ok(())
}

/// Disable a component
pub fn disable_component(path: &str) -> Result<()> {
    let (comp_type, name) = parse_component_path(path)?;
    let mgr = make_manager();
    let current = get_current_env_name()?;
    mgr.set_component_enabled(&current, &comp_type, &name, false)?;
    display::print_success(&format!("Disabled component: {}", path));
    Ok(())
}
