// File lock mechanism using fs2 for concurrent operation safety

use crate::storage::paths::CcenvPaths;
use crate::utils::error::{CcenvError, Result};
use fs2::FileExt;
use std::fs::{self, File};
use std::path::PathBuf;

/// RAII file lock guard for ccenv operations.
/// Lock is released when the guard is dropped.
#[derive(Debug)]
pub struct FileLock {
    _file: File,
    lock_path: PathBuf,
}

impl FileLock {
    /// Acquire an exclusive file lock.
    /// Returns error if another ccenv operation is in progress.
    pub fn acquire(paths: &CcenvPaths) -> Result<Self> {
        let lock_path = paths.lock_file();

        // Ensure parent directory exists
        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let file = File::create(&lock_path)?;

        file.try_lock_exclusive().map_err(|_| {
            CcenvError::ConcurrentOperation {
                lock_path: lock_path.clone(),
            }
        })?;

        log::debug!("Acquired file lock: {}", lock_path.display());

        Ok(Self {
            _file: file,
            lock_path,
        })
    }

    /// Get the path of the lock file
    pub fn path(&self) -> &PathBuf {
        &self.lock_path
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // fs2 automatically unlocks when the File is dropped
        log::debug!("Released file lock: {}", self.lock_path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_acquire_and_release_lock() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_base(tmp.path().to_path_buf());

        // Should acquire successfully
        let lock = FileLock::acquire(&paths);
        assert!(lock.is_ok());

        // Drop the lock
        drop(lock);

        // Should acquire again after release
        let lock2 = FileLock::acquire(&paths);
        assert!(lock2.is_ok());
    }

    #[test]
    fn test_concurrent_lock_fails() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_base(tmp.path().to_path_buf());

        let _lock1 = FileLock::acquire(&paths).unwrap();

        // Second lock should fail
        let lock2 = FileLock::acquire(&paths);
        assert!(lock2.is_err());
        match lock2.unwrap_err() {
            CcenvError::ConcurrentOperation { .. } => {}
            other => panic!("Expected ConcurrentOperation, got: {other}"),
        }
    }
}
