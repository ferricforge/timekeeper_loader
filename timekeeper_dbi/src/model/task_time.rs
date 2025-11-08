// models.rs
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[cfg(feature = "sqlite")]
use sqlx::sqlite::SqliteRow;

#[cfg(feature = "mysql")]
use sqlx::mysql::MySqlRow;

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct TaskTime {
    pub task_time_id: u64,
    pub task_id: Uuid,
    pub start_time: NaiveDateTime,
    pub end_time: NaiveDateTime,
}

#[cfg(feature = "sqlite")]
impl FromRow<'_, SqliteRow> for TaskTime {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(TaskTime {
            task_time_id: row.try_get::<i64, _>("TaskTimeId")? as u64,
            task_id: row.try_get::<Uuid, _>("TaskId")?,
            start_time: row.try_get::<NaiveDateTime, _>("StartTime")?,
            end_time: row.try_get::<NaiveDateTime, _>("EndTime")?,
        })
    }
}

#[cfg(feature = "mysql")]
impl FromRow<'_, MySqlRow> for TaskTime {
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let task_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("TaskId")?;
        let task_id = Uuid::from_slice(&task_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode { index: "TaskId".to_string(), source: Box::new(e) }
        })?;

        Ok(TaskTime {
            task_time_id: row.try_get::<i64, _>("TaskTimeId")? as u64,
            task_id,
            start_time: row.try_get::<NaiveDateTime, _>("StartTime")?,
            end_time: row.try_get::<NaiveDateTime, _>("EndTime")?,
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
            "CREATE TABLE TaskTimes (
                TaskTimeId INTEGER PRIMARY KEY AUTOINCREMENT,
                TaskId BLOB NOT NULL,
                StartTime TIMESTAMP NOT NULL,
                EndTime TIMESTAMP NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        let task_id = Uuid::new_v4();
        let start_time =
            NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let end_time =
            NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(10, 0, 0).unwrap();

        sqlx::query(
            "INSERT INTO TaskTimes (TaskId, StartTime, EndTime) VALUES (?, ?, ?)",
        )
        .bind(task_id)
        .bind(start_time)
        .bind(end_time)
        .execute(&pool)
        .await
        .unwrap();

        let row = sqlx::query("SELECT * FROM TaskTimes").fetch_one(&pool).await.unwrap();

        let task_time = TaskTime::from_row(&row).unwrap();

        assert_eq!(task_time.task_time_id, 1);
        assert_eq!(task_time.task_id, task_id);
        assert_eq!(task_time.start_time, start_time);
        assert_eq!(task_time.end_time, end_time);
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_from_row_mysql() {
        let database_url = std::env::var("TEST_MYSQL_URL")
            .unwrap_or_else(|_| "mysql://root:password@localhost/test_db".to_string());

        if let Ok(pool) = sqlx::MySqlPool::connect(&database_url).await {
            sqlx::query("DROP TABLE IF EXISTS test_task_times").execute(&pool).await.ok();

            sqlx::query(
                "CREATE TABLE test_task_times (
                    TaskTimeId BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
                    TaskId BINARY(16) NOT NULL,
                    StartTime DATETIME NOT NULL,
                    EndTime DATETIME NOT NULL
                )",
            )
            .execute(&pool)
            .await
            .unwrap();

            let task_id = Uuid::new_v4();
            let start_time = NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap();
            let end_time = NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap();

            sqlx::query("INSERT INTO test_task_times (TaskId, StartTime, EndTime) VALUES (?, ?, ?)")
                .bind(task_id.as_bytes().as_slice())
                .bind(start_time)
                .bind(end_time)
                .execute(&pool)
                .await
                .unwrap();

            let row = sqlx::query("SELECT * FROM test_task_times")
                .fetch_one(&pool)
                .await
                .unwrap();

            let task_time = TaskTime::from_row(&row).unwrap();

            assert_eq!(task_time.task_time_id, 1);
            assert_eq!(task_time.task_id, task_id);
            assert_eq!(task_time.start_time, start_time);
            assert_eq!(task_time.end_time, end_time);

            sqlx::query("DROP TABLE test_task_times").execute(&pool).await.ok();
        }
    }
}
