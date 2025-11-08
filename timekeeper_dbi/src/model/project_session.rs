// project_session.rs
use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[cfg(feature = "sqlite")]
use sqlx::sqlite::SqliteRow;

#[cfg(feature = "mysql")]
use sqlx::mysql::MySqlRow;

/// ProjectSession model - represents a continuous work session within a project
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct ProjectSession {
    pub session_id: Uuid,
    pub project_id: Uuid,
    pub session_start: NaiveDateTime,
    pub session_end: NaiveDateTime,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub session_duration: i64,
    pub session_pay: Decimal,
}

#[cfg(feature = "sqlite")]
impl FromRow<'_, SqliteRow> for ProjectSession {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(ProjectSession {
            session_id: row.try_get::<Uuid, _>("SessionId")?,
            project_id: row.try_get::<Uuid, _>("ProjectId")?,
            session_start: row.try_get::<NaiveDateTime, _>("SessionStart")?,
            session_end: row.try_get::<NaiveDateTime, _>("SessionEnd")?,
            start_date: row.try_get::<NaiveDate, _>("StartDate")?,
            end_date: row.try_get::<NaiveDate, _>("EndDate")?,
            session_duration: row.try_get::<i64, _>("SessionDuration")?,
            session_pay: {
                let session_pay_f64: f64 = row.try_get::<f64, _>("SessionPay")?;
                Decimal::try_from(session_pay_f64).map_err(|e| {
                    sqlx::Error::ColumnDecode {
                        index: "SessionPay".to_string(),
                        source: Box::new(e),
                    }
                })?
            },
        })
    }
}

#[cfg(feature = "mysql")]
impl FromRow<'_, MySqlRow> for ProjectSession {
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let session_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("SessionId")?;
        let session_id = Uuid::from_slice(&session_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode {
                index: "SessionId".to_string(),
                source: Box::new(e),
            }
        })?;

        let project_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("ProjectId")?;
        let project_id = Uuid::from_slice(&project_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode {
                index: "ProjectId".to_string(),
                source: Box::new(e),
            }
        })?;

        Ok(ProjectSession {
            session_id,
            project_id,
            session_start: row.try_get::<NaiveDateTime, _>("SessionStart")?,
            session_end: row.try_get::<NaiveDateTime, _>("SessionEnd")?,
            start_date: row.try_get::<NaiveDate, _>("StartDate")?,
            end_date: row.try_get::<NaiveDate, _>("EndDate")?,
            session_duration: row.try_get::<i64, _>("SessionDuration")?,
            session_pay: {
                let session_pay_f64: f64 = row.try_get::<f64, _>("SessionPay")?;
                Decimal::try_from(session_pay_f64).map_err(|e| {
                    sqlx::Error::ColumnDecode {
                        index: "SessionPay".to_string(),
                        source: Box::new(e),
                    }
                })?
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use rust_decimal::Decimal;

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn test_from_row_sqlite() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();

        sqlx::query(
            "CREATE TABLE ProjectSessions (
                SessionId BLOB NOT NULL,
                ProjectId BLOB NOT NULL,
                SessionStart TIMESTAMP NOT NULL,
                SessionEnd TIMESTAMP NOT NULL,
                StartDate DATE NOT NULL,
                EndDate DATE NOT NULL,
                SessionDuration INTEGER NOT NULL,
                SessionPay REAL NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        let session_id = Uuid::new_v4();
        let project_id = Uuid::new_v4();
        let session_start =
            NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let session_end =
            NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(17, 30, 0).unwrap();
        let start_date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let end_date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let duration = 30600000i64;
        let pay = 340.0;

        sqlx::query(
            "INSERT INTO ProjectSessions
            (SessionId, ProjectId, SessionStart, SessionEnd, StartDate, EndDate, SessionDuration, SessionPay)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(session_id)
        .bind(project_id)
        .bind(session_start)
        .bind(session_end)
        .bind(start_date)
        .bind(end_date)
        .bind(duration)
        .bind(pay)
        .execute(&pool)
        .await
        .unwrap();

        let row =
            sqlx::query("SELECT * FROM ProjectSessions").fetch_one(&pool).await.unwrap();

        let session = ProjectSession::from_row(&row).unwrap();

        assert_eq!(session.session_id, session_id);
        assert_eq!(session.project_id, project_id);
        assert_eq!(session.session_start, session_start);
        assert_eq!(session.session_end, session_end);
        assert_eq!(session.start_date, start_date);
        assert_eq!(session.end_date, end_date);
        assert_eq!(session.session_duration, duration);
        assert_eq!(session.session_pay, Decimal::try_from(pay).unwrap());
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_from_row_mysql() {
        let database_url = std::env::var("TEST_MYSQL_URL")
            .unwrap_or_else(|_| "mysql://root:password@localhost/test_db".to_string());

        if let Ok(pool) = sqlx::MySqlPool::connect(&database_url).await {
            sqlx::query("DROP TABLE IF EXISTS test_sessions").execute(&pool).await.ok();

            sqlx::query(
                "CREATE TABLE test_sessions (
                    SessionId BINARY(16) NOT NULL,
                    ProjectId BINARY(16) NOT NULL,
                    SessionStart DATETIME NOT NULL,
                    SessionEnd DATETIME NOT NULL,
                    StartDate DATE NOT NULL,
                    EndDate DATE NOT NULL,
                    SessionDuration BIGINT NOT NULL,
                    SessionPay DOUBLE NOT NULL
                )",
            )
            .execute(&pool)
            .await
            .unwrap();

            let session_id = Uuid::new_v4();
            let project_id = Uuid::new_v4();
            let session_start = NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap();
            let session_end = NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(17, 30, 0)
                .unwrap();
            let start_date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
            let end_date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
            let duration = 30600000i64;
            let pay = 340.0;

            sqlx::query(
                "INSERT INTO test_sessions
                (SessionId, ProjectId, SessionStart, SessionEnd, StartDate, EndDate, SessionDuration, SessionPay)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(session_id.as_bytes().as_slice())
            .bind(project_id.as_bytes().as_slice())
            .bind(session_start)
            .bind(session_end)
            .bind(start_date)
            .bind(end_date)
            .bind(duration)
            .bind(pay)
            .execute(&pool)
            .await
            .unwrap();

            let row = sqlx::query("SELECT * FROM test_sessions")
                .fetch_one(&pool)
                .await
                .unwrap();

            let session = ProjectSession::from_row(&row).unwrap();

            assert_eq!(session.session_id, session_id);
            assert_eq!(session.project_id, project_id);
            assert_eq!(session.session_start, session_start);
            assert_eq!(session.session_end, session_end);
            assert_eq!(session.start_date, start_date);
            assert_eq!(session.end_date, end_date);
            assert_eq!(session.session_duration, duration);
            assert_eq!(session.session_pay, Decimal::try_from(pay).unwrap());

            sqlx::query("DROP TABLE test_sessions").execute(&pool).await.ok();
        }
    }
}
