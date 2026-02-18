// Display formatting for CLI output

use ccenv_core::core::component_manager::{CopyComponentsResult, EnvironmentComponents};
use ccenv_core::core::plugin_manager::PluginInfo;
use ccenv_core::models::environment::Environment;
use ccenv_core::storage::database::PluginRecord;
use ccenv_core::utils::error::CcenvError;
use colored::Colorize;

/// Print a success message
pub fn print_success(msg: &str) {
    println!("{} {}", "✓".green().bold(), msg);
}

/// Print an error message
pub fn print_error(err: &CcenvError) {
    eprintln!("{} {}", "✗".red().bold(), err);
}

/// Print an info message
pub fn print_info(msg: &str) {
    println!("{} {}", "ℹ".blue().bold(), msg);
}

/// Print environment list in a formatted table
pub fn print_env_list(envs: &[Environment]) {
    println!(
        "\n{:<4} {:<20} {:<30} {:<20}",
        "", "NAME", "DESCRIPTION", "LAST USED"
    );
    println!("{}", "─".repeat(76));

    for env in envs {
        let marker = if env.is_active {
            "▸".green().bold().to_string()
        } else {
            " ".to_string()
        };

        let desc = env
            .description
            .as_deref()
            .unwrap_or("-")
            .chars()
            .take(28)
            .collect::<String>();

        let last_used = env
            .last_used_at
            .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| "never".to_string());

        let name = if env.is_active {
            env.name.green().bold().to_string()
        } else {
            env.name.clone()
        };

        println!("{:<4} {:<20} {:<30} {:<20}", marker, name, desc, last_used);
    }

    println!("\n{} environment(s) total\n", envs.len().to_string().bold());
}

/// Print detailed environment info
pub fn print_env_detail(env: &Environment) {
    println!("\n{}", "Environment Details".bold().underline());
    println!("  Name:        {}", env.name.green().bold());
    println!(
        "  Description: {}",
        env.description.as_deref().unwrap_or("-")
    );
    println!(
        "  Active:      {}",
        if env.is_active {
            "yes".green().to_string()
        } else {
            "no".to_string()
        }
    );
    println!(
        "  Created:     {}",
        env.created_at.format("%Y-%m-%d %H:%M:%S UTC")
    );
    println!(
        "  Last Used:   {}",
        env.last_used_at
            .map(|t| t.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| "never".to_string())
    );
    println!(
        "  Parent:      {}",
        env.parent_env.as_deref().unwrap_or("(none)")
    );
    println!("  Storage:     {}", env.storage_path);
    println!();
}

/// Print plugin list in a formatted table
pub fn print_plugin_list(plugins: &[PluginRecord]) {
    println!(
        "\n{:<4} {:<20} {:<16} {:<10} {:<10} {:<8}",
        "", "PLUGIN", "TYPE", "VERSION", "STATUS", "HOOKS"
    );
    println!("{}", "─".repeat(70));

    for plugin in plugins {
        let status_display = match plugin.status.as_str() {
            "enabled" => "enabled".green().to_string(),
            "disabled" => "disabled".red().to_string(),
            other => other.to_string(),
        };

        let type_display = match plugin.plugin_type.as_str() {
            "file_based" => "file-based".cyan().to_string(),
            "declaration_only" => "declaration".dimmed().to_string(),
            other => other.to_string(),
        };

        let version = plugin.version.as_deref().unwrap_or("-");

        println!(
            "  {:<2} {:<20} {:<16} {:<10} {:<10} {}",
            "•".dimmed(),
            plugin.display_name.bold(),
            type_display,
            version,
            status_display,
            plugin.hooks_count,
        );
    }

    println!("\n{} plugin(s) total\n", plugins.len().to_string().bold());
}

/// Print detailed plugin information
pub fn print_plugin_info(info: &PluginInfo) {
    println!("\n{}", "Plugin Details".bold().underline());
    println!("  ID:          {}", info.plugin_id.green().bold());
    println!("  Name:        {}", info.display_name);
    println!("  Version:     {}", info.version.as_deref().unwrap_or("-"));
    println!("  Type:        {}", info.plugin_type);
    println!("  Status:      {}", format_status(&info.status));
    println!();

    if !info.detection_sources.is_empty() {
        println!("  {}", "Detection Sources:".underline());
        for src in &info.detection_sources {
            println!("    • {}", src);
        }
        println!();
    }

    println!("  {}", "Resources:".underline());
    println!("    CLAUDE.md lines: {}", info.claude_md_lines);
    println!("    Hooks:           {}", info.hooks_count);
    println!("    Skills:          {}", info.skills_count);
    println!("    Commands:        {}", info.commands_count);
    println!("    Agents:          {}", info.agents_count);

    if !info.settings_keys.is_empty() {
        println!();
        println!("  {}", "Settings Keys:".underline());
        for key in &info.settings_keys {
            println!("    • {}", key.dimmed());
        }
    }

    println!();
}

fn format_status(status: &str) -> String {
    match status {
        "enabled" => "enabled".green().to_string(),
        "disabled" => "disabled".red().to_string(),
        "detected" => "detected".yellow().to_string(),
        other => other.to_string(),
    }
}

/// Print component list for an environment
pub fn print_component_list(components: &EnvironmentComponents) {
    println!(
        "\n{}",
        format!("Components in '{}'", components.env_name)
            .bold()
            .underline()
    );

    let sections: [(&str, &[ccenv_core::core::component_manager::ComponentEntry]); 4] = [
        ("Hooks", &components.hooks),
        ("Skills", &components.skills),
        ("Commands", &components.commands),
        ("Agents", &components.agents),
    ];

    let mut total = 0;
    for (title, items) in &sections {
        if items.is_empty() {
            continue;
        }
        total += items.len();
        println!("\n  {} ({})", title.underline(), items.len());
        for item in *items {
            let passthrough_tag = if item.is_passthrough {
                " [passthrough]".yellow().to_string()
            } else {
                String::new()
            };
            let disabled_tag = if item.is_disabled {
                " [disabled]".red().to_string()
            } else {
                String::new()
            };
            println!(
                "    {} {}{}{}",
                "•".dimmed(),
                item.name,
                passthrough_tag,
                disabled_tag
            );
        }
    }

    if total == 0 {
        println!("\n  {}", "No components found.".dimmed());
    }

    println!("\n{} component(s) total\n", total.to_string().bold());
}

/// Print copy components result
pub fn print_copy_result(from: &str, to: &str, result: &CopyComponentsResult) {
    if !result.copied.is_empty() {
        print_success(&format!(
            "Copied {} component(s) from '{}' to '{}'",
            result.copied.len(),
            from,
            to
        ));
        for path in &result.copied {
            println!("    {} {}", "✓".green(), path);
        }
    }

    if !result.skipped.is_empty() {
        print_info(&format!(
            "{} component(s) skipped (already exist, use --overwrite)",
            result.skipped.len()
        ));
        for path in &result.skipped {
            println!("    {} {}", "→".dimmed(), path);
        }
    }

    if !result.failed.is_empty() {
        eprintln!(
            "{} {} component(s) failed:",
            "✗".red().bold(),
            result.failed.len()
        );
        for (path, reason) in &result.failed {
            eprintln!("    {} {}: {}", "✗".red(), path, reason);
        }
    }

    if result.copied.is_empty() && result.skipped.is_empty() && result.failed.is_empty() {
        print_info("No components matched.");
    }
}
