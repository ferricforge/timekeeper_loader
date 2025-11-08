use super::{
    config::DatabaseType,
    error::DatabaseResult,
    traits::{DatabaseRepository, RepositoryFactory},
};

/// Repository manager that can create repositories for different database types
pub struct RepositoryManager;

impl RepositoryManager {
    /// Create a SQLite repository
    #[cfg(feature = "sqlite")]
    pub async fn create_sqlite_repository(
        config: super::sqlite::SqliteConfig,
    ) -> DatabaseResult<Box<dyn DatabaseRepository>> {
        let repo =
            super::sqlite::SqliteRepositoryFactory::create_repository(config).await?;
        Ok(Box::new(repo))
    }

    /// Create a MySQL repository
    #[cfg(feature = "mysql")]
    pub async fn create_mysql_repository(
        config: super::mysql::MySqlConfig,
    ) -> DatabaseResult<Box<dyn DatabaseRepository>> {
        let repo =
            super::mysql::MySqlRepositoryFactory::create_repository(config).await?;
        Ok(Box::new(repo))
    }

    /// Get a list of supported database types based on enabled features
    pub fn supported_database_types() -> Vec<DatabaseType> {
        vec![
            #[cfg(feature = "sqlite")]
            DatabaseType::Sqlite,
            #[cfg(feature = "mysql")]
            DatabaseType::MySql,
            #[cfg(feature = "postgres")]
            DatabaseType::PostgreSql,
        ]
    }

    /// Check if a database type is supported
    pub fn is_supported(db_type: &DatabaseType) -> bool {
        Self::supported_database_types().contains(db_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_database_types() {
        let types = RepositoryManager::supported_database_types();
        assert!(!types.is_empty());

        #[cfg(feature = "sqlite")]
        assert!(types.contains(&DatabaseType::Sqlite));

        #[cfg(feature = "mysql")]
        assert!(types.contains(&DatabaseType::MySql));
    }

    #[test]
    fn test_is_supported_sqlite() {
        #[cfg(feature = "sqlite")]
        assert!(RepositoryManager::is_supported(&DatabaseType::Sqlite));
    }

    #[test]
    fn test_is_supported_mysql() {
        #[cfg(feature = "mysql")]
        assert!(RepositoryManager::is_supported(&DatabaseType::MySql));
    }
}
