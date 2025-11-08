// project.rs
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row};
use uuid::Uuid;

#[cfg(feature = "sqlite")]
use sqlx::sqlite::SqliteRow;

#[cfg(feature = "mysql")]
use sqlx::mysql::MySqlRow;

/// Project model - represents a project with its basic information
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Project {
    pub project_id: Uuid,
    pub project_name: String,
    pub pay_rate: Decimal,
}

#[cfg(feature = "sqlite")]
impl FromRow<'_, SqliteRow> for Project {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Project {
            project_id: row.try_get::<Uuid, _>("ProjectId")?,
            project_name: row.try_get::<String, _>("ProjectName")?,
            pay_rate: {
                let pay_rate_f64: f64 = row.try_get::<f64, _>("PayRate")?;
                Decimal::try_from(pay_rate_f64).map_err(|e| {
                    sqlx::Error::ColumnDecode {
                        index: "PayRate".to_string(),
                        source: Box::new(e),
                    }
                })?
            },
        })
    }
}

#[cfg(feature = "mysql")]
impl FromRow<'_, MySqlRow> for Project {
    fn from_row(row: &MySqlRow) -> Result<Self, sqlx::Error> {
        let project_id_bytes: Vec<u8> = row.try_get::<Vec<u8>, _>("ProjectId")?;
        let project_id = Uuid::from_slice(&project_id_bytes).map_err(|e| {
            sqlx::Error::ColumnDecode {
                index: "ProjectId".to_string(),
                source: Box::new(e),
            }
        })?;

        Ok(Project {
            project_id,
            project_name: row.try_get::<String, _>("ProjectName")?,
            pay_rate: {
                let pay_rate_f64: f64 = row.try_get::<f64, _>("PayRate")?;
                Decimal::try_from(pay_rate_f64).map_err(|e| {
                    sqlx::Error::ColumnDecode {
                        index: "PayRate".to_string(),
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
    use crate::{DatabaseError, DatabaseInterface, SqliteConfig, utils::*};
    use rust_decimal::Decimal;

    fn make_project() -> Project {
        Project {
            project_id: make_uuid(&"A project Name again".to_string()),
            project_name: "A project Name again".to_string(),
            pay_rate: Decimal::new(4000, 2),
        }
    }

    async fn setup() -> Result<DatabaseInterface, DatabaseError> {
        let mut config = SqliteConfig::memory();
        config.set_migration_path("../migrations");
        DatabaseInterface::with_sqlite_config(config).await
    }

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn test_from_row_sqlite() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();

        sqlx::query(
            "CREATE TABLE Projects (
                ProjectId BLOB NOT NULL,
                ProjectName TEXT NOT NULL,
                PayRate REAL NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        let test_uuid = Uuid::new_v4();
        let test_name = "Test Project";
        let test_rate = 45.50;

        sqlx::query(
            "INSERT INTO Projects (ProjectId, ProjectName, PayRate) VALUES (?, ?, ?)",
        )
        .bind(test_uuid)
        .bind(test_name)
        .bind(test_rate)
        .execute(&pool)
        .await
        .unwrap();

        let row = sqlx::query("SELECT ProjectId, ProjectName, PayRate FROM Projects")
            .fetch_one(&pool)
            .await
            .unwrap();

        let project = Project::from_row(&row).unwrap();

        assert_eq!(project.project_id, test_uuid);
        assert_eq!(project.project_name, test_name);
        assert_eq!(project.pay_rate, Decimal::try_from(test_rate).unwrap());
    }

    #[cfg(feature = "mysql")]
    #[tokio::test]
    async fn test_from_row_mysql() {
        let database_url = std::env::var("TEST_MYSQL_URL")
            .unwrap_or_else(|_| "mysql://root:password@localhost/test_db".to_string());

        if let Ok(pool) = sqlx::MySqlPool::connect(&database_url).await {
            sqlx::query("DROP TABLE IF EXISTS test_projects").execute(&pool).await.ok();

            sqlx::query(
                "CREATE TABLE test_projects (
                    ProjectId BINARY(16) NOT NULL,
                    ProjectName VARCHAR(255) NOT NULL,
                    PayRate DOUBLE NOT NULL
                )",
            )
            .execute(&pool)
            .await
            .unwrap();

            let test_uuid = Uuid::new_v4();
            let test_name = "Test Project";
            let test_rate = 45.50;

            sqlx::query(
                "INSERT INTO test_projects (ProjectId, ProjectName, PayRate) VALUES (?, ?, ?)",
            )
            .bind(test_uuid.as_bytes().as_slice())
            .bind(test_name)
            .bind(test_rate)
            .execute(&pool)
            .await
            .unwrap();

            let row =
                sqlx::query("SELECT ProjectId, ProjectName, PayRate FROM test_projects")
                    .fetch_one(&pool)
                    .await
                    .unwrap();

            let project = Project::from_row(&row).unwrap();

            assert_eq!(project.project_id, test_uuid);
            assert_eq!(project.project_name, test_name);
            assert_eq!(project.pay_rate, Decimal::try_from(test_rate).unwrap());

            sqlx::query("DROP TABLE test_projects").execute(&pool).await.ok();
        }
    }

    #[tokio::test]
    async fn test_insert_one_project() -> Result<(), DatabaseError> {
        let db = setup().await?;
        let project = make_project();
        let num_rows = db.insert_project(&project).await?;
        assert_eq!(num_rows, 1);
        Ok(())
    }

    #[tokio::test]
    async fn test_select_one_project() -> Result<(), DatabaseError> {
        let db = setup().await?;
        let expected = make_project();
        let num_rows = db.insert_project(&expected).await?;
        assert_eq!(num_rows, 1);

        let actual = db.get_project_by_id(&expected.project_id).await?;
        assert!(actual.is_some());
        assert_eq!(actual.unwrap(), expected);
        Ok(())
    }

    #[tokio::test]
    async fn test_select_all_project() -> Result<(), DatabaseError> {
        let db = setup().await?;

        let mut expected: Vec<Project> = vec![];

        for i in 0..3 {
            let project_name = format!("A project Name again{}", i);
            let project = Project {
                project_id: make_uuid(&project_name),
                project_name,
                pay_rate: Decimal::new(4000, 2),
            };
            db.insert_project(&project).await?;
            expected.push(project);
        }

        let actual = db.get_all_projects().await?;
        assert_eq!(actual, expected);

        Ok(())
    }
}
