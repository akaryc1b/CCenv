// Export/Import engine — environment portability

use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::Path;
use tar::{Archive, Builder};

/// Manifest included in exported archives
#[derive(Debug, Serialize, Deserialize)]
pub struct ExportManifest {
    pub ccenv_version: String,
    pub env_name: String,
    pub created_at: String,
    pub description: Option<String>,
    pub files: Vec<String>,
}

/// Export result
#[derive(Debug)]
pub struct ExportResult {
    pub env_name: String,
    pub output_path: String,
    pub files_exported: usize,
    pub archive_size: u64,
}

/// Import result
#[derive(Debug)]
pub struct ImportResult {
    pub env_name: String,
    pub files_imported: usize,
}

/// Export an environment as .tar.gz
pub fn export_environment(
    paths: &CcenvPaths,
    env_name: &str,
    output_path: &str,
) -> Result<ExportResult> {
    let env_dir = paths.env_dir(env_name);
    if !env_dir.exists() {
        return Err(CcenvError::EnvironmentNotFound(env_name.to_string()));
    }

    // Collect files
    let files = collect_files(&env_dir)?;

    // Create manifest
    let manifest = ExportManifest {
        ccenv_version: env!("CARGO_PKG_VERSION").to_string(),
        env_name: env_name.to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        description: None,
        files: files.clone(),
    };

    // Write manifest to temp location
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| CcenvError::Config(format!("Failed to serialize manifest: {}", e)))?;

    let manifest_path = env_dir.join("_manifest.json");
    fs::write(&manifest_path, &manifest_json)?;

    // Create tar.gz archive
    let output_file = File::create(output_path)
        .map_err(|e| CcenvError::Config(format!("Failed to create output file: {}", e)))?;
    let encoder = GzEncoder::new(output_file, Compression::default());
    let mut tar = Builder::new(encoder);

    // Add manifest
    tar.append_path_with_name(&manifest_path, "_manifest.json")
        .map_err(|e| CcenvError::Config(format!("Failed to add manifest to archive: {}", e)))?;

    // Add all files
    for rel_path in &files {
        let full_path = env_dir.join(rel_path);
        if full_path.exists() && full_path.is_file() {
            tar.append_path_with_name(&full_path, rel_path)
                .map_err(|e| {
                    CcenvError::Config(format!("Failed to add {} to archive: {}", rel_path, e))
                })?;
        }
    }

    // Finish archive
    let encoder = tar
        .into_inner()
        .map_err(|e| CcenvError::Config(format!("Failed to finalize archive: {}", e)))?;
    encoder
        .finish()
        .map_err(|e| CcenvError::Config(format!("Failed to compress archive: {}", e)))?;

    // Clean up manifest
    let _ = fs::remove_file(&manifest_path);

    // Get archive size
    let archive_size = fs::metadata(output_path)
        .map(|m| m.len())
        .unwrap_or(0);

    Ok(ExportResult {
        env_name: env_name.to_string(),
        output_path: output_path.to_string(),
        files_exported: files.len(),
        archive_size,
    })
}

/// Import an environment from .tar.gz
pub fn import_environment(
    paths: &CcenvPaths,
    archive_path: &str,
    name_override: Option<&str>,
) -> Result<ImportResult> {
    let archive_file = File::open(archive_path)
        .map_err(|e| CcenvError::Config(format!("Failed to open archive: {}", e)))?;
    let decoder = GzDecoder::new(archive_file);
    let mut archive = Archive::new(decoder);

    // First pass: read manifest to get env name
    let temp_dir = paths.base_dir().join(".import-temp");
    if temp_dir.exists() {
        fs::remove_dir_all(&temp_dir)?;
    }
    fs::create_dir_all(&temp_dir)?;

    archive
        .unpack(&temp_dir)
        .map_err(|e| CcenvError::Config(format!("Failed to extract archive: {}", e)))?;

    // Read manifest
    let manifest_path = temp_dir.join("_manifest.json");
    let env_name = if let Some(name) = name_override {
        name.to_string()
    } else if manifest_path.exists() {
        let manifest_content = fs::read_to_string(&manifest_path)?;
        let manifest: ExportManifest = serde_json::from_str(&manifest_content)
            .map_err(|e| CcenvError::Config(format!("Invalid manifest: {}", e)))?;
        manifest.env_name
    } else {
        // Fallback: use archive filename
        Path::new(archive_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imported")
            .trim_end_matches(".tar")
            .to_string()
    };

    // Check for conflicts
    let target_dir = paths.env_dir(&env_name);
    if target_dir.exists() {
        fs::remove_dir_all(&temp_dir)?;
        return Err(CcenvError::EnvironmentAlreadyExists(env_name.clone()));
    }

    // Move extracted files to target
    fs::create_dir_all(&target_dir)?;

    let mut files_imported = 0;
    for entry in fs::read_dir(&temp_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();

        // Skip manifest
        if name == "_manifest.json" {
            continue;
        }

        let src = entry.path();
        let dst = target_dir.join(&name);

        if src.is_dir() {
            copy_dir_all(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
        }
        files_imported += 1;
    }

    // Cleanup temp
    fs::remove_dir_all(&temp_dir)?;

    Ok(ImportResult {
        env_name,
        files_imported,
    })
}

fn collect_files(dir: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    collect_files_recursive(dir, dir, &mut files)?;
    Ok(files)
}

fn collect_files_recursive(
    base: &Path,
    dir: &Path,
    result: &mut Vec<String>,
) -> std::io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            collect_files_recursive(base, &path, result)?;
        } else {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            // Skip temp manifest
            if rel != "_manifest.json" {
                result.push(rel);
            }
        }
    }

    Ok(())
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_export_import_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        // Create source env
        let env_dir = paths.env_dir("test-env");
        fs::create_dir_all(&env_dir).unwrap();
        fs::write(env_dir.join("CLAUDE.md"), "# Test").unwrap();
        fs::write(env_dir.join("settings.json"), "{}").unwrap();

        // Export
        let archive = tmp.path().join("test-env.tar.gz");
        let export_result =
            export_environment(&paths, "test-env", archive.to_str().unwrap()).unwrap();
        assert_eq!(export_result.files_exported, 2);
        assert!(archive.exists());

        // Import with different name
        let import_result =
            import_environment(&paths, archive.to_str().unwrap(), Some("imported-env")).unwrap();
        assert_eq!(import_result.env_name, "imported-env");

        // Verify
        let imported_dir = paths.env_dir("imported-env");
        assert!(imported_dir.join("CLAUDE.md").exists());
        assert!(imported_dir.join("settings.json").exists());
    }

    #[test]
    fn test_export_nonexistent() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        let result = export_environment(&paths, "nonexistent", "/tmp/test.tar.gz");
        assert!(result.is_err());
    }

    #[test]
    fn test_import_conflict() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_dirs(tmp.path().join("ccenv"), tmp.path().join("claude"));
        paths.ensure_dirs().unwrap();

        // Create env and export
        let env_dir = paths.env_dir("test-env");
        fs::create_dir_all(&env_dir).unwrap();
        fs::write(env_dir.join("CLAUDE.md"), "# Test").unwrap();

        let archive = tmp.path().join("test.tar.gz");
        export_environment(&paths, "test-env", archive.to_str().unwrap()).unwrap();

        // Import with same name should fail
        let result = import_environment(&paths, archive.to_str().unwrap(), None);
        assert!(result.is_err());
    }
}
