// Environment model

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Represents a ccenv environment
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    /// Unique identifier (UUID)
    pub id: String,
    /// Human-readable environment name
    pub name: String,
    /// Optional description
    pub description: Option<String>,
    /// Whether this is the currently active environment
    pub is_active: bool,
    /// Creation timestamp
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp
    pub updated_at: DateTime<Utc>,
    /// Last time this environment was activated
    pub last_used_at: Option<DateTime<Utc>>,
    /// Storage path for this environment's files
    pub storage_path: String,
    /// Parent environment name (if cloned)
    pub parent_env: Option<String>,
}

impl Environment {
    /// Create a new environment with the given name
    pub fn new(name: String, storage_path: String) -> Self {
        let now = Utc::now();
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            description: None,
            is_active: false,
            created_at: now,
            updated_at: now,
            last_used_at: None,
            storage_path,
            parent_env: None,
        }
    }

    /// Create a new environment cloned from a parent
    pub fn new_from_parent(name: String, storage_path: String, parent: &str) -> Self {
        let mut env = Self::new(name, storage_path);
        env.parent_env = Some(parent.to_string());
        env
    }
}

/// Validates an environment name
pub fn validate_env_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Environment name cannot be empty".to_string());
    }
    if name.len() > 64 {
        return Err("Environment name must be 64 characters or less".to_string());
    }
    // Only allow alphanumeric, hyphens, underscores
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return Err(
            "Environment name can only contain alphanumeric characters, hyphens, and underscores"
                .to_string(),
        );
    }
    // Cannot start with a hyphen or underscore
    if name.starts_with('-') || name.starts_with('_') {
        return Err("Environment name cannot start with a hyphen or underscore".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_environment() {
        let env = Environment::new("test-env".to_string(), "/tmp/test".to_string());
        assert_eq!(env.name, "test-env");
        assert!(!env.is_active);
        assert!(env.parent_env.is_none());
    }

    #[test]
    fn test_validate_env_name() {
        assert!(validate_env_name("default").is_ok());
        assert!(validate_env_name("omc-full").is_ok());
        assert!(validate_env_name("my_env_123").is_ok());
        assert!(validate_env_name("").is_err());
        assert!(validate_env_name("-bad").is_err());
        assert!(validate_env_name("has spaces").is_err());
        assert!(validate_env_name("has.dots").is_err());
    }
}
