// repository/sqlite/repository.rs
use async_trait::async_trait;
use sqlx::{Pool, Sqlite};
use tracing::{debug, error};
use uuid::Uuid;

use crate::{
    model::{
        project::Project, project_session::ProjectSession, project_task::ProjectTask,
        task_time::TaskTime,
    },
    repository::{
        config::{DatabaseConfig, DatabaseType},
        error::{DatabaseError, DatabaseResult},
        traits::{
            ConnectionStatus, DatabaseMigration, DatabaseRepository, HealthCheck,
            RepositoryFactory,
        },
    },
    validation::{
        ValidationError, decimal_to_f64, validate_non_negative_decimal,
        validate_non_negative_i64, validate_not_empty,
    },
};

use super::{config::SqliteConfig, migration::SqliteMigration};

/// SQLite implementation of DatabaseRepository
pub struct SqliteRepository {
    pool: Pool<Sqlite>,
    config: SqliteConfig,
}

impl SqliteRepository {
    /// Create a new SQLite repository
    pub async fn new(config: SqliteConfig) -> DatabaseResult<Self> {
        // Create migration manager and run migrations
        let migration = SqliteMigration::new(&config).await?;

        // Configure SQLite pragmas
        if config.foreign_keys_enabled() {
            sqlx::query("PRAGMA foreign_keys = ON;")
                .execute(migration.pool())
                .await
                .map_err(|e| {
                    DatabaseError::configuration_error(format!(
                        "Failed to enable foreign keys: {}",
                        e
                    ))
                })?;
        }

        sqlx::query(&format!("PRAGMA journal_mode = {};", config.journal_mode()))
            .execute(migration.pool())
            .await
            .map_err(|e| {
                DatabaseError::configuration_error(format!(
                    "Failed to set journal mode: {}",
                    e
                ))
            })?;

        // Run migrations
        migration.run_migrations().await?;

        Ok(Self { pool: migration.pool().clone(), config })
    }

    /// Get the connection pool
    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    /// Validate a project before database operations
    fn validate_project(&self, project: &Project) -> Result<(), ValidationError> {
        let context = format!("Project[{}]", project.project_id);

        validate_not_empty(&project.project_name, "project_name", &context)?;
        validate_non_negative_decimal(project.pay_rate, "pay_rate", &context)?;

        Ok(())
    }

    /// Validate a project session before database operations
    fn validate_project_session(
        &self,
        session: &ProjectSession,
    ) -> Result<(), ValidationError> {
        let context = format!("ProjectSession[{}]", session.session_id);

        if session.session_end < session.session_start {
            let error_msg = "Session end time cannot be before start time";
            error!(
                context = context,
                session_start = ?session.session_start,
                session_end = ?session.session_end,
                "{}",
                error_msg
            );
            return Err(ValidationError::Validation { message: error_msg.to_string() });
        }

        validate_non_negative_i64(
            session.session_duration,
            "session_duration",
            &context,
        )?;
        validate_non_negative_decimal(session.session_pay, "session_pay", &context)?;

        Ok(())
    }
}

#[async_trait]
impl DatabaseRepository for SqliteRepository {
    async fn insert_project(&self, project: &Project) -> DatabaseResult<u64> {
        // Validate the project first
        self.validate_project(project).map_err(|e| {
            error!("Project validation failed: {}", e);
            DatabaseError::validation_failed(format!("Project validation failed: {}", e))
        })?;

        // Convert pay_rate to f64 safely
        let context = format!("Project[{}]", project.project_id);
        let pay_rate_f64 = decimal_to_f64(project.pay_rate, "pay_rate", &context)
            .map_err(|e| {
                DatabaseError::validation_failed(format!(
                    "Pay rate conversion failed: {}",
                    e
                ))
            })?;

        let mut tx = self.pool.begin().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to begin transaction: {}",
                e
            ))
        })?;

        // UPSERT using INSERT ... ON CONFLICT ... DO UPDATE
        let sql = "INSERT INTO Projects (
            ProjectId,
            ProjectName,
            PayRate
        ) VALUES (?1, ?2, ?3)
        ON CONFLICT(ProjectId) DO UPDATE SET
            ProjectName = excluded.ProjectName,
            PayRate = excluded.PayRate";

        debug!(
            project_id = ?project.project_id,
            project_name = %project.project_name,
            pay_rate = %project.pay_rate,
            "Upserting project"
        );

        let result = sqlx::query(sql)
            .bind::<Uuid>(project.project_id)
            .bind::<&String>(&project.project_name)
            .bind::<f64>(pay_rate_f64)
            .execute(&mut *tx)
            .await
            .map_err(DatabaseError::from)?;

        tx.commit().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to commit transaction: {}",
                e
            ))
        })?;

        debug!(
            project_id = ?project.project_id,
            rows_affected = result.rows_affected(),
            "Successfully upserted project"
        );

        Ok(result.rows_affected())
    }

    async fn insert_project_session(
        &self,
        session: &ProjectSession,
    ) -> DatabaseResult<u64> {
        // Validate the session first
        self.validate_project_session(session).map_err(|e| {
            error!("Project session validation failed: {}", e);
            DatabaseError::validation_failed(format!(
                "Project session validation failed: {}",
                e
            ))
        })?;

        // Convert session_pay to f64 safely
        let context = format!("ProjectSession[{}]", session.session_id);
        let session_pay_f64 =
            decimal_to_f64(session.session_pay, "session_pay", &context).map_err(
                |e| {
                    DatabaseError::validation_failed(format!(
                        "Session pay conversion failed: {}",
                        e
                    ))
                },
            )?;

        let mut tx = self.pool.begin().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to begin transaction: {}",
                e
            ))
        })?;

        // UPSERT using INSERT ... ON CONFLICT ... DO UPDATE
        let sql = "INSERT INTO ProjectSessions (
            SessionId, ProjectId, SessionStart, SessionEnd,
            StartDate, EndDate, SessionDuration, SessionPay
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT(SessionId) DO UPDATE SET
            ProjectId = excluded.ProjectId,
            SessionStart = excluded.SessionStart,
            SessionEnd = excluded.SessionEnd,
            StartDate = excluded.StartDate,
            EndDate = excluded.EndDate,
            SessionDuration = excluded.SessionDuration,
            SessionPay = excluded.SessionPay";

        debug!(
            session_id = ?session.session_id,
            project_id = ?session.project_id,
            duration = session.session_duration,
            pay = %session.session_pay,
            "Upserting project session"
        );

        let result = sqlx::query(sql)
            .bind::<Uuid>(session.session_id)
            .bind::<Uuid>(session.project_id)
            .bind::<chrono::NaiveDateTime>(session.session_start)
            .bind::<chrono::NaiveDateTime>(session.session_end)
            .bind::<chrono::NaiveDate>(session.start_date)
            .bind::<chrono::NaiveDate>(session.end_date)
            .bind::<i64>(session.session_duration)
            .bind::<f64>(session_pay_f64)
            .execute(&mut *tx)
            .await
            .map_err(DatabaseError::from)?;

        tx.commit().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to commit transaction: {}",
                e
            ))
        })?;

        debug!(
            session_id = ?session.session_id,
            rows_affected = result.rows_affected(),
            "Successfully upserted project session"
        );

        Ok(result.rows_affected())
    }

    async fn insert_project_task(&self, task: &ProjectTask) -> DatabaseResult<u64> {
        // Add validation for project task if needed
        if task.task_name.trim().is_empty() {
            let error_msg = "Task name cannot be empty";
            error!(task_id = ?task.task_id, "{}", error_msg);
            return Err(DatabaseError::validation_failed(error_msg.to_string()));
        }

        if task.task_duration < 0 {
            let error_msg = "Task duration cannot be negative";
            error!(
                task_id = ?task.task_id,
                duration = task.task_duration,
                "{}",
                error_msg
            );
            return Err(DatabaseError::validation_failed(error_msg.to_string()));
        }

        let mut tx = self.pool.begin().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to begin transaction: {}",
                e
            ))
        })?;

        // UPSERT for project tasks
        let sql = "INSERT INTO ProjectTasks (
            TaskId, ProjectId, SessionId, TaskName, TaskDateTime,
            TaskDuration, TokenResponseId, TaskIdentifier, TaskIdentifierType
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(TaskId) DO UPDATE SET
            ProjectId = excluded.ProjectId,
            SessionId = excluded.SessionId,
            TaskName = excluded.TaskName,
            TaskDateTime = excluded.TaskDateTime,
            TaskDuration = excluded.TaskDuration,
            TokenResponseId = excluded.TokenResponseId,
            TaskIdentifier = excluded.TaskIdentifier,
            TaskIdentifierType = excluded.TaskIdentifierType";

        debug!(
            task_id = ?task.task_id,
            project_id = ?task.project_id,
            task_name = %task.task_name,
            "Upserting project task"
        );

        let result = sqlx::query(sql)
            .bind::<Uuid>(task.task_id)
            .bind::<Uuid>(task.project_id)
            .bind::<Uuid>(task.session_id)
            .bind::<&String>(&task.task_name)
            .bind::<chrono::NaiveDateTime>(task.task_date_time)
            .bind::<i64>(task.task_duration)
            .bind::<Option<Uuid>>(task.token_response_id)
            .bind::<Option<&String>>(task.task_identifier.as_ref())
            .bind::<Option<&String>>(task.task_identifier_type.as_ref())
            .execute(&mut *tx)
            .await
            .map_err(DatabaseError::from)?;

        tx.commit().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to commit transaction: {}",
                e
            ))
        })?;

        debug!(
            task_id = ?task.task_id,
            rows_affected = result.rows_affected(),
            "Successfully upserted project task"
        );

        Ok(result.rows_affected())
    }

    async fn insert_task_time(&self, task_time: &TaskTime) -> DatabaseResult<u64> {
        // Validate task time
        if task_time.end_time < task_time.start_time {
            let error_msg = "End time cannot be before start time";
            error!(
                task_id = ?task_time.task_id,
                start_time = ?task_time.start_time,
                end_time = ?task_time.end_time,
                "{}",
                error_msg
            );
            return Err(DatabaseError::validation_failed(error_msg.to_string()));
        }

        let mut tx = self.pool.begin().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to begin transaction: {}",
                e
            ))
        })?;

        // Note: Assuming TaskTimeId is auto-increment, so we can't do UPSERT easily
        // You might want to add a unique constraint on (TaskId, StartTime, EndTime)
        // if you want upsert behavior here too
        let sql =
            "INSERT INTO TaskTimes (TaskId, StartTime, EndTime) VALUES (?1, ?2, ?3)";

        debug!(
            task_id = ?task_time.task_id,
            start_time = ?task_time.start_time,
            end_time = ?task_time.end_time,
            "Inserting task time"
        );

        let result = sqlx::query(sql)
            .bind::<Uuid>(task_time.task_id)
            .bind::<chrono::NaiveDateTime>(task_time.start_time)
            .bind::<chrono::NaiveDateTime>(task_time.end_time)
            .execute(&mut *tx)
            .await
            .map_err(DatabaseError::from)?;

        tx.commit().await.map_err(|e| {
            DatabaseError::transaction_failed(format!(
                "Failed to commit transaction: {}",
                e
            ))
        })?;

        debug!(
            task_id = ?task_time.task_id,
            rows_affected = result.rows_affected(),
            "Successfully inserted task time"
        );

        Ok(result.rows_affected())
    }

    // ... rest of the methods remain the same ...
    async fn get_project_by_id(&self, id: &Uuid) -> DatabaseResult<Option<Project>> {
        let sql =
            "SELECT ProjectId, ProjectName, PayRate FROM Projects WHERE ProjectId = ?1";

        let result = sqlx::query_as::<_, Project>(sql)
            .bind::<Uuid>(*id)
            .fetch_optional(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn get_all_projects(&self) -> DatabaseResult<Vec<Project>> {
        let sql = "SELECT ProjectId, ProjectName, PayRate FROM Projects ORDER BY ProjectName ASC";

        let result = sqlx::query_as::<_, Project>(sql)
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn get_project_sessions(
        &self,
        project_id: &Uuid,
    ) -> DatabaseResult<Vec<ProjectSession>> {
        let sql = "SELECT
            SessionId, ProjectId, SessionStart, SessionEnd,
            StartDate, EndDate, SessionDuration, SessionPay
        FROM ProjectSessions
        WHERE ProjectId = ?1
        ORDER BY SessionStart ASC";

        let result = sqlx::query_as::<_, ProjectSession>(sql)
            .bind::<Uuid>(*project_id)
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn get_project_tasks(
        &self,
        project_id: &Uuid,
    ) -> DatabaseResult<Vec<ProjectTask>> {
        let sql = "SELECT
            TaskId, ProjectId, SessionId, TaskName, TaskDateTime,
            TaskDuration, TokenResponseId, TaskIdentifier, TaskIdentifierType
        FROM ProjectTasks
        WHERE ProjectId = ?1
        ORDER BY TaskDateTime ASC";

        let result = sqlx::query_as::<_, ProjectTask>(sql)
            .bind::<Uuid>(*project_id)
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn get_task_times(&self, task_id: &Uuid) -> DatabaseResult<Vec<TaskTime>> {
        let sql = "SELECT TaskTimeId, TaskId, StartTime, EndTime
        FROM TaskTimes
        WHERE TaskId = ?1
        ORDER BY StartTime ASC";

        let result = sqlx::query_as::<_, TaskTime>(sql)
            .bind::<Uuid>(*task_id)
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn insert_projects_batch(
        &self,
        projects: &[Project],
    ) -> DatabaseResult<Vec<u64>> {
        let mut results = Vec::with_capacity(projects.len());

        for project in projects {
            let result = self.insert_project(project).await?;
            results.push(result);
        }

        Ok(results)
    }

    async fn delete_project(&self, id: &Uuid) -> DatabaseResult<bool> {
        let sql = "DELETE FROM Projects WHERE ProjectId = ?1";

        let result = sqlx::query(sql)
            .bind::<Uuid>(*id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_project_session(&self, id: &Uuid) -> DatabaseResult<bool> {
        let sql = "DELETE FROM ProjectSessions WHERE SessionId = ?1";

        let result = sqlx::query(sql)
            .bind::<Uuid>(*id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_project_task(&self, id: &Uuid) -> DatabaseResult<bool> {
        let sql = "DELETE FROM ProjectTasks WHERE TaskId = ?1";

        let result = sqlx::query(sql)
            .bind::<Uuid>(*id)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_task_time(&self, id: u64) -> DatabaseResult<bool> {
        let sql = "DELETE FROM TaskTimes WHERE TaskTimeId = ?1";

        let result = sqlx::query(sql)
            .bind::<i64>(id as i64)
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn health_check(&self) -> DatabaseResult<()> {
        sqlx::query("SELECT 1").fetch_one(&self.pool).await.map_err(|e| {
            DatabaseError::connection_failed(format!("Health check failed: {}", e))
        })?;

        Ok(())
    }

    fn connection_info(&self) -> String {
        format!(
            "SQLite database at: {} (max_connections: {})",
            self.config.connection_string(),
            self.config.max_connections()
        )
    }

    fn database_type(&self) -> DatabaseType {
        DatabaseType::Sqlite
    }
}

// ... rest of the impl blocks remain the same ...
#[async_trait]
impl HealthCheck for SqliteRepository {
    async fn ping(&self) -> DatabaseResult<()> {
        self.health_check().await
    }

    async fn status(&self) -> DatabaseResult<ConnectionStatus> {
        let version_result: Result<String, sqlx::Error> =
            sqlx::query_scalar("SELECT sqlite_version()").fetch_one(&self.pool).await;

        let mut status = ConnectionStatus::new(true);

        match version_result {
            Ok(version) => {
                status = status.with_version(format!("SQLite {}", version));
            }
            Err(e) => {
                status = status.with_last_error(e.to_string());
                status.is_connected = false;
            }
        }

        status = status.with_connection_count(1);

        Ok(status)
    }
}

/// Factory for creating SQLite repositories
pub struct SqliteRepositoryFactory;

#[async_trait]
impl RepositoryFactory for SqliteRepositoryFactory {
    type Repository = SqliteRepository;
    type Config = SqliteConfig;

    async fn create_repository(config: Self::Config) -> DatabaseResult<Self::Repository> {
        SqliteRepository::new(config).await
    }

    fn supported_database_type() -> DatabaseType {
        DatabaseType::Sqlite
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::make_uuid;
    use rust_decimal::Decimal;

    async fn create_test_repository() -> SqliteRepository {
        let mut config = SqliteConfig::memory();
        config.set_migration_path("../migrations");
        SqliteRepository::new(config).await.unwrap()
    }

    fn create_test_project() -> Project {
        Project {
            project_id: make_uuid(&"test_project".to_string()),
            project_name: "Test Project".to_string(),
            pay_rate: Decimal::new(4000, 2), // 40.00
        }
    }

    #[tokio::test]
    async fn test_repository_creation() {
        let repo = create_test_repository().await;
        assert_eq!(repo.database_type(), DatabaseType::Sqlite);
    }

    #[tokio::test]
    async fn test_health_check() {
        let repo = create_test_repository().await;
        let result = repo.health_check().await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_connection_status() {
        let repo = create_test_repository().await;
        let status = repo.status().await.unwrap();
        assert!(status.is_connected);
        assert!(status.database_version.is_some());
    }

    #[tokio::test]
    async fn test_insert_and_get_project() {
        let repo = create_test_repository().await;
        let project = create_test_project();

        // Insert project
        let result = repo.insert_project(&project).await.unwrap();
        assert_eq!(result, 1);

        // Get project by ID
        let retrieved = repo.get_project_by_id(&project.project_id).await.unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().project_name, project.project_name);

        // Get all projects
        let all_projects = repo.get_all_projects().await.unwrap();
        assert_eq!(all_projects.len(), 1);
        assert_eq!(all_projects[0].project_name, project.project_name);
    }

    #[tokio::test]
    async fn test_delete_project() {
        let repo = create_test_repository().await;
        let project = create_test_project();

        // Insert and then delete
        repo.insert_project(&project).await.unwrap();
        let deleted = repo.delete_project(&project.project_id).await.unwrap();
        assert!(deleted);

        // Verify it's gone
        let retrieved = repo.get_project_by_id(&project.project_id).await.unwrap();
        assert!(retrieved.is_none());
    }
}
