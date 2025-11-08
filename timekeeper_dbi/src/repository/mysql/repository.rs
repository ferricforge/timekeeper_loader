use async_trait::async_trait;
use sqlx::{MySql, Pool};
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

use super::{config::MySqlConfig, migration::MySqlMigration};

pub struct MySqlRepository {
    pool: Pool<MySql>,
    config: MySqlConfig,
}

impl MySqlRepository {
    pub async fn new(config: MySqlConfig) -> DatabaseResult<Self> {
        let migration = MySqlMigration::new(&config).await?;

        if config.foreign_keys_enabled() {
            sqlx::query("SET FOREIGN_KEY_CHECKS = 1;")
                .execute(migration.pool())
                .await
                .map_err(|e| {
                    DatabaseError::configuration_error(format!(
                        "Failed to enable foreign keys: {}",
                        e
                    ))
                })?;
        }

        migration.run_migrations().await?;

        Ok(Self { pool: migration.pool().clone(), config })
    }

    pub fn pool(&self) -> &Pool<MySql> {
        &self.pool
    }

    fn validate_project(&self, project: &Project) -> Result<(), ValidationError> {
        let context = format!("Project[{}]", project.project_id);

        validate_not_empty(&project.project_name, "project_name", &context)?;
        validate_non_negative_decimal(project.pay_rate, "pay_rate", &context)?;

        Ok(())
    }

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
impl DatabaseRepository for MySqlRepository {
    async fn insert_project(&self, project: &Project) -> DatabaseResult<u64> {
        self.validate_project(project).map_err(|e| {
            error!("Project validation failed: {}", e);
            DatabaseError::validation_failed(format!("Project validation failed: {}", e))
        })?;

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

        let sql = "INSERT INTO Projects (
            ProjectId,
            ProjectName,
            PayRate
        ) VALUES (?, ?, ?)
        ON DUPLICATE KEY UPDATE
            ProjectName = VALUES(ProjectName),
            PayRate = VALUES(PayRate)";

        debug!(
            project_id = ?project.project_id,
            project_name = %project.project_name,
            pay_rate = %project.pay_rate,
            "Upserting project"
        );

        let result = sqlx::query(sql)
            .bind(project.project_id.as_bytes().as_slice())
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
        self.validate_project_session(session).map_err(|e| {
            error!("Project session validation failed: {}", e);
            DatabaseError::validation_failed(format!(
                "Project session validation failed: {}",
                e
            ))
        })?;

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

        let sql = "INSERT INTO ProjectSessions (
            SessionId, ProjectId, SessionStart, SessionEnd,
            StartDate, EndDate, SessionDuration, SessionPay
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        ON DUPLICATE KEY UPDATE
            ProjectId = VALUES(ProjectId),
            SessionStart = VALUES(SessionStart),
            SessionEnd = VALUES(SessionEnd),
            StartDate = VALUES(StartDate),
            EndDate = VALUES(EndDate),
            SessionDuration = VALUES(SessionDuration),
            SessionPay = VALUES(SessionPay)";

        debug!(
            session_id = ?session.session_id,
            project_id = ?session.project_id,
            duration = session.session_duration,
            pay = %session.session_pay,
            "Upserting project session"
        );

        let result = sqlx::query(sql)
            .bind(session.session_id.as_bytes().as_slice())
            .bind(session.project_id.as_bytes().as_slice())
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

        let sql = "INSERT INTO ProjectTasks (
            TaskId, ProjectId, SessionId, TaskName, TaskDateTime,
            TaskDuration, TokenResponseId, TaskIdentifier, TaskIdentifierType
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON DUPLICATE KEY UPDATE
            ProjectId = VALUES(ProjectId),
            SessionId = VALUES(SessionId),
            TaskName = VALUES(TaskName),
            TaskDateTime = VALUES(TaskDateTime),
            TaskDuration = VALUES(TaskDuration),
            TokenResponseId = VALUES(TokenResponseId),
            TaskIdentifier = VALUES(TaskIdentifier),
            TaskIdentifierType = VALUES(TaskIdentifierType)";

        debug!(
            task_id = ?task.task_id,
            project_id = ?task.project_id,
            task_name = %task.task_name,
            "Upserting project task"
        );

        let result = sqlx::query(sql)
            .bind(task.task_id.as_bytes().as_slice())
            .bind(task.project_id.as_bytes().as_slice())
            .bind(task.session_id.as_bytes().as_slice())
            .bind::<&String>(&task.task_name)
            .bind::<chrono::NaiveDateTime>(task.task_date_time)
            .bind::<i64>(task.task_duration)
            .bind(task.token_response_id.map(|u| u.as_bytes().as_slice().to_vec()))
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

        let sql = "INSERT INTO TaskTimes (TaskId, StartTime, EndTime) VALUES (?, ?, ?)";

        debug!(
            task_id = ?task_time.task_id,
            start_time = ?task_time.start_time,
            end_time = ?task_time.end_time,
            "Inserting task time"
        );

        let result = sqlx::query(sql)
            .bind(task_time.task_id.as_bytes().as_slice())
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

    async fn get_project_by_id(&self, id: &Uuid) -> DatabaseResult<Option<Project>> {
        let sql =
            "SELECT ProjectId, ProjectName, PayRate FROM Projects WHERE ProjectId = ?";

        let result = sqlx::query_as::<_, Project>(sql)
            .bind(id.as_bytes().as_slice())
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
        WHERE ProjectId = ?
        ORDER BY SessionStart ASC";

        let result = sqlx::query_as::<_, ProjectSession>(sql)
            .bind(project_id.as_bytes().as_slice())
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
        WHERE ProjectId = ?
        ORDER BY TaskDateTime ASC";

        let result = sqlx::query_as::<_, ProjectTask>(sql)
            .bind(project_id.as_bytes().as_slice())
            .fetch_all(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result)
    }

    async fn get_task_times(&self, task_id: &Uuid) -> DatabaseResult<Vec<TaskTime>> {
        let sql = "SELECT TaskTimeId, TaskId, StartTime, EndTime
        FROM TaskTimes
        WHERE TaskId = ?
        ORDER BY StartTime ASC";

        let result = sqlx::query_as::<_, TaskTime>(sql)
            .bind(task_id.as_bytes().as_slice())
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
        let sql = "DELETE FROM Projects WHERE ProjectId = ?";

        let result = sqlx::query(sql)
            .bind(id.as_bytes().as_slice())
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_project_session(&self, id: &Uuid) -> DatabaseResult<bool> {
        let sql = "DELETE FROM ProjectSessions WHERE SessionId = ?";

        let result = sqlx::query(sql)
            .bind(id.as_bytes().as_slice())
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_project_task(&self, id: &Uuid) -> DatabaseResult<bool> {
        let sql = "DELETE FROM ProjectTasks WHERE TaskId = ?";

        let result = sqlx::query(sql)
            .bind(id.as_bytes().as_slice())
            .execute(&self.pool)
            .await
            .map_err(DatabaseError::from)?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_task_time(&self, id: u64) -> DatabaseResult<bool> {
        let sql = "DELETE FROM TaskTimes WHERE TaskTimeId = ?";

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
        format!("MySQL database (max_connections: {})", self.config.max_connections())
    }

    fn database_type(&self) -> DatabaseType {
        DatabaseType::MySql
    }
}

#[async_trait]
impl HealthCheck for MySqlRepository {
    async fn ping(&self) -> DatabaseResult<()> {
        self.health_check().await
    }

    async fn status(&self) -> DatabaseResult<ConnectionStatus> {
        let version_result: Result<String, sqlx::Error> =
            sqlx::query_scalar("SELECT VERSION()").fetch_one(&self.pool).await;

        let mut status = ConnectionStatus::new(true);

        match version_result {
            Ok(version) => {
                status = status.with_version(format!("MySQL {}", version));
            }
            Err(e) => {
                status = status.with_last_error(e.to_string());
                status.is_connected = false;
            }
        }

        let pool_size = self.pool.size() as u32;
        status = status.with_connection_count(pool_size);

        Ok(status)
    }
}

pub struct MySqlRepositoryFactory;

#[async_trait]
impl RepositoryFactory for MySqlRepositoryFactory {
    type Repository = MySqlRepository;
    type Config = MySqlConfig;

    async fn create_repository(config: Self::Config) -> DatabaseResult<Self::Repository> {
        MySqlRepository::new(config).await
    }

    fn supported_database_type() -> DatabaseType {
        DatabaseType::MySql
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mysql_repository_factory_supported_type() {
        assert_eq!(
            MySqlRepositoryFactory::supported_database_type(),
            DatabaseType::MySql
        );
    }

    #[tokio::test]
    async fn test_validate_project_empty_name() {
        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");

        let pool = sqlx::pool::PoolOptions::new().max_connections(1).connect_lazy_with(
            config
                .connection_string()
                .parse::<sqlx::mysql::MySqlConnectOptions>()
                .unwrap(),
        );

        let repo = MySqlRepository { pool, config };

        let mut project = Project {
            project_id: Uuid::new_v4(),
            project_name: "".to_string(),
            pay_rate: rust_decimal::Decimal::new(100, 0),
        };

        let result = repo.validate_project(&project);
        assert!(result.is_err());

        project.project_name = "Valid Name".to_string();
        let result = repo.validate_project(&project);
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_validate_project_session_end_before_start() {
        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");

        let pool = sqlx::pool::PoolOptions::new().max_connections(1).connect_lazy_with(
            config
                .connection_string()
                .parse::<sqlx::mysql::MySqlConnectOptions>()
                .unwrap(),
        );

        let repo = MySqlRepository { pool, config };

        let session = ProjectSession {
            session_id: Uuid::new_v4(),
            project_id: Uuid::new_v4(),
            session_start: chrono::NaiveDate::from_ymd_opt(2024, 1, 2)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
            session_end: chrono::NaiveDate::from_ymd_opt(2024, 1, 1)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap(),
            start_date: chrono::NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            end_date: chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            session_duration: 3600000,
            session_pay: rust_decimal::Decimal::new(100, 0),
        };

        let result = repo.validate_project_session(&session);
        assert!(result.is_err());
    }
}
