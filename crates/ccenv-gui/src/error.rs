use serde::Serialize;

/// Serializable error returned to the frontend via Tauri commands.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
    pub code: String,
}

impl From<ccenv_core::CcenvError> for CommandError {
    fn from(err: ccenv_core::CcenvError) -> Self {
        let code = match &err {
            ccenv_core::CcenvError::DatabaseNotInitialized => "NOT_INITIALIZED",
            ccenv_core::CcenvError::EnvironmentNotFound(_) => "ENV_NOT_FOUND",
            ccenv_core::CcenvError::EnvironmentAlreadyExists(_) => "ENV_EXISTS",
            ccenv_core::CcenvError::ActiveEnvironmentDeletion(_) => "ACTIVE_ENV_DELETE",
            ccenv_core::CcenvError::InvalidEnvironmentName { .. } => "INVALID_NAME",
            ccenv_core::CcenvError::NoActiveEnvironment => "NO_ACTIVE_ENV",
            ccenv_core::CcenvError::ConcurrentOperation { .. } => "CONCURRENT_OP",
            ccenv_core::CcenvError::IncompleteTransaction => "INCOMPLETE_TXN",
            ccenv_core::CcenvError::ClaudeDirNotFound(_) => "CLAUDE_DIR_NOT_FOUND",
            ccenv_core::CcenvError::PluginNotFound(_) => "PLUGIN_NOT_FOUND",
            ccenv_core::CcenvError::TemplateNotFound(_) => "TEMPLATE_NOT_FOUND",
            ccenv_core::CcenvError::TemplateAlreadyExists(_) => "TEMPLATE_EXISTS",
            ccenv_core::CcenvError::InvalidTemplateName { .. } => "INVALID_TEMPLATE_NAME",
            ccenv_core::CcenvError::BuiltinTemplateModification(_) => "BUILTIN_TEMPLATE",
            ccenv_core::CcenvError::InvalidInput(_) => "INVALID_INPUT",
            _ => "INTERNAL_ERROR",
        }
        .to_string();

        Self {
            message: err.to_string(),
            code,
        }
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// Convenience alias for command return types.
pub type CommandResult<T> = std::result::Result<T, CommandError>;

/// Run a blocking closure returning `Result<T, CcenvError>` on a dedicated thread.
/// Prevents blocking the Tauri main/async thread with file I/O or DB operations.
pub async fn spawn_blocking_cmd<F, T>(f: F) -> CommandResult<T>
where
    F: FnOnce() -> Result<T, ccenv_core::CcenvError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| CommandError {
            message: format!("Task join error: {}", e),
            code: "TASK_ERROR".to_string(),
        })?
        .map_err(CommandError::from)
}
