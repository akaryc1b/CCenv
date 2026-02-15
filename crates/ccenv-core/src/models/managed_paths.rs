// Managed file manifest — defines which files ccenv manages
//
// Only files in this whitelist are snapshotted/restored during environment switching.
// This keeps env snapshots small (<10MB) while ~/.claude/ may be 382MB+.

use std::path::Path;

/// Represents a managed path type
#[derive(Debug, Clone, PartialEq)]
pub enum ManagedPath {
    /// A single file (e.g., "CLAUDE.md")
    File(&'static str),
    /// A directory and all its contents (e.g., "hooks/")
    Dir(&'static str),
}

impl ManagedPath {
    /// Get the relative path string
    pub fn as_str(&self) -> &str {
        match self {
            ManagedPath::File(s) | ManagedPath::Dir(s) => s,
        }
    }

    /// Check if this managed path is a directory
    pub fn is_dir(&self) -> bool {
        matches!(self, ManagedPath::Dir(_))
    }
}

/// Whitelist of files/directories ccenv manages.
/// Everything else in ~/.claude/ is left untouched.
pub const MANAGED_PATHS: &[ManagedPath] = &[
    // Configuration files
    ManagedPath::File("CLAUDE.md"),
    ManagedPath::File("settings.json"),
    ManagedPath::File(".mcp.json"),
    // Plugin function directories
    ManagedPath::Dir("hooks"),
    ManagedPath::Dir("skills"),
    ManagedPath::Dir("commands"),
    ManagedPath::Dir("agents"),
    ManagedPath::Dir("rules"),
    ManagedPath::Dir("hud"),
    ManagedPath::Dir("output-styles"),
];

/// Paths explicitly excluded from ccenv management (runtime data).
/// Listed for documentation and validation purposes.
pub const EXCLUDED_PATHS: &[&str] = &[
    "history.jsonl",
    "debug/",
    "file-history/",
    "session-env/",
    "paste-cache/",
    "todos/",
    "transcripts/",
    "shell-snapshots/",
    "tasks/",
    "cache/",
    "projects/",
    "ide/",
    "plugins/",
    "stats-cache.json",
    ".session-stats.json",
    "telemetry/",
    "ccline/",
    ".cc-switch/",
    ".omc-config.json",
    ".omc-version.json",
];

/// Paths managed by cc-switch that ccenv should not touch.
pub const PASSTHROUGH_PATHS: &[&str] = &[
    "skills/skill-creator", // cc-switch symlink
];

/// Check if a relative path is within the managed file manifest
pub fn is_managed_path(rel_path: &str) -> bool {
    let path = Path::new(rel_path);
    for managed in MANAGED_PATHS {
        match managed {
            ManagedPath::File(f) => {
                if rel_path == *f {
                    return true;
                }
            }
            ManagedPath::Dir(d) => {
                let dir_path = Path::new(d);
                if path.starts_with(dir_path) {
                    return true;
                }
            }
        }
    }
    false
}

/// Check if a relative path is a passthrough path (managed by cc-switch)
pub fn is_passthrough_path(rel_path: &str) -> bool {
    let path = Path::new(rel_path);
    for pt in PASSTHROUGH_PATHS {
        let pt_path = Path::new(pt);
        if path.starts_with(pt_path) {
            return true;
        }
    }
    false
}

/// Iterate over all managed paths, yielding their relative path strings
pub fn managed_path_strings() -> impl Iterator<Item = &'static str> {
    MANAGED_PATHS.iter().map(|p| p.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_managed_paths_count() {
        // 3 files + 7 directories = 10 paths
        assert_eq!(MANAGED_PATHS.len(), 10);
    }

    #[test]
    fn test_is_managed_file() {
        assert!(is_managed_path("CLAUDE.md"));
        assert!(is_managed_path("settings.json"));
        assert!(is_managed_path(".mcp.json"));
    }

    #[test]
    fn test_is_managed_dir() {
        assert!(is_managed_path("hooks"));
        assert!(is_managed_path("hooks/keyword-detector.mjs"));
        assert!(is_managed_path("skills/some-skill/index.js"));
        assert!(is_managed_path("output-styles/style.json"));
    }

    #[test]
    fn test_excluded_not_managed() {
        assert!(!is_managed_path("history.jsonl"));
        assert!(!is_managed_path("debug/some-log.txt"));
        assert!(!is_managed_path("plugins/cache/omc"));
        assert!(!is_managed_path("transcripts/session.jsonl"));
    }

    #[test]
    fn test_passthrough_detection() {
        assert!(is_passthrough_path("skills/skill-creator"));
        assert!(is_passthrough_path("skills/skill-creator/index.js"));
        assert!(!is_passthrough_path("skills/my-skill"));
    }
}
