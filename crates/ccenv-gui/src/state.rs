use ccenv_core::CcenvPaths;

/// Application state shared across all Tauri commands.
/// CcenvPaths is Clone + immutable — no interior mutability needed.
pub struct AppState {
    pub paths: CcenvPaths,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            paths: CcenvPaths::default(),
        }
    }
}
