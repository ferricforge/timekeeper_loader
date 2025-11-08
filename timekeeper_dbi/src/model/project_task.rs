// models.rs
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[cfg(feature = "sqlite")]
use sqlx::sqlite::SqliteRow;

#[cfg(feature = "mysql")]
use sqlx::mysql::MySqlRow;

/// ProjectTask model - represents a task within a project or session
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct ProjectTask {
    pub task_id: Uuid,
    pub project_id: Uuid,
    pub session_id: Uuid,
    pub task_name: String,
    pub task_date_time: NaiveDateTime,
    pub task_duration: i64,
    pub token_response_id: Option<Uuid>,
    pub task_identifier: Option<String>,
    pub task_identifier_type: Option<String>,
}

#[cfg(feature = "sqlite")]
impl FromRow<'_, SqliteRow> for ProjectTask {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(ProjectTask {
            task_id: row.try_get::<Uuid, _>("TaskId")?,
            project_id: row.try_get::<Uuid, _>("ProjectId")?,
            session_id: row.try_get::<Uuid, _>("SessionId")?,
            task_name: row.try_get::<String, _>("TaskName")?,
            task_date_time: row.try_get::<NaiveDateTime, _>("TaskDateTime")?,
            task_duration: row.try_get::<i64, _>("TaskDuration")?,
            token_response_id: row.try_get::<Option<Uuid>, _>("TokenResponseId")?,
            task_identifier: row.try_get::<Option<String>, _>("TaskIdentifier")?,
            task_identifier_type: row
                .try_get::<Option<String>, _>("TaskIdentifierType")?,
        })
    }
}

#[cfg(feature = "mysql")]
impl FromRow<'_, MySqlRow> for ProjectTask {
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let task_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("TaskId")?;
        let task_id = Uuid::from_slice(&task_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode { index: "TaskId".to_string(), source: Box::new(e) }
        })?;

        let project_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("ProjectId")?;
        let project_id = Uuid::from_slice(&project_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode {
                index: "ProjectId".to_string(),
                source: Box::new(e),
            }
        })?;

        let session_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("SessionId")?;
        let session_id = Uuid::from_slice(&session_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode {
                index: "SessionId".to_string(),
                source: Box::new(e),
            }
        })?;

        let token_response_id = if let Ok(token_bytes) =
            row.try_get::<Option<Vec<u8>>, _>("TokenResponseId")
        {
            token_bytes.and_then(|bytes| Uuid::from_slice(&bytes).ok())
        } else {
            None
        };

        Ok(ProjectTask {
            task_id,
            project_id,
            session_id,
            task_name: row.try_get::<String, _>("TaskName")?,
            task_date_time: row.try_get::<NaiveDateTime, _>("TaskDateTime")?,
            task_duration: row.try_get::<i64, _>("TaskDuration")?,
            token_response_id,
            task_identifier: row.try_get::<Option<String>, _>("TaskIdentifier")?,
            task_identifier_type: row
                .try_get::<Option<String>, _>("TaskIdentifierType")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn test_from_row_sqlite() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();

        sqlx::query(
            "CREATE TABLE ProjectTasks (
                TaskId BLOB NOT NULL,
                ProjectId BLOB NOT NULL,
                SessionId BLOB NOT NULL,
                TaskName TEXT NOT NULL,
                TaskDateTime TIMESTAMP NOT NULL,
                TaskDuration INTEGER NOT NULL,
                TokenResponseId BLOB NULL,
                TaskIdentifier TEXT NULL,
                TaskIdentifierType TEXT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        let task_id = Uuid::new_v4();
        let project_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();
        let token_id = Uuid::new_v4();
        let task_name = "Test Task";
        let task_datetime =
            NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(10, 30, 0).unwrap();
        let duration = 3600000i64;
        let task_identifier = "TASK-001";
        let task_id_type = "TaskId";

        sqlx::query(
            "INSERT INTO ProjectTasks
            (TaskId, ProjectId, SessionId, TaskName, TaskDateTime, TaskDuration,
             TokenResponseId, TaskIdentifier, TaskIdentifierType)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(task_id)
        .bind(project_id)
        .bind(session_id)
        .bind(task_name)
        .bind(task_datetime)
        .bind(duration)
        .bind(Some(token_id))
        .bind(Some(task_identifier))
        .bind(Some(task_id_type))
        .execute(&pool)
        .await
        .unwrap();

        let row =
            sqlx::query("SELECT * FROM ProjectTasks").fetch_one(&pool).await.unwrap();

        let task = ProjectTask::from_row(&row).unwrap();

        assert_eq!(task.task_id, task_id);
        assert_eq!(task.project_id, project_id);
        assert_eq!(task.session_id, session_id);
        assert_eq!(task.task_name, task_name);
        assert_eq!(task.task_date_time, task_datetime);
        assert_eq!(task.task_duration, duration);
        assert_eq!(task.token_response_id, Some(token_id));
        assert_eq!(task.task_identifier, Some(task_identifier.to_string()));
        assert_eq!(task.task_identifier_type, Some(task_id_type.to_string()));
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_from_row_mysql() {
        let database_url = std::env::var("TEST_MYSQL_URL")
            .unwrap_or_else(|_| "mysql://root:password@localhost/test_db".to_string());

        if let Ok(pool) = sqlx::MySqlPool::connect(&database_url).await {
            sqlx::query("DROP TABLE IF EXISTS test_tasks").execute(&pool).await.ok();

            sqlx::query(
                "CREATE TABLE test_tasks (
                    TaskId BINARY(16) NOT NULL,
                    ProjectId BINARY(16) NOT NULL,
                    SessionId BINARY(16) NOT NULL,
                    TaskName VARCHAR(255) NOT NULL,
                    TaskDateTime DATETIME NOT NULL,
                    TaskDuration BIGINT NOT NULL,
                    TokenResponseId BINARY(16) NULL,
                    TaskIdentifier VARCHAR(255) NULL,
                    TaskIdentifierType VARCHAR(50) NULL
                )",
            )
            .execute(&pool)
            .await
            .unwrap();

            let task_id = Uuid::new_v4();
            let project_id = Uuid::new_v4();
            let session_id = Uuid::new_v4();
            let token_id = Uuid::new_v4();
            let task_name = "Test Task";
            let task_datetime = NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(10, 30, 0)
                .unwrap();
            let duration = 3600000i64;
            let task_identifier = "TASK-001";
            let task_id_type = "TaskId";

            sqlx::query(
                "INSERT INTO test_tasks
                (TaskId, ProjectId, SessionId, TaskName, TaskDateTime, TaskDuration,
                 TokenResponseId, TaskIdentifier, TaskIdentifierType)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(task_id.as_bytes().as_slice())
            .bind(project_id.as_bytes().as_slice())
            .bind(session_id.as_bytes().as_slice())
            .bind(task_name)
            .bind(task_datetime)
            .bind(duration)
            .bind(Some(token_id.as_bytes().as_slice().to_vec()))
            .bind(Some(task_identifier))
            .bind(Some(task_id_type))
            .execute(&pool)
            .await
            .unwrap();

            let row =
                sqlx::query("SELECT * FROM test_tasks").fetch_one(&pool).await.unwrap();

            let task = ProjectTask::from_row(&row).unwrap();

            assert_eq!(task.task_id, task_id);
            assert_eq!(task.project_id, project_id);
            assert_eq!(task.session_id, session_id);
            assert_eq!(task.task_name, task_name);
            assert_eq!(task.task_date_time, task_datetime);
            assert_eq!(task.task_duration, duration);
            assert_eq!(task.token_response_id, Some(token_id));
            assert_eq!(task.task_identifier, Some(task_identifier.to_string()));
            assert_eq!(task.task_identifier_type, Some(task_id_type.to_string()));

            sqlx::query("DROP TABLE test_tasks").execute(&pool).await.ok();
        }
    }
}
