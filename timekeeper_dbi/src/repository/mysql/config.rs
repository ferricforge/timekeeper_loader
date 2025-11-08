use serde::{Deserialize, Serialize};

use crate::repository::{
    config::{DatabaseConfig, DatabaseType},
    error::{DatabaseError, DatabaseResult},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MySqlSslMode {
    Disabled,
    Preferred,
    Required,
    VerifyCa,
    VerifyIdentity,
}

impl std::fmt::Display for MySqlSslMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MySqlSslMode::Disabled => write!(f, "DISABLED"),
            MySqlSslMode::Preferred => write!(f, "PREFERRED"),
            MySqlSslMode::Required => write!(f, "REQUIRED"),
            MySqlSslMode::VerifyCa => write!(f, "VERIFY_CA"),
            MySqlSslMode::VerifyIdentity => write!(f, "VERIFY_IDENTITY"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MySqlConfig {
    connection_string: String,
    max_connections: u32,
    migration_path: Option<String>,
    ssl_mode: MySqlSslMode,
    enable_foreign_keys: bool,
}

impl MySqlConfig {
    pub fn builder() -> MySqlConfigBuilder {
        MySqlConfigBuilder::default()
    }

    pub fn from_connection_string<T: Into<String>>(connection_string: T) -> Self {
        Self {
            connection_string: connection_string.into(),
            max_connections: 10,
            migration_path: None,
            ssl_mode: MySqlSslMode::Preferred,
            enable_foreign_keys: true,
        }
    }

    pub fn set_migration_path(&mut self, path: &str) {
        self.migration_path = Some(path.to_string());
    }

    pub fn ssl_mode(&self) -> MySqlSslMode {
        self.ssl_mode
    }

    pub fn foreign_keys_enabled(&self) -> bool {
        self.enable_foreign_keys
    }
}

impl DatabaseConfig for MySqlConfig {
    fn connection_string(&self) -> &str {
        &self.connection_string
    }

    fn max_connections(&self) -> u32 {
        self.max_connections
    }

    fn database_type(&self) -> DatabaseType {
        DatabaseType::MySql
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

        if !self.connection_string.starts_with("mysql://") {
            return Err(DatabaseError::configuration_error(
                "MySQL connection string must start with 'mysql://'",
            ));
        }

        if self.max_connections == 0 {
            return Err(DatabaseError::configuration_error(
                "Max connections must be greater than 0",
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct MySqlConfigBuilder {
    connection_string: Option<String>,
    max_connections: Option<u32>,
    migration_path: Option<String>,
    ssl_mode: Option<MySqlSslMode>,
    enable_foreign_keys: Option<bool>,
}

impl MySqlConfigBuilder {
    pub fn connection_string<T: Into<String>>(mut self, connection_string: T) -> Self {
        self.connection_string = Some(connection_string.into());
        self
    }

    pub fn host_and_database(
        mut self,
        host: &str,
        database: &str,
        user: &str,
        password: &str,
    ) -> Self {
        self.connection_string =
            Some(format!("mysql://{}:{}@{}/{}", user, password, host, database));
        self
    }

    pub fn max_connections(mut self, max_connections: u32) -> Self {
        self.max_connections = Some(max_connections);
        self
    }

    pub fn migration_path<T: Into<String>>(mut self, path: T) -> Self {
        self.migration_path = Some(path.into());
        self
    }

    pub fn ssl_mode(mut self, mode: MySqlSslMode) -> Self {
        self.ssl_mode = Some(mode);
        self
    }

    pub fn enable_foreign_keys(mut self, enable: bool) -> Self {
        self.enable_foreign_keys = Some(enable);
        self
    }

    pub fn build(self) -> DatabaseResult<MySqlConfig> {
        let config = MySqlConfig {
            connection_string: self.connection_string.ok_or_else(|| {
                DatabaseError::configuration_error("Connection string is required")
            })?,
            max_connections: self.max_connections.unwrap_or(10),
            migration_path: self.migration_path,
            ssl_mode: self.ssl_mode.unwrap_or(MySqlSslMode::Preferred),
            enable_foreign_keys: self.enable_foreign_keys.unwrap_or(true),
        };

        config.validate()?;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mysql_config_builder_with_connection_string() {
        let config = MySqlConfig::builder()
            .connection_string("mysql://user:pass@localhost/testdb")
            .max_connections(5)
            .build()
            .unwrap();

        assert_eq!(config.connection_string(), "mysql://user:pass@localhost/testdb");
        assert_eq!(config.max_connections(), 5);
        assert_eq!(config.database_type(), DatabaseType::MySql);
    }

    #[test]
    fn test_mysql_config_builder_with_host_and_database() {
        let config = MySqlConfig::builder()
            .host_and_database("localhost", "testdb", "user", "pass")
            .build()
            .unwrap();

        assert_eq!(config.connection_string(), "mysql://user:pass@localhost/testdb");
    }

    #[test]
    fn test_mysql_config_validation_empty_connection_string() {
        let result = MySqlConfig::builder().connection_string("").build();
        assert!(result.is_err());
    }

    #[test]
    fn test_mysql_config_validation_invalid_prefix() {
        let result =
            MySqlConfig::builder().connection_string("postgres://localhost/db").build();
        assert!(result.is_err());
    }

    #[test]
    fn test_mysql_config_from_connection_string() {
        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");
        assert_eq!(config.connection_string(), "mysql://user:pass@localhost/testdb");
        assert_eq!(config.max_connections(), 10);
    }

    #[test]
    fn test_mysql_ssl_mode_display() {
        assert_eq!(MySqlSslMode::Disabled.to_string(), "DISABLED");
        assert_eq!(MySqlSslMode::Required.to_string(), "REQUIRED");
    }

    #[test]
    fn test_mysql_config_set_migration_path() {
        let mut config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");
        assert!(config.migration_path().is_none());

        config.set_migration_path("./migrations");
        assert_eq!(config.migration_path(), Some("./migrations"));
    }
}
