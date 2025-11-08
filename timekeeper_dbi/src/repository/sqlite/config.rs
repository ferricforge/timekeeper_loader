use serde::{Deserialize, Serialize};

use crate::repository::{
    config::{DatabaseConfig, DatabaseType},
    error::{DatabaseError, DatabaseResult},
};

/// SQLite-specific database configuration
#[derive(Debug, Clone)]
pub struct SqliteConfig {
    connection_string: String,
    max_connections: u32,
    migration_path: Option<String>,
    enable_foreign_keys: bool,
    journal_mode: SqliteJournalMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SqliteJournalMode {
    Delete,
    Truncate,
    Persist,
    Memory,
    Wal,
    Off,
}

impl std::fmt::Display for SqliteJournalMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SqliteJournalMode::Delete => write!(f, "DELETE"),
            SqliteJournalMode::Truncate => write!(f, "TRUNCATE"),
            SqliteJournalMode::Persist => write!(f, "PERSIST"),
            SqliteJournalMode::Memory => write!(f, "MEMORY"),
            SqliteJournalMode::Wal => write!(f, "WAL"),
            SqliteJournalMode::Off => write!(f, "OFF"),
        }
    }
}

impl SqliteConfig {
    /// Create a new SQLite configuration builder
    pub fn builder() -> SqliteConfigBuilder {
        SqliteConfigBuilder::default()
    }

    pub fn set_migration_path(&mut self, path: &str) {
        // Store the path in your config struct
        self.migration_path = Some(path.to_string());
    }

    /// Create an in-memory database configuration
    pub fn memory() -> Self {
        Self {
            connection_string: "sqlite::memory:".to_string(),
            max_connections: 1,
            migration_path: None,
            enable_foreign_keys: true,
            journal_mode: SqliteJournalMode::Memory,
        }
    }

    /// Create a file database configuration
    pub fn file<T: Into<String>>(path: T) -> Self {
        Self {
            connection_string: format!("sqlite:{}", path.into()),
            max_connections: 1,
            migration_path: None,
            enable_foreign_keys: true,
            journal_mode: SqliteJournalMode::Delete,
        }
    }

    /// Get the journal mode
    pub fn journal_mode(&self) -> &SqliteJournalMode {
        &self.journal_mode
    }

    /// Check if foreign keys are enabled
    pub fn foreign_keys_enabled(&self) -> bool {
        self.enable_foreign_keys
    }
}

impl DatabaseConfig for SqliteConfig {
    fn connection_string(&self) -> &str {
        &self.connection_string
    }

    fn max_connections(&self) -> u32 {
        self.max_connections
    }

    fn database_type(&self) -> DatabaseType {
        DatabaseType::Sqlite
    }

    fn migration_path(&self) -> Option<&str> {
        self.migration_path.as_deref()
    }

    fn validate(&self) -> DatabaseResult<()> {
        if self.connection_string.is_empty() {
            return Err(DatabaseError::configuration_error(
                "Connection string cannot be empty",
            ));
        }

        if !self.connection_string.starts_with("sqlite:") {
            return Err(DatabaseError::configuration_error(
                "SQLite connection string must start with 'sqlite:'",
            ));
        }

        Ok(())
    }
}

/// Builder for SQLite configuration
#[derive(Debug)]
pub struct SqliteConfigBuilder {
    connection_string: Option<String>,
    max_connections: Option<u32>,
    migration_path: Option<String>,
    enable_foreign_keys: Option<bool>,
    journal_mode: Option<SqliteJournalMode>,
}

impl Default for SqliteConfigBuilder {
    fn default() -> Self {
        Self {
            connection_string: None,
            max_connections: Some(1),
            migration_path: None,
            enable_foreign_keys: Some(true),
            journal_mode: Some(SqliteJournalMode::Delete),
        }
    }
}

impl SqliteConfigBuilder {
    /// Set the database file path
    pub fn file_path<T: Into<String>>(mut self, path: T) -> Self {
        self.connection_string = Some(format!("sqlite:{}", path.into()));
        self
    }

    /// Use in-memory database
    pub fn memory(mut self) -> Self {
        self.connection_string = Some("sqlite::memory:".to_string());
        self.journal_mode = Some(SqliteJournalMode::Memory);
        self
    }

    /// Set custom connection string
    pub fn connection_string<T: Into<String>>(mut self, connection_string: T) -> Self {
        self.connection_string = Some(connection_string.into());
        self
    }

    /// Set maximum connections (should be 1 for SQLite)
    pub fn max_connections(mut self, max_connections: u32) -> Self {
        self.max_connections = Some(max_connections);
        self
    }

    /// Set migration path
    pub fn migration_path<T: Into<String>>(mut self, path: T) -> Self {
        self.migration_path = Some(path.into());
        self
    }

    /// Enable or disable foreign keys
    pub fn enable_foreign_keys(mut self, enable: bool) -> Self {
        self.enable_foreign_keys = Some(enable);
        self
    }

    /// Set journal mode
    pub fn journal_mode(mut self, mode: SqliteJournalMode) -> Self {
        self.journal_mode = Some(mode);
        self
    }

    /// Build the configuration
    pub fn build(self) -> DatabaseResult<SqliteConfig> {
        let config = SqliteConfig {
            connection_string: self.connection_string.ok_or_else(|| {
                DatabaseError::configuration_error("Connection string is required")
            })?,
            max_connections: self.max_connections.unwrap_or(1),
            migration_path: self.migration_path,
            enable_foreign_keys: self.enable_foreign_keys.unwrap_or(true),
            journal_mode: self.journal_mode.unwrap_or(SqliteJournalMode::Delete),
        };

        config.validate()?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sqlite_config_builder() {
        let config = SqliteConfig::builder()
            .file_path("./test.db")
            .enable_foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .build()
            .unwrap();

        assert_eq!(config.connection_string(), "sqlite:./test.db");
        assert_eq!(config.max_connections(), 1);
        assert!(config.foreign_keys_enabled());
        assert_eq!(config.journal_mode(), &SqliteJournalMode::Wal);
    }

    #[test]
    fn test_sqlite_config_memory() {
        let config = SqliteConfig::memory();
        assert_eq!(config.connection_string(), "sqlite::memory:");
        assert_eq!(config.journal_mode(), &SqliteJournalMode::Memory);
    }

    #[test]
    fn test_sqlite_config_validation() {
        let result = SqliteConfig::builder().build();
        assert!(result.is_err());

        let result = SqliteConfig::builder().connection_string("invalid").build();
        assert!(result.is_err());
    }
}
