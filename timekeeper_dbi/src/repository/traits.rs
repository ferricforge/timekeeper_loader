use async_trait::async_trait;
use chrono::NaiveDateTime;
use uuid::Uuid;

use super::error::DatabaseResult;
use crate::model::{
    project::Project, project_session::ProjectSession, project_task::ProjectTask,
    task_time::TaskTime,
};

/// Migration status information
#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStatus {
    pub version: String,
    pub description: String,
    pub applied_at: Option<NaiveDateTime>,
    pub is_applied: bool,
}

/// Database migration trait for schema management
#[async_trait]
pub trait DatabaseMigration: Send + Sync {
    /// Run all pending migrations
    async fn run_migrations(&self) -> DatabaseResult<()>;

    /// Get the status of all migrations
    async fn get_migration_status(&self) -> DatabaseResult<Vec<MigrationStatus>>;

    /// Rollback to a specific migration version
    async fn rollback_migration(&self, version: &str) -> DatabaseResult<()>;

    /// Check if migrations are current
    async fn is_current(&self) -> DatabaseResult<bool>;
}

/// Main database repository trait for CRUD operations
#[async_trait]
pub trait DatabaseRepository: Send + Sync {
    /// Insert a project into the database
    async fn insert_project(&self, project: &Project) -> DatabaseResult<u64>;

    /// Insert a project session into the database
    async fn insert_project_session(
        &self,
        session: &ProjectSession,
    ) -> DatabaseResult<u64>;

    /// Insert a project task into the database
    async fn insert_project_task(&self, task: &ProjectTask) -> DatabaseResult<u64>;

    /// Insert a task time entry into the database
    async fn insert_task_time(&self, task_time: &TaskTime) -> DatabaseResult<u64>;

    /// Get a project by its ID
    async fn get_project_by_id(&self, id: &Uuid) -> DatabaseResult<Option<Project>>;

    /// Get all projects from the database
    async fn get_all_projects(&self) -> DatabaseResult<Vec<Project>>;

    /// Get all project sessions for a specific project
    async fn get_project_sessions(
        &self,
        project_id: &Uuid,
    ) -> DatabaseResult<Vec<ProjectSession>>;

    /// Get all project tasks for a specific project
    async fn get_project_tasks(
        &self,
        project_id: &Uuid,
    ) -> DatabaseResult<Vec<ProjectTask>>;

    /// Get all task times for a specific task
    async fn get_task_times(&self, task_id: &Uuid) -> DatabaseResult<Vec<TaskTime>>;

    /// Insert multiple projects in a batch operation
    async fn insert_projects_batch(
        &self,
        projects: &[Project],
    ) -> DatabaseResult<Vec<u64>>;

    /// Delete a project by its ID
    async fn delete_project(&self, id: &Uuid) -> DatabaseResult<bool>;

    /// Delete a project session by its ID
    async fn delete_project_session(&self, id: &Uuid) -> DatabaseResult<bool>;

    /// Delete a project task by its ID
    async fn delete_project_task(&self, id: &Uuid) -> DatabaseResult<bool>;

    /// Delete a task time entry by its ID
    async fn delete_task_time(&self, id: u64) -> DatabaseResult<bool>;

    /// Perform a health check on the database connection
    async fn health_check(&self) -> DatabaseResult<()>;

    /// Get connection information
    fn connection_info(&self) -> String;

    /// Get the database type
    fn database_type(&self) -> super::config::DatabaseType;
}

/// Repository factory trait for creating database repositories
#[async_trait]
pub trait RepositoryFactory: Send + Sync {
    type Repository: DatabaseRepository;
    type Config: super::config::DatabaseConfig;

    /// Create a new repository instance with the given configuration
    async fn create_repository(config: Self::Config) -> DatabaseResult<Self::Repository>;

    /// Get the supported database type for this factory
    fn supported_database_type() -> super::config::DatabaseType;
}

/// Trait for database connection health checking
#[async_trait]
pub trait HealthCheck: Send + Sync {
    /// Perform a basic health check
    async fn ping(&self) -> DatabaseResult<()>;

    /// Get detailed connection status
    async fn status(&self) -> DatabaseResult<ConnectionStatus>;
}

/// Connection status information
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionStatus {
    pub is_connected: bool,
    pub database_version: Option<String>,
    pub connection_count: Option<u32>,
    pub last_error: Option<String>,
}

impl ConnectionStatus {
    /// Create a new connection status
    pub fn new(is_connected: bool) -> Self {
        Self {
            is_connected,
            database_version: None,
            connection_count: None,
            last_error: None,
        }
    }

    /// Set the database version
    pub fn with_version<T: Into<String>>(mut self, version: T) -> Self {
        self.database_version = Some(version.into());
        self
    }

    /// Set the connection count
    pub fn with_connection_count(mut self, count: u32) -> Self {
        self.connection_count = Some(count);
        self
    }

    /// Set the last error
    pub fn with_last_error<T: Into<String>>(mut self, error: T) -> Self {
        self.last_error = Some(error.into());
        self
    }
}
