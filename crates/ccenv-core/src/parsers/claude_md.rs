// CLAUDE.md parser — HTML Comment Markers strategy
//
// Parses CLAUDE.md into structured sections by detecting plugin markers:
//   <!-- PLUGIN:START --> ... <!-- PLUGIN:END -->
// Everything outside markers is treated as user content.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Known plugin marker definitions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkerDef {
    pub plugin_id: String,
    pub start_marker: String,
    pub end_marker: String,
}

/// Default known markers
pub fn default_markers() -> Vec<MarkerDef> {
    vec![MarkerDef {
        plugin_id: "omc".to_string(),
        start_marker: "<!-- OMC:START -->".to_string(),
        end_marker: "<!-- OMC:END -->".to_string(),
    }]
}

/// A section within CLAUDE.md
#[derive(Debug, Clone)]
pub enum Section {
    /// User-owned content (everything outside plugin markers)
    User {
        content: String,
        line_start: usize,
        line_end: usize,
    },
    /// Plugin-injected content (between marker pairs)
    Plugin {
        plugin_id: String,
        content: String,
        start_marker: String,
        end_marker: String,
        line_start: usize,
        line_end: usize,
    },
}

impl Section {
    pub fn line_count(&self) -> usize {
        match self {
            Section::User {
                line_start,
                line_end,
                ..
            }
            | Section::Plugin {
                line_start,
                line_end,
                ..
            } => line_end - line_start + 1,
        }
    }

    pub fn content(&self) -> &str {
        match self {
            Section::User { content, .. } | Section::Plugin { content, .. } => content,
        }
    }

    pub fn is_user(&self) -> bool {
        matches!(self, Section::User { .. })
    }

    pub fn is_plugin(&self) -> bool {
        matches!(self, Section::Plugin { .. })
    }

    pub fn plugin_id(&self) -> Option<&str> {
        match self {
            Section::Plugin { plugin_id, .. } => Some(plugin_id),
            _ => None,
        }
    }
}

/// Parsed CLAUDE.md document
#[derive(Debug)]
pub struct ClaudeMdDocument {
    pub sections: Vec<Section>,
    pub raw_content: String,
}

impl ClaudeMdDocument {
    /// Get all user sections
    pub fn user_sections(&self) -> Vec<&Section> {
        self.sections.iter().filter(|s| s.is_user()).collect()
    }

    /// Get all plugin sections
    pub fn plugin_sections(&self) -> Vec<&Section> {
        self.sections.iter().filter(|s| s.is_plugin()).collect()
    }

    /// Total line count
    pub fn total_lines(&self) -> usize {
        self.raw_content.lines().count()
    }

    /// User content total lines
    pub fn user_lines(&self) -> usize {
        self.user_sections().iter().map(|s| s.line_count()).sum()
    }

    /// Plugin content total lines
    pub fn plugin_lines(&self) -> usize {
        self.plugin_sections().iter().map(|s| s.line_count()).sum()
    }

    /// Lines per plugin
    pub fn lines_by_plugin(&self) -> Vec<(String, usize)> {
        let mut result: Vec<(String, usize)> = Vec::new();
        for section in &self.sections {
            if let Section::Plugin { plugin_id, .. } = section {
                if let Some(entry) = result.iter_mut().find(|(id, _)| id == plugin_id) {
                    entry.1 += section.line_count();
                } else {
                    result.push((plugin_id.clone(), section.line_count()));
                }
            }
        }
        result
    }

    /// Estimated token count (rough: ~4 chars per token)
    pub fn estimated_tokens(&self) -> usize {
        self.raw_content.len() / 4
    }

    /// Get user content as a single string
    pub fn user_content(&self) -> String {
        self.user_sections()
            .iter()
            .map(|s| s.content().trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Get a specific plugin's content
    pub fn plugin_content(&self, plugin_id: &str) -> Option<String> {
        let sections: Vec<_> = self
            .sections
            .iter()
            .filter(|s| s.plugin_id() == Some(plugin_id))
            .map(|s| s.content().to_string())
            .collect();
        if sections.is_empty() {
            None
        } else {
            Some(sections.join("\n"))
        }
    }
}

/// Parse a CLAUDE.md file into structured sections
pub fn parse(path: &Path) -> std::io::Result<ClaudeMdDocument> {
    let content = fs::read_to_string(path)?;
    Ok(parse_content(&content, &default_markers()))
}

/// Parse CLAUDE.md content with given marker definitions
pub fn parse_content(content: &str, markers: &[MarkerDef]) -> ClaudeMdDocument {
    let lines: Vec<&str> = content.lines().collect();
    let mut sections = Vec::new();
    let mut i = 0;
    let mut user_start: Option<usize> = None;
    let mut user_lines_buf = Vec::new();

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Check if this line matches any start marker
        if let Some(marker) = markers.iter().find(|m| trimmed.contains(&m.start_marker)) {
            // Flush accumulated user content
            if !user_lines_buf.is_empty() {
                let start = user_start.unwrap_or(0);
                sections.push(Section::User {
                    content: user_lines_buf.join("\n"),
                    line_start: start + 1,
                    line_end: i, // line before current
                });
                user_lines_buf.clear();
                user_start = None;
            }

            // Find matching end marker
            let plugin_start = i;
            let mut plugin_lines = vec![line.to_string()];
            i += 1;

            while i < lines.len() {
                let pline = lines[i];
                plugin_lines.push(pline.to_string());
                if pline.trim().contains(&marker.end_marker) {
                    break;
                }
                i += 1;
            }

            sections.push(Section::Plugin {
                plugin_id: marker.plugin_id.clone(),
                content: plugin_lines.join("\n"),
                start_marker: marker.start_marker.clone(),
                end_marker: marker.end_marker.clone(),
                line_start: plugin_start + 1,
                line_end: i + 1,
            });

            i += 1;
            continue;
        }

        // Accumulate user content
        if user_start.is_none() {
            user_start = Some(i);
        }
        user_lines_buf.push(line.to_string());
        i += 1;
    }

    // Flush remaining user content
    if !user_lines_buf.is_empty() {
        let start = user_start.unwrap_or(0);
        sections.push(Section::User {
            content: user_lines_buf.join("\n"),
            line_start: start + 1,
            line_end: lines.len(),
        });
    }

    ClaudeMdDocument {
        sections,
        raw_content: content.to_string(),
    }
}

/// Reconstruct CLAUDE.md content by replacing user sections with new content,
/// preserving all plugin sections in their original positions.
pub fn reconstruct_with_user_content(
    original: &ClaudeMdDocument,
    new_user_content: &str,
) -> String {
    let mut result = String::new();

    // If no plugin sections, just return the new user content
    if original.plugin_sections().is_empty() {
        return new_user_content.to_string();
    }

    // Strategy: place user content before the first plugin section,
    // then output all plugin sections in order.
    let trimmed = new_user_content.trim();
    if !trimmed.is_empty() {
        result.push_str(trimmed);
        result.push('\n');
    }

    for section in &original.sections {
        if section.is_plugin() {
            result.push_str(section.content());
            result.push('\n');
        }
    }

    result
}

/// Write CLAUDE.md content to a file
pub fn write_claude_md(path: &Path, content: &str) -> std::io::Result<()> {
    fs::write(path, content)
}

/// Read basic stats from a CLAUDE.md file (backward compatibility)
pub fn read_stats(path: &Path) -> std::io::Result<ClaudeMdStats> {
    if !path.exists() {
        return Ok(ClaudeMdStats::default());
    }
    let content = fs::read_to_string(path)?;
    Ok(ClaudeMdStats {
        total_lines: content.lines().count(),
        total_bytes: content.len(),
    })
}

/// Basic CLAUDE.md statistics
#[derive(Debug, Default)]
pub struct ClaudeMdStats {
    pub total_lines: usize,
    pub total_bytes: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_CLAUDE_MD: &str = r#"Always respond in Chinese-simplified
多使用ace-tool分析
<!-- OMC:START -->
<!-- OMC:VERSION:4.2.7 -->
# oh-my-claudecode - Intelligent Multi-Agent Orchestration

You are running with oh-my-claudecode (OMC).
Line 7 of OMC content.
Line 8 of OMC content.
<!-- OMC:END -->
"#;

    #[test]
    fn test_parse_sections() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());

        assert_eq!(doc.sections.len(), 2); // user before, plugin (trailing newline doesn't produce extra section)

        // First section: user content (2 lines)
        assert!(doc.sections[0].is_user());
        assert!(doc.sections[0].content().contains("Chinese-simplified"));

        // Second section: OMC plugin
        assert!(doc.sections[1].is_plugin());
        assert_eq!(doc.sections[1].plugin_id(), Some("omc"));
        assert!(doc.sections[1].content().contains("OMC:START"));
        assert!(doc.sections[1].content().contains("OMC:END"));
    }

    #[test]
    fn test_user_lines_count() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let user_lines = doc.user_lines();
        // 2 lines before OMC + 1 empty line after OMC:END
        assert!(user_lines >= 2, "User lines: {}", user_lines);
    }

    #[test]
    fn test_plugin_lines_count() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let by_plugin = doc.lines_by_plugin();
        assert_eq!(by_plugin.len(), 1);
        assert_eq!(by_plugin[0].0, "omc");
        assert!(by_plugin[0].1 >= 7, "OMC lines: {}", by_plugin[0].1);
    }

    #[test]
    fn test_user_content_extraction() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let user = doc.user_content();
        assert!(user.contains("Chinese-simplified"));
        assert!(user.contains("ace-tool"));
        // Should NOT contain OMC content
        assert!(!user.contains("oh-my-claudecode"));
    }

    #[test]
    fn test_plugin_content_extraction() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let omc = doc.plugin_content("omc").unwrap();
        assert!(omc.contains("oh-my-claudecode"));
        assert!(omc.contains("OMC:START"));
    }

    #[test]
    fn test_no_markers() {
        let content = "Line 1\nLine 2\nLine 3\n";
        let doc = parse_content(content, &default_markers());
        assert_eq!(doc.sections.len(), 1);
        assert!(doc.sections[0].is_user());
        assert_eq!(doc.plugin_lines(), 0);
    }

    #[test]
    fn test_estimated_tokens() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let tokens = doc.estimated_tokens();
        assert!(tokens > 0);
    }

    #[test]
    fn test_empty_content() {
        let doc = parse_content("", &default_markers());
        assert_eq!(doc.sections.len(), 0);
        assert_eq!(doc.total_lines(), 0);
    }

    #[test]
    fn test_reconstruct_preserves_plugins() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let new_user = "New user instruction\nSecond line";
        let result = reconstruct_with_user_content(&doc, new_user);

        // New user content should be present
        assert!(result.contains("New user instruction"));
        assert!(result.contains("Second line"));

        // Plugin sections preserved
        assert!(result.contains("<!-- OMC:START -->"));
        assert!(result.contains("<!-- OMC:END -->"));
        assert!(result.contains("oh-my-claudecode"));

        // Old user content should NOT be present
        assert!(!result.contains("Chinese-simplified"));
        assert!(!result.contains("ace-tool"));
    }

    #[test]
    fn test_reconstruct_no_plugins() {
        let content = "Line 1\nLine 2\n";
        let doc = parse_content(content, &default_markers());
        let result = reconstruct_with_user_content(&doc, "Replaced content");
        assert_eq!(result, "Replaced content");
        assert!(!result.contains("Line 1"));
    }

    #[test]
    fn test_reconstruct_empty_user() {
        let doc = parse_content(SAMPLE_CLAUDE_MD, &default_markers());
        let result = reconstruct_with_user_content(&doc, "");

        // Plugin sections still preserved
        assert!(result.contains("<!-- OMC:START -->"));
        assert!(result.contains("<!-- OMC:END -->"));
    }
}
