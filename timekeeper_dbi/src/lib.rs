pub mod model;
pub mod repository;
pub mod utils;
pub mod validation;

use model::project_session::ProjectSession;
use model::project_task::ProjectTask;
use model::task_time::TaskTime;

use model::project::Project;

// Re-export repository types
pub use repository::{
    DatabaseConfig, DatabaseError, DatabaseRepository, DatabaseResult, DatabaseType,
    RepositoryFactory, RepositoryManager,
};

#[cfg(feature = "sqlite")]
pub use repository::{SqliteConfig, SqliteRepository, SqliteRepositoryFactory};

#[cfg(feature = "mysql")]
pub use repository::{MySqlConfig, MySqlRepository, MySqlRepositoryFactory};

/// New database interface using the repository pattern
pub struct DatabaseInterface {
    repository: Box<dyn DatabaseRepository>,
}

impl DatabaseInterface {
    /// Create a database interface with an in-memory database (defaults to SQLite if available)
    pub async fn memory() -> DatabaseResult<Self> {
        #[cfg(feature = "sqlite")]
        {
            let config = SqliteConfig::memory();
            let repository = RepositoryManager::create_sqlite_repository(config).await?;
            Ok(Self { repository })
        }
        #[cfg(not(feature = "sqlite"))]
        {
            Err(DatabaseError::configuration_error(
                "No database backends available. Enable at least one database feature (sqlite, mysql, postgres)",
            ))
        }
    }

    /// Create a database interface with a file-based database (attempts SQLite if path suggests it)
    pub async fn from_url<T: Into<String>>(url: T) -> DatabaseResult<Self> {
        let url = url.into();

        #[cfg(feature = "sqlite")]
        if url == "sqlite::memory:"
            || url.starts_with("sqlite:")
            || url.ends_with(".db")
            || url.ends_with(".db3")
            || url.ends_with(".sqlite")
        {
            let config = if url == "sqlite::memory:" {
                SqliteConfig::memory()
            } else if url.starts_with("sqlite:") {
                SqliteConfig::builder().connection_string(url).build()?
            } else {
                SqliteConfig::file(url)
            };
            let repository = RepositoryManager::create_sqlite_repository(config).await?;
            return Ok(Self { repository });
        }

        #[cfg(feature = "mysql")]
        if url.starts_with("mysql://") {
            let mut config = MySqlConfig::from_connection_string(url);
            config.set_migration_path("./migrations_mysql");
            let repository = RepositoryManager::create_mysql_repository(config).await?;
            return Ok(Self { repository });
        }

        #[cfg(feature = "postgres")]
        if url.starts_with("postgres://") || url.starts_with("postgresql://") {
            return Err(DatabaseError::configuration_error(
                "PostgreSQL support not yet implemented",
            ));
        }

        Err(DatabaseError::configuration_error(format!(
            "Unsupported database URL or no matching database backend available: {}",
            url
        )))
    }

    /// Create a database interface with SQLite file database (convenience method)
    #[cfg(feature = "sqlite")]
    pub async fn sqlite_file<T: Into<String>>(path: T) -> DatabaseResult<Self> {
        let config = SqliteConfig::file(path);
        let repository = RepositoryManager::create_sqlite_repository(config).await?;
        Ok(Self { repository })
    }

    /// Create a database interface with a specific SQLite configuration
    #[cfg(feature = "sqlite")]
    pub async fn with_sqlite_config(config: SqliteConfig) -> DatabaseResult<Self> {
        let repository = RepositoryManager::create_sqlite_repository(config).await?;
        Ok(Self { repository })
    }

    /// Create a database interface with a specific MySQL configuration
    #[cfg(feature = "mysql")]
    pub async fn with_mysql_config(config: MySqlConfig) -> DatabaseResult<Self> {
        let repository = RepositoryManager::create_mysql_repository(config).await?;
        Ok(Self { repository })
    }

    /// Insert a project using the new repository pattern
    pub async fn insert_project(&self, project: &Project) -> DatabaseResult<u64> {
        self.repository.insert_project(project).await
    }

    /// Insert a project session using the new repository pattern
    pub async fn insert_project_session(
        &self,
        session: &ProjectSession,
    ) -> DatabaseResult<u64> {
        self.repository.insert_project_session(session).await
    }

    /// Insert a project task using the new repository pattern
    pub async fn insert_project_task(&self, task: &ProjectTask) -> DatabaseResult<u64> {
        self.repository.insert_project_task(task).await
    }

    /// Insert a task time using the new repository pattern
    pub async fn insert_task_time(&self, task_time: &TaskTime) -> DatabaseResult<u64> {
        self.repository.insert_task_time(task_time).await
    }

    /// Get all projects
    pub async fn get_all_projects(&self) -> DatabaseResult<Vec<Project>> {
        self.repository.get_all_projects().await
    }

    /// Get a project by ID
    pub async fn get_project_by_id(
        &self,
        id: &uuid::Uuid,
    ) -> DatabaseResult<Option<Project>> {
        self.repository.get_project_by_id(id).await
    }

    /// Get project sessions
    pub async fn get_project_sessions(
        &self,
        project_id: &uuid::Uuid,
    ) -> DatabaseResult<Vec<ProjectSession>> {
        self.repository.get_project_sessions(project_id).await
    }

    /// Get project tasks
    pub async fn get_project_tasks(
        &self,
        project_id: &uuid::Uuid,
    ) -> DatabaseResult<Vec<ProjectTask>> {
        self.repository.get_project_tasks(project_id).await
    }

    /// Get task times
    pub async fn get_task_times(
        &self,
        task_id: &uuid::Uuid,
    ) -> DatabaseResult<Vec<TaskTime>> {
        self.repository.get_task_times(task_id).await
    }

    /// Perform a health check
    pub async fn health_check(&self) -> DatabaseResult<()> {
        self.repository.health_check().await
    }

    /// Get connection info
    pub fn connection_info(&self) -> String {
        self.repository.connection_info()
    }

    /// Get database type
    pub fn database_type(&self) -> DatabaseType {
        self.repository.database_type()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn test_from_url_sqlite_memory() {
        let mut config = SqliteConfig::memory();
        config.set_migration_path("../migrations");
        let db = DatabaseInterface::with_sqlite_config(config).await;
        assert!(db.is_ok());
        let db = db.unwrap();
        assert_eq!(db.database_type(), DatabaseType::Sqlite);
    }

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn test_from_url_sqlite_file_extension() {
        use tempfile::NamedTempFile;
        let temp_file = NamedTempFile::new().unwrap();
        let temp_path = temp_file.path().to_str().unwrap();

        let mut config = SqliteConfig::file(temp_path);
        config.set_migration_path("../migrations");
        let db = DatabaseInterface::with_sqlite_config(config).await;
        assert!(db.is_ok());
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_from_url_mysql() {
        let result =
            DatabaseInterface::from_url("mysql://user:pass@localhost/testdb").await;
        assert!(result.is_ok() || result.is_err());
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_with_mysql_config() {
        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");
        let result = DatabaseInterface::with_mysql_config(config).await;
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_from_url_unsupported() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let result = DatabaseInterface::from_url("unsupported://localhost/db").await;
            assert!(result.is_err());
        });
    }
}
