// Filesystem operations for ccenv — snapshot, restore, copy with symlink handling

use crate::models::managed_paths::{is_passthrough_path, ManagedPath, MANAGED_PATHS};
use crate::utils::error::{CcenvError, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Snapshot managed files from source_dir to target_dir.
/// Only copies files/dirs in MANAGED_PATHS whitelist.
/// Skips passthrough paths (cc-switch managed).
pub fn snapshot_managed_files(source_dir: &Path, target_dir: &Path) -> Result<SnapshotResult> {
    fs::create_dir_all(target_dir)?;

    let mut result = SnapshotResult::default();

    for managed in MANAGED_PATHS {
        let rel_path = managed.as_str();

        // Skip passthrough paths
        if is_passthrough_path(rel_path) {
            log::debug!("Skipping passthrough path: {}", rel_path);
            continue;
        }

        let src = source_dir.join(rel_path);
        let dst = target_dir.join(rel_path);

        if !src.exists() {
            log::debug!("Source path does not exist, skipping: {}", src.display());
            result.skipped.push(rel_path.to_string());
            continue;
        }

        match managed {
            ManagedPath::File(_) => {
                // Copy file, dereferencing symlinks
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent)?;
                }
                copy_file_deref(&src, &dst)?;
                result.files_copied += 1;
            }
            ManagedPath::Dir(_) => {
                // Copy directory recursively, dereferencing symlinks
                copy_dir_deref(&src, &dst)?;
                result.dirs_copied += 1;
            }
        }
    }

    Ok(result)
}

/// Restore managed files from env_dir to claude_dir.
/// Removes existing managed files first, then copies from env.
/// Preserves passthrough paths.
pub fn restore_managed_files(env_dir: &Path, claude_dir: &Path) -> Result<SnapshotResult> {
    let mut result = SnapshotResult::default();

    for managed in MANAGED_PATHS {
        let rel_path = managed.as_str();
        let claude_path = claude_dir.join(rel_path);
        let env_path = env_dir.join(rel_path);

        match managed {
            ManagedPath::File(_) => {
                // Remove existing file in claude dir
                if claude_path.exists() {
                    fs::remove_file(&claude_path)?;
                }

                // Copy from env if exists
                if env_path.exists() {
                    if let Some(parent) = claude_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    copy_file_deref(&env_path, &claude_path)?;
                    result.files_copied += 1;
                } else {
                    result.skipped.push(rel_path.to_string());
                }
            }
            ManagedPath::Dir(_) => {
                // For directories: remove managed entries but preserve passthrough
                if claude_path.exists() {
                    remove_dir_preserving_passthrough(&claude_path, rel_path)?;
                }

                // Copy from env if exists
                if env_path.exists() {
                    copy_dir_deref(&env_path, &claude_path)?;
                    result.dirs_copied += 1;
                } else {
                    result.skipped.push(rel_path.to_string());
                }
            }
        }
    }

    Ok(result)
}

/// Copy a file, dereferencing symlinks (copies the target content)
pub fn copy_file_deref(src: &Path, dst: &Path) -> Result<()> {
    // fs::copy follows symlinks by default on most platforms
    fs::copy(src, dst).map_err(|e| CcenvError::PathError {
        path: src.to_path_buf(),
        reason: format!("Failed to copy: {}", e),
    })?;
    Ok(())
}

/// Copy a directory recursively, dereferencing symlinks
pub fn copy_dir_deref(src: &Path, dst: &Path) -> Result<()> {
    if !src.is_dir() {
        return Ok(());
    }

    fs::create_dir_all(dst)?;

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        // Resolve symlinks
        let metadata = fs::metadata(&src_path)?;

        if metadata.is_dir() {
            copy_dir_deref(&src_path, &dst_path)?;
        } else if metadata.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }

    Ok(())
}

/// Remove directory contents but preserve passthrough paths
fn remove_dir_preserving_passthrough(dir: &Path, base_rel: &str) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let entry_name = entry.file_name();
        let entry_rel = format!("{}/{}", base_rel, entry_name.to_string_lossy());

        if is_passthrough_path(&entry_rel) {
            log::debug!("Preserving passthrough path: {}", entry_rel);
            continue;
        }

        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }

    Ok(())
}

/// Compute SHA256 checksum of a file
pub fn file_checksum(path: &Path) -> Result<String> {
    let data = fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    Ok(hex::encode(hasher.finalize()))
}

/// Get total size of managed files in a directory
pub fn managed_files_size(base_dir: &Path) -> Result<u64> {
    let mut total = 0u64;

    for managed in MANAGED_PATHS {
        let path = base_dir.join(managed.as_str());
        if !path.exists() {
            continue;
        }

        match managed {
            ManagedPath::File(_) => {
                if let Ok(meta) = fs::metadata(&path) {
                    total += meta.len();
                }
            }
            ManagedPath::Dir(_) => {
                total += dir_size(&path)?;
            }
        }
    }

    Ok(total)
}

/// Recursively compute directory size
fn dir_size(path: &Path) -> Result<u64> {
    let mut total = 0u64;
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let p = entry.path();
            if p.is_dir() {
                total += dir_size(&p)?;
            } else {
                total += fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    Ok(total)
}

/// Result of a snapshot/restore operation
#[derive(Debug, Default)]
pub struct SnapshotResult {
    pub files_copied: usize,
    pub dirs_copied: usize,
    pub skipped: Vec<String>,
}

impl SnapshotResult {
    pub fn total_copied(&self) -> usize {
        self.files_copied + self.dirs_copied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_mock_claude_dir(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("CLAUDE.md"), "# Test\nSome content").unwrap();
        fs::write(
            dir.join("settings.json"),
            r#"{"key": "value"}"#,
        )
        .unwrap();
        fs::create_dir_all(dir.join("hooks")).unwrap();
        fs::write(dir.join("hooks/test-hook.mjs"), "// hook").unwrap();
        // Excluded file (should not be copied)
        fs::write(dir.join("history.jsonl"), "log data").unwrap();
    }

    #[test]
    fn test_snapshot_managed_files() {
        let tmp = TempDir::new().unwrap();
        let source = tmp.path().join("claude");
        let target = tmp.path().join("env-backup");

        setup_mock_claude_dir(&source);

        let result = snapshot_managed_files(&source, &target).unwrap();
        assert!(result.files_copied >= 2); // CLAUDE.md + settings.json
        assert!(result.dirs_copied >= 1); // hooks/

        // Verify files exist in target
        assert!(target.join("CLAUDE.md").exists());
        assert!(target.join("settings.json").exists());
        assert!(target.join("hooks/test-hook.mjs").exists());

        // Excluded file should NOT be in target
        assert!(!target.join("history.jsonl").exists());
    }

    #[test]
    fn test_restore_managed_files() {
        let tmp = TempDir::new().unwrap();
        let env_dir = tmp.path().join("env");
        let claude_dir = tmp.path().join("claude");

        // Set up env dir with snapshot
        fs::create_dir_all(&env_dir).unwrap();
        fs::write(env_dir.join("CLAUDE.md"), "# Restored").unwrap();
        fs::create_dir_all(env_dir.join("hooks")).unwrap();
        fs::write(env_dir.join("hooks/restored-hook.mjs"), "// restored").unwrap();

        // Set up claude dir with different content
        setup_mock_claude_dir(&claude_dir);

        let result = restore_managed_files(&env_dir, &claude_dir).unwrap();
        assert!(result.files_copied >= 1);

        // Verify restored content
        let content = fs::read_to_string(claude_dir.join("CLAUDE.md")).unwrap();
        assert_eq!(content, "# Restored");

        // Verify hooks were replaced
        assert!(claude_dir.join("hooks/restored-hook.mjs").exists());
        assert!(!claude_dir.join("hooks/test-hook.mjs").exists());
    }

    #[test]
    fn test_file_checksum() {
        let tmp = TempDir::new().unwrap();
        let file = tmp.path().join("test.txt");
        fs::write(&file, "hello world").unwrap();

        let checksum = file_checksum(&file).unwrap();
        assert!(!checksum.is_empty());
        assert_eq!(checksum.len(), 64); // SHA256 hex length
    }
}
