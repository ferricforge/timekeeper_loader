use serde::{Deserialize, Serialize};

/// Supported database types
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DatabaseType {
    #[cfg(feature = "sqlite")]
    Sqlite,
    #[cfg(feature = "mysql")]
    MySql,
    #[cfg(feature = "postgres")]
    PostgreSql,
}

impl std::fmt::Display for DatabaseType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "sqlite")]
            DatabaseType::Sqlite => write!(f, "sqlite"),
            #[cfg(feature = "mysql")]
            DatabaseType::MySql => write!(f, "mysql"),
            #[cfg(feature = "postgres")]
            DatabaseType::PostgreSql => write!(f, "postgresql"),
        }
    }
}

impl std::str::FromStr for DatabaseType {
    type Err = crate::repository::error::DatabaseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            #[cfg(feature = "sqlite")]
            "sqlite" => Ok(DatabaseType::Sqlite),
            #[cfg(feature = "mysql")]
            "mysql" => Ok(DatabaseType::MySql),
            #[cfg(feature = "postgres")]
            "postgresql" | "postgres" => Ok(DatabaseType::PostgreSql),
            _ => Err(crate::repository::error::DatabaseError::configuration_error(
                format!("Unsupported database type: {}", s),
            )),
        }
    }
}

/// Database configuration trait
pub trait DatabaseConfig: Send + Sync {
    /// Get the connection string for the database
    fn connection_string(&self) -> &str;

    /// Get the maximum number of connections in the pool
    fn max_connections(&self) -> u32;

    /// Get the database type
    fn database_type(&self) -> DatabaseType;

    /// Get the migration path if specified
    fn migration_path(&self) -> Option<&str>;

    /// Validate the configuration
    fn validate(&self) -> crate::repository::error::DatabaseResult<()>;
}

/// Generic database configuration builder
#[derive(Debug, Clone)]
pub struct GenericDatabaseConfig {
    connection_string: String,
    max_connections: u32,
    database_type: DatabaseType,
    migration_path: Option<String>,
}

impl GenericDatabaseConfig {
    /// Create a new database configuration builder
    pub fn builder() -> GenericDatabaseConfigBuilder {
        GenericDatabaseConfigBuilder::default()
    }

    /// Get connection string
    pub fn connection_string(&self) -> &str {
        &self.connection_string
    }

    /// Get max connections
    pub fn max_connections(&self) -> u32 {
        self.max_connections
    }

    /// Get database type
    pub fn database_type(&self) -> DatabaseType {
        self.database_type.clone()
    }

    /// Get migration path
    pub fn migration_path(&self) -> Option<&str> {
        self.migration_path.as_deref()
    }
}

impl DatabaseConfig for GenericDatabaseConfig {
    fn connection_string(&self) -> &str {
        &self.connection_string
    }

    fn max_connections(&self) -> u32 {
        self.max_connections
    }

    fn database_type(&self) -> DatabaseType {
        self.database_type.clone()
    }

    fn migration_path(&self) -> Option<&str> {
        self.migration_path.as_deref()
    }

    fn validate(&self) -> crate::repository::error::DatabaseResult<()> {
        if self.connection_string.is_empty() {
            return Err(crate::repository::error::DatabaseError::configuration_error(
                "Connection string cannot be empty",
            ));
        }

        if self.max_connections == 0 {
            return Err(crate::repository::error::DatabaseError::configuration_error(
                "Max connections must be greater than 0",
            ));
        }

        Ok(())
    }
}

/// Builder for generic database configuration
#[derive(Debug, Default)]
pub struct GenericDatabaseConfigBuilder {
    connection_string: Option<String>,
    max_connections: Option<u32>,
    database_type: Option<DatabaseType>,
    migration_path: Option<String>,
}

impl GenericDatabaseConfigBuilder {
    /// Set the connection string
    pub fn connection_string<T: Into<String>>(mut self, connection_string: T) -> Self {
        self.connection_string = Some(connection_string.into());
        self
    }

    /// Set the maximum number of connections
    pub fn max_connections(mut self, max_connections: u32) -> Self {
        self.max_connections = Some(max_connections);
        self
    }

    /// Set the database type
    pub fn database_type(mut self, database_type: DatabaseType) -> Self {
        self.database_type = Some(database_type);
        self
    }

    /// Set the migration path
    pub fn migration_path<T: Into<String>>(mut self, migration_path: T) -> Self {
        self.migration_path = Some(migration_path.into());
        self
    }

    /// Build the configuration
    pub fn build(
        self,
    ) -> crate::repository::error::DatabaseResult<GenericDatabaseConfig> {
        let config = GenericDatabaseConfig {
            connection_string: self.connection_string.ok_or_else(|| {
                crate::repository::error::DatabaseError::configuration_error(
                    "Connection string is required",
                )
            })?,
            max_connections: self.max_connections.unwrap_or(10),
            database_type: self.database_type.ok_or_else(|| {
                crate::repository::error::DatabaseError::configuration_error(
                    "Database type is required",
                )
            })?,
            migration_path: self.migration_path,
        };

        config.validate()?;
        Ok(config)
    }
}

// Remove the duplicate SQLite config from here since it's in sqlite/config.rs

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_database_type_display() {
        #[cfg(feature = "sqlite")]
        assert_eq!(DatabaseType::Sqlite.to_string(), "sqlite");
    }

    #[test]
    fn test_database_type_from_str() {
        #[cfg(feature = "sqlite")]
        {
            let db_type: DatabaseType = "sqlite".parse().unwrap();
            assert_eq!(db_type, DatabaseType::Sqlite);
        }
    }

    #[test]
    fn test_generic_config_builder() {
        #[cfg(feature = "sqlite")]
        {
            let config = GenericDatabaseConfig::builder()
                .connection_string("sqlite::memory:")
                .database_type(DatabaseType::Sqlite)
                .max_connections(1)
                .build()
                .unwrap();

            assert_eq!(config.connection_string(), "sqlite::memory:");
            assert_eq!(config.max_connections(), 1);
            assert_eq!(config.database_type(), DatabaseType::Sqlite);
        }
    }
}
