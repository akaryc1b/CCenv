// Backup/Restore engine — full ~/.claude/ backup

use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::path::Path;
use tar::{Archive, Builder};

/// Backup result
#[derive(Debug)]
pub struct BackupResult {
    pub output_path: String,
    pub files_count: usize,
    pub archive_size: u64,
}

/// Restore result
#[derive(Debug)]
pub struct RestoreResult {
    pub files_restored: usize,
    pub files_skipped: usize,
}

/// Full backup of ~/.claude/ directory to .tar.gz
pub fn backup_claude_dir(paths: &CcenvPaths, output_path: &str) -> Result<BackupResult> {
    let claude_dir = paths.claude_dir();
    if !claude_dir.exists() {
        return Err(CcenvError::ClaudeDirNotFound(claude_dir.to_path_buf()));
    }

    let files = collect_all_files(claude_dir)?;

    let output_file = File::create(output_path)
        .map_err(|e| CcenvError::Config(format!("Failed to create backup file: {}", e)))?;
    let encoder = GzEncoder::new(output_file, Compression::default());
    let mut tar = Builder::new(encoder);
    tar.follow_symlinks(false);

    for rel_path in &files {
        let full_path = claude_dir.join(rel_path);
        if full_path.is_file() {
            // Skip files that fail to add (binary blobs, permission issues)
            if let Err(e) = tar.append_path_with_name(&full_path, rel_path) {
                log::warn!("Skipping file {}: {}", rel_path, e);
            }
        }
    }

    let encoder = tar
        .into_inner()
        .map_err(|e| CcenvError::Config(format!("Failed to finalize backup: {}", e)))?;
    encoder
        .finish()
        .map_err(|e| CcenvError::Config(format!("Failed to compress backup: {}", e)))?;

    let archive_size = fs::metadata(output_path).map(|m| m.len()).unwrap_or(0);

    Ok(BackupResult {
        output_path: output_path.to_string(),
        files_count: files.len(),
        archive_size,
    })
}

/// Restore ~/.claude/ from a .tar.gz backup
pub fn restore_claude_dir(paths: &CcenvPaths, archive_path: &str) -> Result<RestoreResult> {
    let claude_dir = paths.claude_dir();

    let archive_file = File::open(archive_path)
        .map_err(|e| CcenvError::Config(format!("Failed to open backup: {}", e)))?;
    let decoder = GzDecoder::new(archive_file);
    let mut archive = Archive::new(decoder);
    archive.set_overwrite(true);

    let mut files_restored = 0;
    let mut files_skipped = 0;

    for entry in archive
        .entries()
        .map_err(|e| CcenvError::Config(format!("Failed to read backup: {}", e)))?
    {
        // Skip entries that can't be parsed (corrupt headers)
        let mut entry = match entry {
            Ok(e) => e,
            Err(e) => {
                log::warn!("Skipping corrupt archive entry: {}", e);
                files_skipped += 1;
                continue;
            }
        };

        let rel_path = match entry.path() {
            Ok(p) => p.to_path_buf(),
            Err(e) => {
                log::warn!("Skipping entry with invalid path: {}", e);
                files_skipped += 1;
                continue;
            }
        };

        let dest = claude_dir.join(&rel_path);

        if let Some(parent) = dest.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                log::warn!("Failed to create dir for {}: {}", dest.display(), e);
                files_skipped += 1;
                continue;
            }
        }

        match entry.unpack(&dest) {
            Ok(_) => files_restored += 1,
            Err(e) => {
                log::warn!("Failed to extract {}: {}", dest.display(), e);
                files_skipped += 1;
            }
        }
    }

    Ok(RestoreResult {
        files_restored,
        files_skipped,
    })
}

fn collect_all_files(dir: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    walk_all(dir, dir, &mut files)?;
    Ok(files)
}

fn walk_all(base: &Path, dir: &Path, result: &mut Vec<String>) -> std::io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_all(base, &path, result)?;
        } else {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            result.push(rel);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_backup_restore_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let claude_dir = tmp.path().join("claude");
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(claude_dir.join("CLAUDE.md"), "# Test backup").unwrap();
        fs::write(claude_dir.join("settings.json"), "{}").unwrap();
        fs::create_dir_all(claude_dir.join("hooks")).unwrap();
        fs::write(claude_dir.join("hooks/test.mjs"), "// hook").unwrap();

        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), claude_dir.clone());

        let archive = tmp.path().join("backup.tar.gz");
        let backup = backup_claude_dir(&paths, archive.to_str().unwrap()).unwrap();
        assert_eq!(backup.files_count, 3);
        assert!(archive.exists());

        // Modify a file
        fs::write(claude_dir.join("CLAUDE.md"), "# Modified").unwrap();

        // Restore
        let restore = restore_claude_dir(&paths, archive.to_str().unwrap()).unwrap();
        assert_eq!(restore.files_restored, 3);
        assert_eq!(restore.files_skipped, 0);

        // Verify restored content
        let content = fs::read_to_string(claude_dir.join("CLAUDE.md")).unwrap();
        assert_eq!(content, "# Test backup");
    }
}
