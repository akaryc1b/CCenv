// Path constants and resolution for ccenv

use std::path::{Path, PathBuf};

/// Central path management for ccenv directories and files
#[derive(Debug, Clone)]
pub struct CcenvPaths {
    /// Base directory: ~/.ccenv/
    base_dir: PathBuf,
    /// Claude Code config directory: ~/.claude/
    claude_dir: PathBuf,
}

impl Default for CcenvPaths {
    fn default() -> Self {
        let home = dirs_home();
        Self {
            base_dir: home.join(".ccenv"),
            claude_dir: home.join(".claude"),
        }
    }
}

impl CcenvPaths {
    /// Create paths with a custom base directory (for testing)
    pub fn with_base(base_dir: PathBuf) -> Self {
        let claude_dir = base_dir.join("claude");
        Self {
            base_dir,
            claude_dir,
        }
    }

    /// Create paths targeting a project-level .claude/ directory.
    /// Uses the global ~/.ccenv/ for environment storage, but points
    /// claude_dir to <project_root>/.claude/ for apply/snapshot operations.
    pub fn for_project(project_root: PathBuf) -> Self {
        let home = dirs_home();
        Self {
            base_dir: home.join(".ccenv"),
            claude_dir: project_root.join(".claude"),
        }
    }

    /// Create paths with custom base and claude directories
    pub fn with_dirs(base_dir: PathBuf, claude_dir: PathBuf) -> Self {
        Self {
            base_dir,
            claude_dir,
        }
    }

    // --- Base directory paths ---

    /// ~/.ccenv/
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// ~/.ccenv/ccenv.db
    pub fn database(&self) -> PathBuf {
        self.base_dir.join("ccenv.db")
    }

    /// ~/.ccenv/config.toml
    pub fn config_file(&self) -> PathBuf {
        self.base_dir.join("config.toml")
    }

    /// ~/.ccenv/.lock
    pub fn lock_file(&self) -> PathBuf {
        self.base_dir.join(".lock")
    }

    /// ~/.ccenv/.transaction.json
    pub fn transaction_log(&self) -> PathBuf {
        self.base_dir.join(".transaction.json")
    }

    /// ~/.ccenv/.staging/
    pub fn staging_dir(&self) -> PathBuf {
        self.base_dir.join(".staging")
    }

    /// ~/.ccenv/plugin-signatures.toml
    pub fn plugin_signatures(&self) -> PathBuf {
        self.base_dir.join("plugin-signatures.toml")
    }

    // --- Template paths ---

    /// ~/.ccenv/templates/
    pub fn templates_dir(&self) -> PathBuf {
        self.base_dir.join("templates")
    }

    /// ~/.ccenv/templates/<name>/
    pub fn template_dir(&self, template_name: &str) -> PathBuf {
        self.templates_dir().join(template_name)
    }

    // --- Environment paths ---

    /// ~/.ccenv/envs/
    pub fn envs_dir(&self) -> PathBuf {
        self.base_dir.join("envs")
    }

    /// ~/.ccenv/envs/<name>/
    pub fn env_dir(&self, env_name: &str) -> PathBuf {
        self.envs_dir().join(env_name)
    }

    // --- Claude Code paths ---

    /// ~/.claude/
    pub fn claude_dir(&self) -> &Path {
        &self.claude_dir
    }

    /// ~/.claude/<relative_path>
    pub fn claude_path(&self, relative: &str) -> PathBuf {
        self.claude_dir.join(relative)
    }

    // --- Utility ---

    /// Ensure the base directory structure exists
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.base_dir)?;
        std::fs::create_dir_all(self.envs_dir())?;
        std::fs::create_dir_all(self.templates_dir())?;
        Ok(())
    }

    /// Check if ccenv has been initialized
    pub fn is_initialized(&self) -> bool {
        self.database().exists()
    }

    /// Check if Claude Code directory exists
    pub fn claude_dir_exists(&self) -> bool {
        self.claude_dir.exists()
    }
}

/// Get the user's home directory
fn dirs_home() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            // Fallback for non-Unix systems
            std::env::var("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("/tmp"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_paths_structure() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_base(tmp.path().to_path_buf());

        assert!(paths.database().ends_with("ccenv.db"));
        assert!(paths.lock_file().ends_with(".lock"));
        assert!(paths.config_file().ends_with("config.toml"));
        assert!(paths.envs_dir().ends_with("envs"));
    }

    #[test]
    fn test_env_dir() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_base(tmp.path().to_path_buf());

        let env_path = paths.env_dir("omc-full");
        assert!(env_path.ends_with("envs/omc-full"));
    }

    #[test]
    fn test_ensure_dirs() {
        let tmp = TempDir::new().unwrap();
        let paths = CcenvPaths::with_base(tmp.path().to_path_buf());

        paths.ensure_dirs().unwrap();
        assert!(paths.base_dir().exists());
        assert!(paths.envs_dir().exists());
    }
}
