// Project-level CLI command handlers — targets .claude/ in current directory

use crate::display;
use ccenv_core::storage::filesystem::{restore_managed_files, snapshot_managed_files};
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::{CcenvError, Result};
use colored::Colorize;
use std::env;
use std::path::PathBuf;

/// Resolve project-level CcenvPaths (global ~/.ccenv/ + CWD/.claude/)
fn project_paths() -> Result<(CcenvPaths, PathBuf)> {
    let cwd = env::current_dir()
        .map_err(|e| CcenvError::Config(format!("Failed to get current directory: {}", e)))?;
    Ok((CcenvPaths::for_project(cwd.clone()), cwd))
}

/// Apply an environment to ./.claude/ in the current project
pub fn use_env(name: &str) -> Result<()> {
    let (paths, cwd) = project_paths()?;

    // Verify ccenv is initialized
    if !paths.is_initialized() {
        return Err(CcenvError::DatabaseNotInitialized);
    }

    // Verify environment exists
    let env_dir = paths.env_dir(name);
    if !env_dir.exists() {
        return Err(CcenvError::EnvironmentNotFound(name.to_string()));
    }

    // Create .claude/ if it doesn't exist
    let project_claude = cwd.join(".claude");
    std::fs::create_dir_all(&project_claude)?;

    // Restore environment files to ./.claude/
    restore_managed_files(&env_dir, &project_claude)?;

    display::print_success(&format!(
        "Applied environment '{}' to {}",
        name,
        project_claude.display()
    ));
    display::print_info("Restart your Claude Code session to apply the new configuration.");

    Ok(())
}

/// Snapshot ./.claude/ into the named environment
pub fn snapshot(name: &str) -> Result<()> {
    let (paths, cwd) = project_paths()?;

    // Verify ccenv is initialized
    if !paths.is_initialized() {
        return Err(CcenvError::DatabaseNotInitialized);
    }

    let project_claude = cwd.join(".claude");
    if !project_claude.exists() {
        return Err(CcenvError::Config(
            "No .claude/ directory found in current project".to_string(),
        ));
    }

    // Verify target environment exists
    let env_dir = paths.env_dir(name);
    if !env_dir.exists() {
        return Err(CcenvError::EnvironmentNotFound(name.to_string()));
    }

    let result = snapshot_managed_files(&project_claude, &env_dir)?;

    display::print_success(&format!(
        "Snapshotted ./.claude/ → environment '{}' ({} files, {} dirs)",
        name, result.files_copied, result.dirs_copied,
    ));

    Ok(())
}

/// Show project-level .claude/ status
pub fn status() -> Result<()> {
    let cwd = env::current_dir()
        .map_err(|e| CcenvError::Config(format!("Failed to get current directory: {}", e)))?;

    let project_claude = cwd.join(".claude");

    println!("\n{}", "Project Environment Status".bold().underline());
    println!("  Project: {}", cwd.display());

    if !project_claude.exists() {
        println!(
            "  Status:  {}",
            "No .claude/ directory found".yellow()
        );
        println!(
            "\n  Use {} to apply an environment.",
            "ccenv project use <env>".cyan()
        );
    } else {
        println!("  Status:  {}", ".claude/ exists".green());

        // Check for key files
        let claude_md = project_claude.join("CLAUDE.md");
        let settings = project_claude.join("settings.json");

        println!("\n  {}", "Files:".bold());
        if claude_md.exists() {
            let lines = std::fs::read_to_string(&claude_md)
                .map(|c| c.lines().count())
                .unwrap_or(0);
            println!("    {} CLAUDE.md ({} lines)", "✓".green(), lines);
        } else {
            println!("    {} CLAUDE.md", "✗".dimmed());
        }

        if settings.exists() {
            let size = std::fs::metadata(&settings).map(|m| m.len()).unwrap_or(0);
            println!("    {} settings.json ({} bytes)", "✓".green(), size);
        } else {
            println!("    {} settings.json", "✗".dimmed());
        }

        // Check for directories
        for dir_name in &["hooks", "skills", "commands", "agents", "rules"] {
            let dir = project_claude.join(dir_name);
            if dir.exists() && dir.is_dir() {
                let count = std::fs::read_dir(&dir)
                    .map(|entries| entries.count())
                    .unwrap_or(0);
                println!("    {} {}/ ({} items)", "✓".green(), dir_name, count);
            }
        }
    }

    println!();
    Ok(())
}
