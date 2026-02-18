// Environment diff engine — compare two environments

use crate::parsers::claude_md;
use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Result of comparing two environments
#[derive(Debug)]
pub struct DiffResult {
    pub env1: String,
    pub env2: String,
    pub claude_md_diff: Option<ClaudeMdDiff>,
    pub settings_diff: Option<TextDiff>,
    pub file_diffs: Vec<FileDiff>,
}

/// CLAUDE.md structural diff
#[derive(Debug)]
pub struct ClaudeMdDiff {
    pub user_lines_env1: usize,
    pub user_lines_env2: usize,
    pub user_content_changed: bool,
    pub plugin_diffs: Vec<PluginSectionDiff>,
}

/// Plugin section diff
#[derive(Debug)]
pub struct PluginSectionDiff {
    pub plugin_id: String,
    pub lines_env1: Option<usize>,
    pub lines_env2: Option<usize>,
    pub changed: bool,
}

/// Generic text diff
#[derive(Debug)]
pub struct TextDiff {
    pub file_name: String,
    pub env1_size: usize,
    pub env2_size: usize,
    pub changed: bool,
}

/// File-level diff
#[derive(Debug)]
pub enum FileDiff {
    OnlyIn {
        env: String,
        path: String,
    },
    Changed {
        path: String,
        size1: u64,
        size2: u64,
    },
    Same {
        path: String,
    },
    /// Same component but disabled state differs between environments
    DisabledStateChanged {
        path: String,
        disabled_in: String, // which env has it disabled
    },
}

/// Compare two environments
pub fn diff_environments(paths: &CcenvPaths, env1: &str, env2: &str) -> Result<DiffResult> {
    let dir1 = paths.env_dir(env1);
    let dir2 = paths.env_dir(env2);

    if !dir1.exists() {
        return Err(CcenvError::EnvironmentNotFound(env1.to_string()));
    }
    if !dir2.exists() {
        return Err(CcenvError::EnvironmentNotFound(env2.to_string()));
    }

    let claude_md_diff = diff_claude_md(&dir1, &dir2);
    let settings_diff = diff_text_file(&dir1, &dir2, "settings.json");
    let file_diffs = diff_files(&dir1, &dir2, env1, env2);

    Ok(DiffResult {
        env1: env1.to_string(),
        env2: env2.to_string(),
        claude_md_diff,
        settings_diff,
        file_diffs,
    })
}

fn diff_claude_md(dir1: &Path, dir2: &Path) -> Option<ClaudeMdDiff> {
    let path1 = dir1.join("CLAUDE.md");
    let path2 = dir2.join("CLAUDE.md");

    let markers = claude_md::default_markers();

    let doc1 = if path1.exists() {
        let content = fs::read_to_string(&path1).ok()?;
        Some(claude_md::parse_content(&content, &markers))
    } else {
        None
    };

    let doc2 = if path2.exists() {
        let content = fs::read_to_string(&path2).ok()?;
        Some(claude_md::parse_content(&content, &markers))
    } else {
        None
    };

    if doc1.is_none() && doc2.is_none() {
        return None;
    }

    let user1 = doc1.as_ref().map(|d| d.user_content()).unwrap_or_default();
    let user2 = doc2.as_ref().map(|d| d.user_content()).unwrap_or_default();
    let user_lines1 = doc1.as_ref().map(|d| d.user_lines()).unwrap_or(0);
    let user_lines2 = doc2.as_ref().map(|d| d.user_lines()).unwrap_or(0);

    let plugins1 = doc1
        .as_ref()
        .map(|d| d.lines_by_plugin())
        .unwrap_or_default();
    let plugins2 = doc2
        .as_ref()
        .map(|d| d.lines_by_plugin())
        .unwrap_or_default();

    // Collect all plugin IDs
    let mut all_ids: BTreeSet<String> = BTreeSet::new();
    for (id, _) in &plugins1 {
        all_ids.insert(id.clone());
    }
    for (id, _) in &plugins2 {
        all_ids.insert(id.clone());
    }

    let plugin_diffs: Vec<PluginSectionDiff> = all_ids
        .into_iter()
        .map(|id| {
            let l1 = plugins1.iter().find(|(k, _)| k == &id).map(|(_, v)| *v);
            let l2 = plugins2.iter().find(|(k, _)| k == &id).map(|(_, v)| *v);

            let content1 = doc1.as_ref().and_then(|d| d.plugin_content(&id));
            let content2 = doc2.as_ref().and_then(|d| d.plugin_content(&id));

            PluginSectionDiff {
                plugin_id: id,
                lines_env1: l1,
                lines_env2: l2,
                changed: content1 != content2,
            }
        })
        .collect();

    Some(ClaudeMdDiff {
        user_lines_env1: user_lines1,
        user_lines_env2: user_lines2,
        user_content_changed: user1 != user2,
        plugin_diffs,
    })
}

fn diff_text_file(dir1: &Path, dir2: &Path, filename: &str) -> Option<TextDiff> {
    let path1 = dir1.join(filename);
    let path2 = dir2.join(filename);

    let content1 = fs::read_to_string(&path1).ok();
    let content2 = fs::read_to_string(&path2).ok();

    if content1.is_none() && content2.is_none() {
        return None;
    }

    let s1 = content1.as_deref().unwrap_or("");
    let s2 = content2.as_deref().unwrap_or("");

    Some(TextDiff {
        file_name: filename.to_string(),
        env1_size: s1.len(),
        env2_size: s2.len(),
        changed: s1 != s2,
    })
}

fn diff_files(dir1: &Path, dir2: &Path, env1: &str, env2: &str) -> Vec<FileDiff> {
    let files1 = collect_relative_files(dir1);
    let files2 = collect_relative_files(dir2);

    // Build normalized maps: canonical_path -> (original_path, size, is_disabled)
    let norm1 = normalize_file_map(&files1);
    let norm2 = normalize_file_map(&files2);

    let all_keys: BTreeSet<&String> = norm1.keys().chain(norm2.keys()).collect();
    let mut diffs = Vec::new();

    for canonical in all_keys {
        match (norm1.get(canonical), norm2.get(canonical)) {
            (Some((_, _, _)), None) => {
                diffs.push(FileDiff::OnlyIn {
                    env: env1.to_string(),
                    path: canonical.clone(),
                });
            }
            (None, Some((_, _, _))) => {
                diffs.push(FileDiff::OnlyIn {
                    env: env2.to_string(),
                    path: canonical.clone(),
                });
            }
            (Some((_, s1, d1)), Some((_, s2, d2))) => {
                // Check disabled state difference
                if *d1 != *d2 {
                    let disabled_env = if *d1 { env1 } else { env2 };
                    diffs.push(FileDiff::DisabledStateChanged {
                        path: canonical.clone(),
                        disabled_in: disabled_env.to_string(),
                    });
                } else if s1 != s2 {
                    diffs.push(FileDiff::Changed {
                        path: canonical.clone(),
                        size1: *s1,
                        size2: *s2,
                    });
                } else {
                    diffs.push(FileDiff::Same {
                        path: canonical.clone(),
                    });
                }
            }
            _ => {}
        }
    }

    diffs
}

/// Strip .disabled suffix from component paths to get canonical names.
/// Returns: BTreeMap<canonical_path, (original_path, size, is_disabled)>
fn normalize_file_map(
    files: &std::collections::BTreeMap<String, u64>,
) -> std::collections::BTreeMap<String, (String, u64, bool)> {
    let mut result = std::collections::BTreeMap::new();
    for (path, size) in files {
        let (canonical, is_disabled) = strip_disabled_from_path(path);
        result.insert(canonical, (path.clone(), *size, is_disabled));
    }
    result
}

/// Strip .disabled suffix from a relative path.
/// e.g. "hooks/my-hook.mjs.disabled" -> ("hooks/my-hook.mjs", true)
/// e.g. "skills/autopilot.disabled/index.mjs" -> ("skills/autopilot/index.mjs", true)
fn strip_disabled_from_path(path: &str) -> (String, bool) {
    // Check if any path component ends with .disabled
    let parts: Vec<&str> = path.split('/').collect();
    let mut canonical_parts = Vec::new();
    let mut is_disabled = false;

    for part in &parts {
        if let Some(stripped) = part.strip_suffix(".disabled") {
            canonical_parts.push(stripped.to_string());
            is_disabled = true;
        } else {
            canonical_parts.push(part.to_string());
        }
    }

    (canonical_parts.join("/"), is_disabled)
}

fn collect_relative_files(dir: &Path) -> std::collections::BTreeMap<String, u64> {
    let mut files = std::collections::BTreeMap::new();
    if let Ok(entries) = walkdir(dir, dir) {
        for (rel, size) in entries {
            files.insert(rel, size);
        }
    }
    files
}

fn walkdir(base: &Path, dir: &Path) -> std::io::Result<Vec<(String, u64)>> {
    let mut result = Vec::new();
    if !dir.is_dir() {
        return Ok(result);
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            result.extend(walkdir(base, &path)?);
        } else {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            result.push((rel, size));
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_diff_identical_envs() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let dir1 = paths.env_dir("env1");
        let dir2 = paths.env_dir("env2");
        fs::create_dir_all(&dir1).unwrap();
        fs::create_dir_all(&dir2).unwrap();

        fs::write(dir1.join("CLAUDE.md"), "Hello").unwrap();
        fs::write(dir2.join("CLAUDE.md"), "Hello").unwrap();

        let result = diff_environments(&paths, "env1", "env2").unwrap();
        assert!(!result.claude_md_diff.as_ref().unwrap().user_content_changed);
    }

    #[test]
    fn test_diff_different_user_content() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let dir1 = paths.env_dir("env1");
        let dir2 = paths.env_dir("env2");
        fs::create_dir_all(&dir1).unwrap();
        fs::create_dir_all(&dir2).unwrap();

        fs::write(dir1.join("CLAUDE.md"), "User content A").unwrap();
        fs::write(dir2.join("CLAUDE.md"), "User content B").unwrap();

        let result = diff_environments(&paths, "env1", "env2").unwrap();
        assert!(result.claude_md_diff.as_ref().unwrap().user_content_changed);
    }

    #[test]
    fn test_diff_file_only_in_one() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let dir1 = paths.env_dir("env1");
        let dir2 = paths.env_dir("env2");
        fs::create_dir_all(&dir1).unwrap();
        fs::create_dir_all(&dir2).unwrap();

        fs::write(dir1.join("settings.json"), "{}").unwrap();
        // dir2 has no settings.json

        let result = diff_environments(&paths, "env1", "env2").unwrap();
        let only_in: Vec<_> = result
            .file_diffs
            .iter()
            .filter(|d| matches!(d, FileDiff::OnlyIn { .. }))
            .collect();
        assert!(!only_in.is_empty());
    }

    #[test]
    fn test_diff_nonexistent_env() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let result = diff_environments(&paths, "nonexistent", "also-not");
        assert!(result.is_err());
    }
}
