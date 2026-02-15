// CLAUDE.md CLI command handlers

use crate::display;
use ccenv_core::parsers::claude_md;
use ccenv_core::storage::paths::CcenvPaths;
use ccenv_core::utils::error::Result;
use colored::Colorize;

/// Show CLAUDE.md structure (sections breakdown)
pub fn show() -> Result<()> {
    let paths = CcenvPaths::default();
    let claude_md_path = paths.claude_path("CLAUDE.md");

    if !claude_md_path.exists() {
        display::print_info("No CLAUDE.md found at ~/.claude/CLAUDE.md");
        return Ok(());
    }

    let doc = claude_md::parse(&claude_md_path)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to parse CLAUDE.md: {}", e)))?;

    println!("\n{}", "CLAUDE.md Structure".bold().underline());
    println!("  File: {}", claude_md_path.display());
    println!(
        "  Total: {} lines, {} bytes\n",
        doc.total_lines(),
        doc.raw_content.len()
    );

    for (idx, section) in doc.sections.iter().enumerate() {
        let section_num = idx + 1;
        match section {
            claude_md::Section::User {
                line_start,
                line_end,
                ..
            } => {
                let line_count = section.line_count();
                println!(
                    "  {}  {} (lines {}-{}, {} lines)",
                    format!("[{}]", section_num).dimmed(),
                    "User Content".cyan().bold(),
                    line_start,
                    line_end,
                    line_count,
                );
                // Show preview (first 2 lines)
                let content = section.content();
                let preview: Vec<&str> = content.lines().take(2).collect();
                for line in &preview {
                    let trimmed: String = line.chars().take(60).collect();
                    println!("      {}", trimmed.dimmed());
                }
                if content.lines().count() > 2 {
                    println!("      {}", "...".dimmed());
                }
            }
            claude_md::Section::Plugin {
                plugin_id,
                line_start,
                line_end,
                ..
            } => {
                let line_count = section.line_count();
                println!(
                    "  {}  {} {} (lines {}-{}, {} lines)",
                    format!("[{}]", section_num).dimmed(),
                    "Plugin:".yellow().bold(),
                    plugin_id.yellow(),
                    line_start,
                    line_end,
                    line_count,
                );
            }
        }
        println!();
    }

    Ok(())
}

/// Show CLAUDE.md statistics
pub fn stats() -> Result<()> {
    let paths = CcenvPaths::default();
    let claude_md_path = paths.claude_path("CLAUDE.md");

    if !claude_md_path.exists() {
        display::print_info("No CLAUDE.md found at ~/.claude/CLAUDE.md");
        return Ok(());
    }

    let doc = claude_md::parse(&claude_md_path)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to parse CLAUDE.md: {}", e)))?;

    let total_lines = doc.total_lines();
    let total_bytes = doc.raw_content.len();
    let user_lines = doc.user_lines();
    let estimated_tokens = doc.estimated_tokens();

    println!("\n{}", "CLAUDE.md Statistics".bold().underline());
    println!();
    println!("  {:<30} {}", "Total lines:", total_lines.to_string().bold());
    println!("  {:<30} {}", "Total size:", format_bytes(total_bytes));
    println!("  {:<30} ~{}", "Estimated tokens:", estimated_tokens);
    println!();
    println!("  {}", "Section Breakdown:".underline());
    println!(
        "  {:<30} {} lines",
        "  User content:".cyan(),
        user_lines.to_string().bold()
    );

    let mut plugins = doc.lines_by_plugin();
    plugins.sort_by(|a, b| b.1.cmp(&a.1)); // Sort by line count descending

    for (plugin_id, lines) in &plugins {
        let pct = if total_lines > 0 {
            (*lines as f64 / total_lines as f64 * 100.0) as u32
        } else {
            0
        };
        println!(
            "  {:<30} {} lines ({}%)",
            format!("  Plugin '{}':", plugin_id).yellow(),
            lines.to_string().bold(),
            pct,
        );
    }

    if user_lines > 0 && total_lines > 0 {
        let user_pct = (user_lines as f64 / total_lines as f64 * 100.0) as u32;
        let plugin_pct = 100 - user_pct;
        println!();
        println!(
            "  {} {}% user / {}% plugins",
            "Ratio:".dimmed(),
            user_pct,
            plugin_pct,
        );
    }

    println!();
    Ok(())
}

fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Edit user content in CLAUDE.md, preserving all plugin sections
pub fn edit_user(content: Option<&str>, from_file: Option<&str>) -> Result<()> {
    let paths = CcenvPaths::default();
    let claude_md_path = paths.claude_path("CLAUDE.md");

    if !claude_md_path.exists() {
        display::print_info("No CLAUDE.md found at ~/.claude/CLAUDE.md");
        return Ok(());
    }

    let doc = claude_md::parse(&claude_md_path)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to parse CLAUDE.md: {}", e)))?;

    let new_user_content = if let Some(c) = content {
        // Inline content from --content flag
        c.to_string()
    } else if let Some(file_path) = from_file {
        // Read from file
        std::fs::read_to_string(file_path)
            .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to read file '{}': {}", file_path, e)))?
    } else {
        // Open $EDITOR with current user content
        let current_user = doc.user_content();
        edit_in_editor(&current_user)?
    };

    let reconstructed = claude_md::reconstruct_with_user_content(&doc, &new_user_content);
    claude_md::write_claude_md(&claude_md_path, &reconstructed)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to write CLAUDE.md: {}", e)))?;

    // Show result stats
    let new_doc = claude_md::parse_content(&reconstructed, &claude_md::default_markers());
    display::print_success(&format!(
        "Updated user content in CLAUDE.md ({} user lines, {} plugin lines preserved)",
        new_doc.user_lines(),
        new_doc.plugin_lines(),
    ));

    Ok(())
}

/// Open content in $EDITOR and return the edited result
fn edit_in_editor(initial_content: &str) -> Result<String> {
    let editor = std::env::var("EDITOR")
        .or_else(|_| std::env::var("VISUAL"))
        .unwrap_or_else(|_| "vi".to_string());

    let tmp_path = std::env::temp_dir().join("ccenv-md-edit.md");
    std::fs::write(&tmp_path, initial_content)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to create temp file: {}", e)))?;

    let status = std::process::Command::new(&editor)
        .arg(&tmp_path)
        .status()
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to launch editor '{}': {}", editor, e)))?;

    if !status.success() {
        return Err(ccenv_core::CcenvError::Config("Editor exited with non-zero status".to_string()));
    }

    let result = std::fs::read_to_string(&tmp_path)
        .map_err(|e| ccenv_core::CcenvError::Config(format!("Failed to read edited file: {}", e)))?;

    // Clean up temp file
    let _ = std::fs::remove_file(&tmp_path);

    Ok(result)
}
