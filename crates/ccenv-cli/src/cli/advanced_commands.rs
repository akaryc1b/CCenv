// Advanced CLI command handlers (M4+M5: rename, diff, doctor, clone, export/import, backup, restore, template)

use crate::display;
use ccenv_core::core::backup_engine;
use ccenv_core::core::clone_engine::{self, CloneFilter};
use ccenv_core::core::diff_engine::{self, FileDiff};
use ccenv_core::core::doctor;
use ccenv_core::core::env_manager::EnvManager;
use ccenv_core::core::export_engine;
use ccenv_core::core::template_engine;
use ccenv_core::storage::database::Database;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;
use colored::Colorize;

fn paths() -> CcenvPaths {
    CcenvPaths::default()
}

/// Rename an environment
pub fn rename(old_name: &str, new_name: &str) -> Result<()> {
    let mgr = EnvManager::new(paths());
    mgr.rename(old_name, new_name)?;
    display::print_success(&format!("Renamed '{}' → '{}'", old_name, new_name));
    Ok(())
}

/// Compare two environments
pub fn diff(env1: &str, env2: &str) -> Result<()> {
    let p = paths();
    let result = diff_engine::diff_environments(&p, env1, env2)?;

    println!(
        "\n{} {} vs {}",
        "Environment Diff:".bold().underline(),
        env1.green(),
        env2.cyan()
    );

    // CLAUDE.md diff
    if let Some(md) = &result.claude_md_diff {
        println!("\n  {}", "CLAUDE.md:".bold());
        let status = if md.user_content_changed {
            "changed".yellow()
        } else {
            "identical".green()
        };
        println!(
            "    User content: {} ({} vs {} lines)",
            status, md.user_lines_env1, md.user_lines_env2
        );

        for pd in &md.plugin_diffs {
            let l1 = pd
                .lines_env1
                .map(|l| l.to_string())
                .unwrap_or_else(|| "-".to_string());
            let l2 = pd
                .lines_env2
                .map(|l| l.to_string())
                .unwrap_or_else(|| "-".to_string());
            let mark = if pd.changed {
                "~".yellow()
            } else {
                "=".green()
            };
            println!(
                "    {} Plugin '{}': {} vs {} lines",
                mark, pd.plugin_id, l1, l2
            );
        }
    }

    // Settings diff
    if let Some(sd) = &result.settings_diff {
        let status = if sd.changed {
            "changed".yellow()
        } else {
            "identical".green()
        };
        println!(
            "\n  {} {} ({} vs {} bytes)",
            "settings.json:".bold(),
            status,
            sd.env1_size,
            sd.env2_size
        );
    }

    // File diffs summary
    let only_in_1: Vec<_> = result
        .file_diffs
        .iter()
        .filter(|d| matches!(d, FileDiff::OnlyIn { env, .. } if env == env1))
        .collect();
    let only_in_2: Vec<_> = result
        .file_diffs
        .iter()
        .filter(|d| matches!(d, FileDiff::OnlyIn { env, .. } if env == env2))
        .collect();
    let changed: Vec<_> = result
        .file_diffs
        .iter()
        .filter(|d| matches!(d, FileDiff::Changed { .. }))
        .collect();
    let same: Vec<_> = result
        .file_diffs
        .iter()
        .filter(|d| matches!(d, FileDiff::Same { .. }))
        .collect();
    let disabled_changed: Vec<_> = result
        .file_diffs
        .iter()
        .filter(|d| matches!(d, FileDiff::DisabledStateChanged { .. }))
        .collect();

    println!("\n  {}", "Files:".bold());
    println!("    {} identical", same.len().to_string().green());
    if !changed.is_empty() {
        println!("    {} changed", changed.len().to_string().yellow());
        for d in &changed {
            if let FileDiff::Changed { path, size1, size2 } = d {
                println!("      ~ {} ({} vs {} bytes)", path, size1, size2);
            }
        }
    }
    if !only_in_1.is_empty() {
        println!("    {} only in {}", only_in_1.len().to_string().red(), env1);
        for d in &only_in_1 {
            if let FileDiff::OnlyIn { path, .. } = d {
                println!("      + {}", path);
            }
        }
    }
    if !only_in_2.is_empty() {
        println!("    {} only in {}", only_in_2.len().to_string().red(), env2);
        for d in &only_in_2 {
            if let FileDiff::OnlyIn { path, .. } = d {
                println!("      + {}", path);
            }
        }
    }
    if !disabled_changed.is_empty() {
        println!(
            "    {} disabled state differs",
            disabled_changed.len().to_string().yellow()
        );
        for d in &disabled_changed {
            if let FileDiff::DisabledStateChanged { path, disabled_in } = d {
                println!("      ~ {} (disabled in {})", path, disabled_in);
            }
        }
    }

    println!();
    Ok(())
}

/// Run health checks
pub fn doctor_cmd() -> Result<()> {
    let p = paths();
    let report = doctor::run_doctor(&p)?;

    println!("\n{}", "ccenv Doctor".bold().underline());
    println!();

    for check in &report.checks {
        let icon = if !check.passed {
            "✗".red().bold()
        } else if check.warning {
            "⚠".yellow().bold()
        } else {
            "✓".green().bold()
        };

        println!("  {} {}: {}", icon, check.name.bold(), check.message);
    }

    println!();
    println!(
        "  {} passed, {} warnings, {} failed",
        report.passed().to_string().green().bold(),
        report.warnings().to_string().yellow().bold(),
        report.failed().to_string().red().bold(),
    );

    if report.is_healthy() {
        println!("\n  {}", "Everything looks good!".green());
    } else {
        println!("\n  {}", "Issues detected. See above for details.".red());
    }

    println!();
    Ok(())
}

/// Clone an environment with selective copy
pub fn clone_env(
    source: &str,
    target: &str,
    exclude: Option<&str>,
    only: Option<&str>,
    strip_plugin: Option<&str>,
    description: Option<&str>,
) -> Result<()> {
    let p = paths();

    let filter = if let Some(excl) = exclude {
        let types = clone_engine::parse_resource_types(excl)?;
        CloneFilter::Exclude(types)
    } else if let Some(incl) = only {
        let types = clone_engine::parse_resource_types(incl)?;
        CloneFilter::Only(types)
    } else {
        CloneFilter::Full
    };

    let strip: Vec<String> = strip_plugin
        .map(|s| s.split(',').map(|p| p.trim().to_string()).collect())
        .unwrap_or_default();

    let result = clone_engine::clone_environment(&p, source, target, &filter, &strip)?;

    // Register in database
    let db = Database::open(&p)?;
    let mut env = ccenv_core::Environment::new_from_parent(
        target.to_string(),
        p.env_dir(target).to_string_lossy().to_string(),
        source,
    );
    if let Some(desc) = description {
        env.description = Some(desc.to_string());
    }
    db.insert_environment(&env)?;

    display::print_success(&format!(
        "Cloned '{}' → '{}' ({} files, {} dirs)",
        result.source, result.target, result.files_copied, result.dirs_copied,
    ));

    if !result.resources_skipped.is_empty() {
        display::print_info(&format!("Skipped: {}", result.resources_skipped.join(", ")));
    }

    if !result.plugins_stripped.is_empty() {
        display::print_info(&format!(
            "Stripped plugins: {}",
            result.plugins_stripped.join(", ")
        ));
    }

    Ok(())
}

/// Export an environment
pub fn export(name: &str, output: Option<&str>) -> Result<()> {
    let p = paths();
    let default_path = format!("{}.tar.gz", name);
    let output_path = output.unwrap_or(&default_path);

    let result = export_engine::export_environment(&p, name, output_path)?;

    display::print_success(&format!(
        "Exported '{}' → {} ({} files, {} bytes)",
        result.env_name, result.output_path, result.files_exported, result.archive_size,
    ));

    Ok(())
}

/// Import an environment
pub fn import(file: &str, name: Option<&str>) -> Result<()> {
    let p = paths();

    let result = export_engine::import_environment(&p, file, name)?;

    // Register in database
    let db = Database::open(&p)?;
    let env = ccenv_core::Environment::new(
        result.env_name.clone(),
        p.env_dir(&result.env_name).to_string_lossy().to_string(),
    );
    db.insert_environment(&env)?;

    display::print_success(&format!(
        "Imported '{}' ({} files)",
        result.env_name, result.files_imported,
    ));

    Ok(())
}

/// Full backup of ~/.claude/ directory
pub fn backup(output: Option<&str>) -> Result<()> {
    let p = paths();
    let default_path = format!(
        "claude-backup-{}.tar.gz",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    );
    let output_path = output.unwrap_or(&default_path);

    let result = backup_engine::backup_claude_dir(&p, output_path)?;

    display::print_success(&format!(
        "Backup complete → {} ({} files, {} bytes)",
        result.output_path, result.files_count, result.archive_size,
    ));

    Ok(())
}

/// Restore ~/.claude/ from a backup
pub fn restore(file: &str) -> Result<()> {
    let p = paths();

    let result = backup_engine::restore_claude_dir(&p, file)?;

    display::print_success(&format!(
        "Restored {} files to ~/.claude/",
        result.files_restored,
    ));

    if result.files_skipped > 0 {
        display::print_info(&format!(
            "{} entries skipped (corrupt or unreadable)",
            result.files_skipped,
        ));
    }

    Ok(())
}

/// List available templates
pub fn template_list() -> Result<()> {
    let p = paths();
    let templates = template_engine::list_templates(&p);

    println!("\n{}", "Available Templates".bold().underline());
    println!();

    for t in &templates {
        println!(
            "  {} {}",
            t.name.green().bold(),
            format!("— {}", t.description).dimmed()
        );
        if t.claude_md.is_some() {
            println!("    {}", "• CLAUDE.md".dimmed());
        }
        if t.settings_json.is_some() {
            println!("    {}", "• settings.json".dimmed());
        }
    }

    println!(
        "\n{} template(s) available\n",
        templates.len().to_string().bold()
    );

    Ok(())
}

/// Apply a template to an environment
pub fn template_apply(template_name: &str, env_name: &str) -> Result<()> {
    let p = paths();

    let result = template_engine::apply_template(&p, env_name, template_name)?;

    display::print_success(&format!(
        "Applied template '{}' to environment '{}' ({} files written)",
        result.template_name, result.env_name, result.files_written,
    ));

    Ok(())
}
