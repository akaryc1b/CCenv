// Doctor — health check for ccenv environments

use crate::core::component_manager::ComponentManager;
use crate::parsers::{claude_md, settings_json};
use crate::storage::database::Database;
use crate::storage::filesystem::file_checksum;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::Result;
use std::fs;

/// Health check result
#[derive(Debug)]
pub struct DoctorReport {
    pub checks: Vec<CheckResult>,
}

impl DoctorReport {
    pub fn passed(&self) -> usize {
        self.checks.iter().filter(|c| c.passed).count()
    }

    pub fn failed(&self) -> usize {
        self.checks.iter().filter(|c| !c.passed).count()
    }

    pub fn warnings(&self) -> usize {
        self.checks.iter().filter(|c| c.warning).count()
    }

    pub fn is_healthy(&self) -> bool {
        self.failed() == 0
    }
}

/// Individual check result
#[derive(Debug)]
pub struct CheckResult {
    pub name: String,
    pub passed: bool,
    pub warning: bool,
    pub message: String,
}

impl CheckResult {
    fn pass(name: &str, msg: &str) -> Self {
        Self {
            name: name.to_string(),
            passed: true,
            warning: false,
            message: msg.to_string(),
        }
    }

    fn fail(name: &str, msg: &str) -> Self {
        Self {
            name: name.to_string(),
            passed: false,
            warning: false,
            message: msg.to_string(),
        }
    }

    fn warn(name: &str, msg: &str) -> Self {
        Self {
            name: name.to_string(),
            passed: true,
            warning: true,
            message: msg.to_string(),
        }
    }
}

/// Run all health checks
pub fn run_doctor(paths: &CcenvPaths) -> Result<DoctorReport> {
    let mut checks = vec![
        // 1. Check ccenv initialization
        check_initialized(paths),
        // 2. Check database integrity
        check_database(paths),
        // 3. Check Claude directory exists
        check_claude_dir(paths),
        // 4. Check CLAUDE.md parseable
        check_claude_md(paths),
        // 5. Check settings.json parseable
        check_settings_json(paths),
        // 6. Check active environment exists on disk
        check_active_env_dir(paths),
    ];

    // 7. Check for drift between live and snapshot
    checks.extend(check_drift(paths));

    // 8. Check for orphan environment directories
    checks.push(check_orphan_dirs(paths));

    // 9. Check transaction state clean
    checks.push(check_no_pending_transaction(paths));

    // 10. Check for disabled components (informational)
    checks.push(check_disabled_components(paths));

    Ok(DoctorReport { checks })
}

fn check_initialized(paths: &CcenvPaths) -> CheckResult {
    if paths.is_initialized() {
        CheckResult::pass("ccenv-init", "ccenv is initialized")
    } else {
        CheckResult::fail("ccenv-init", "ccenv is not initialized. Run `ccenv init`")
    }
}

fn check_database(paths: &CcenvPaths) -> CheckResult {
    if !paths.is_initialized() {
        return CheckResult::fail("database", "Database not found");
    }

    match Database::open(paths) {
        Ok(db) => match db.list_environments() {
            Ok(envs) => CheckResult::pass(
                "database",
                &format!("Database OK ({} environments)", envs.len()),
            ),
            Err(e) => CheckResult::fail("database", &format!("Database query failed: {}", e)),
        },
        Err(e) => CheckResult::fail("database", &format!("Database open failed: {}", e)),
    }
}

fn check_claude_dir(paths: &CcenvPaths) -> CheckResult {
    if paths.claude_dir_exists() {
        CheckResult::pass("claude-dir", "~/.claude/ directory exists")
    } else {
        CheckResult::fail("claude-dir", "~/.claude/ directory not found")
    }
}

fn check_claude_md(paths: &CcenvPaths) -> CheckResult {
    let md_path = paths.claude_path("CLAUDE.md");
    if !md_path.exists() {
        return CheckResult::warn("claude-md", "No CLAUDE.md found (optional)");
    }

    match claude_md::parse(&md_path) {
        Ok(doc) => {
            let plugins = doc.lines_by_plugin();
            CheckResult::pass(
                "claude-md",
                &format!(
                    "CLAUDE.md parseable ({} lines, {} plugin(s))",
                    doc.total_lines(),
                    plugins.len()
                ),
            )
        }
        Err(e) => CheckResult::fail("claude-md", &format!("CLAUDE.md parse failed: {}", e)),
    }
}

fn check_settings_json(paths: &CcenvPaths) -> CheckResult {
    let settings_path = paths.claude_path("settings.json");
    if !settings_path.exists() {
        return CheckResult::warn("settings-json", "No settings.json found (optional)");
    }

    match settings_json::parse(&settings_path) {
        Ok(doc) => {
            let plugins: std::collections::HashMap<String, bool> = doc.enabled_plugins();
            CheckResult::pass(
                "settings-json",
                &format!(
                    "settings.json parseable ({} enabled plugins)",
                    plugins.len()
                ),
            )
        }
        Err(e) => CheckResult::fail(
            "settings-json",
            &format!("settings.json parse failed: {}", e),
        ),
    }
}

fn check_active_env_dir(paths: &CcenvPaths) -> CheckResult {
    if !paths.is_initialized() {
        return CheckResult::fail("active-env", "Not initialized");
    }

    let db = match Database::open(paths) {
        Ok(db) => db,
        Err(_) => return CheckResult::fail("active-env", "Cannot open database"),
    };

    match db.get_active_environment() {
        Ok(Some(env)) => {
            let env_dir = paths.env_dir(&env.name);
            if env_dir.exists() {
                CheckResult::pass(
                    "active-env",
                    &format!("Active environment '{}' directory exists", env.name),
                )
            } else {
                CheckResult::fail(
                    "active-env",
                    &format!(
                        "Active environment '{}' directory missing at {}",
                        env.name,
                        env_dir.display()
                    ),
                )
            }
        }
        Ok(None) => CheckResult::warn("active-env", "No active environment set"),
        Err(e) => CheckResult::fail("active-env", &format!("Cannot query active env: {}", e)),
    }
}

fn check_drift(paths: &CcenvPaths) -> Vec<CheckResult> {
    let mut results = Vec::new();

    if !paths.is_initialized() || !paths.claude_dir_exists() {
        return results;
    }

    let db = match Database::open(paths) {
        Ok(db) => db,
        Err(_) => return results,
    };

    let active = match db.get_active_environment() {
        Ok(Some(env)) => env,
        _ => return results,
    };

    let env_dir = paths.env_dir(&active.name);
    if !env_dir.exists() {
        return results;
    }

    // Check CLAUDE.md drift
    let live_md = paths.claude_path("CLAUDE.md");
    let snap_md = env_dir.join("CLAUDE.md");
    results.push(check_file_drift("CLAUDE.md", &live_md, &snap_md));

    // Check settings.json drift
    let live_settings = paths.claude_path("settings.json");
    let snap_settings = env_dir.join("settings.json");
    results.push(check_file_drift(
        "settings.json",
        &live_settings,
        &snap_settings,
    ));

    results
}

fn check_file_drift(
    name: &str,
    live_path: &std::path::Path,
    snap_path: &std::path::Path,
) -> CheckResult {
    let live_exists = live_path.exists();
    let snap_exists = snap_path.exists();

    match (live_exists, snap_exists) {
        (false, false) => CheckResult::pass(
            &format!("drift-{}", name),
            &format!("{} not present in either location", name),
        ),
        (true, false) => CheckResult::warn(
            &format!("drift-{}", name),
            &format!("{} exists live but not in snapshot", name),
        ),
        (false, true) => CheckResult::warn(
            &format!("drift-{}", name),
            &format!("{} exists in snapshot but not live", name),
        ),
        (true, true) => {
            let live_hash = file_checksum(live_path).unwrap_or_default();
            let snap_hash = file_checksum(snap_path).unwrap_or_default();

            if live_hash == snap_hash {
                CheckResult::pass(
                    &format!("drift-{}", name),
                    &format!("{} in sync with snapshot", name),
                )
            } else {
                CheckResult::warn(
                    &format!("drift-{}", name),
                    &format!(
                        "{} has drifted from snapshot. Run `ccenv snapshot` to sync",
                        name
                    ),
                )
            }
        }
    }
}

fn check_orphan_dirs(paths: &CcenvPaths) -> CheckResult {
    let envs_dir = paths.envs_dir();
    if !envs_dir.exists() {
        return CheckResult::pass("orphan-dirs", "No envs directory");
    }

    let db = match Database::open(paths) {
        Ok(db) => db,
        Err(_) => return CheckResult::fail("orphan-dirs", "Cannot open database"),
    };

    let db_envs: Vec<String> = match db.list_environments() {
        Ok(envs) => envs.into_iter().map(|e| e.name).collect(),
        Err(_) => return CheckResult::fail("orphan-dirs", "Cannot list environments"),
    };

    let mut orphans = Vec::new();
    if let Ok(entries) = fs::read_dir(&envs_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !db_envs.contains(&name) {
                    orphans.push(name);
                }
            }
        }
    }

    if orphans.is_empty() {
        CheckResult::pass("orphan-dirs", "No orphan environment directories")
    } else {
        CheckResult::warn(
            "orphan-dirs",
            &format!("Orphan directories found: {}", orphans.join(", ")),
        )
    }
}

fn check_no_pending_transaction(paths: &CcenvPaths) -> CheckResult {
    if paths.transaction_log().exists() {
        CheckResult::warn(
            "transaction",
            "Pending transaction detected. Run `ccenv use` to trigger recovery",
        )
    } else {
        CheckResult::pass("transaction", "No pending transactions")
    }
}

fn check_disabled_components(paths: &CcenvPaths) -> CheckResult {
    if !paths.is_initialized() || !paths.claude_dir_exists() {
        return CheckResult::pass("disabled-components", "Not initialized, skipping");
    }

    let db = match Database::open(paths) {
        Ok(db) => db,
        Err(_) => {
            return CheckResult::pass("disabled-components", "Cannot open database, skipping")
        }
    };

    let active = match db.get_active_environment() {
        Ok(Some(env)) => env.name,
        _ => return CheckResult::pass("disabled-components", "No active environment"),
    };

    let mgr = ComponentManager::new(paths.clone());
    let components = match mgr.list_components(&active) {
        Ok(c) => c,
        Err(_) => return CheckResult::pass("disabled-components", "Cannot list components"),
    };

    let disabled_count = components
        .hooks
        .iter()
        .chain(components.skills.iter())
        .chain(components.commands.iter())
        .chain(components.agents.iter())
        .filter(|c| c.is_disabled)
        .count();

    if disabled_count == 0 {
        CheckResult::pass("disabled-components", "No disabled components")
    } else {
        CheckResult::warn(
            "disabled-components",
            &format!(
                "{} component(s) are disabled in active environment '{}'",
                disabled_count, active
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::env_manager::EnvManager;
    use tempfile::TempDir;

    fn setup() -> (TempDir, CcenvPaths) {
        let tmp = TempDir::new().unwrap();
        let base = tmp.path().join("ccenv");
        let claude = tmp.path().join("claude");
        fs::create_dir_all(&claude).unwrap();
        fs::write(claude.join("CLAUDE.md"), "# Test").unwrap();
        fs::write(claude.join("settings.json"), "{}").unwrap();
        (tmp, CcenvPaths::with_dirs(base, claude))
    }

    #[test]
    fn test_doctor_uninitialized() {
        let (_tmp, paths) = setup();
        let report = run_doctor(&paths).unwrap();
        assert!(!report.is_healthy()); // not initialized = failures
    }

    #[test]
    fn test_doctor_healthy() {
        let (_tmp, paths) = setup();
        let mgr = EnvManager::new(paths.clone());
        mgr.init().unwrap();

        let report = run_doctor(&paths).unwrap();
        assert_eq!(
            report.failed(),
            0,
            "Failures: {:?}",
            report
                .checks
                .iter()
                .filter(|c| !c.passed)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_doctor_detects_drift() {
        let (_tmp, paths) = setup();
        let mgr = EnvManager::new(paths.clone());
        mgr.init().unwrap();

        // Modify live CLAUDE.md to create drift
        fs::write(paths.claude_path("CLAUDE.md"), "# Modified").unwrap();

        let report = run_doctor(&paths).unwrap();
        let drift = report
            .checks
            .iter()
            .find(|c| c.name == "drift-CLAUDE.md")
            .unwrap();
        assert!(drift.warning, "Should detect CLAUDE.md drift");
    }
}
