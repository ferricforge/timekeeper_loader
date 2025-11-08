use async_trait::async_trait;
use sqlx::{MySql, Pool, migrate::MigrateDatabase};
use std::path::{Path, PathBuf};

use crate::repository::{
    config::DatabaseConfig,
    error::{DatabaseError, DatabaseResult},
    traits::{DatabaseMigration, MigrationStatus},
};

use super::config::MySqlConfig;

pub struct MySqlMigration {
    pool: Pool<MySql>,
    migration_path: PathBuf,
}

impl MySqlMigration {
    pub async fn new(config: &MySqlConfig) -> DatabaseResult<Self> {
        let migration_path = config
            .migration_path()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("./migrations_mysql"));

        Self::with_migration_path(config, migration_path).await
    }

    pub async fn with_migration_path(
        config: &MySqlConfig,
        migration_path: PathBuf,
    ) -> DatabaseResult<Self> {
        if !migration_path.exists() {
            return Err(DatabaseError::migration_failed(format!(
                "Migration path does not exist: {}",
                migration_path.display()
            )));
        }

        if !MySql::database_exists(config.connection_string()).await.unwrap_or(false) {
            MySql::create_database(config.connection_string()).await.map_err(|e| {
                DatabaseError::migration_failed(format!(
                    "Failed to create database: {}",
                    e
                ))
            })?;
        }

        let pool = Pool::connect(config.connection_string()).await.map_err(|e| {
            DatabaseError::connection_failed(format!(
                "Failed to connect to database: {}",
                e
            ))
        })?;

        Ok(Self { pool, migration_path })
    }

    pub fn pool(&self) -> &Pool<MySql> {
        &self.pool
    }

    pub fn migration_path(&self) -> &Path {
        &self.migration_path
    }

    async fn get_applied_migrations(&self) -> DatabaseResult<Vec<(i64, String)>> {
        let table_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables
             WHERE table_schema = DATABASE()
             AND table_name = '_sqlx_migrations'",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            DatabaseError::migration_failed(format!(
                "Failed to check migrations table: {}",
                e
            ))
        })?;

        if table_exists == 0 {
            return Ok(Vec::new());
        }

        let migrations: Vec<(i64, String)> = sqlx::query_as(
            "SELECT version, description FROM _sqlx_migrations ORDER BY version",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| {
            DatabaseError::migration_failed(format!("Failed to fetch migrations: {}", e))
        })?;

        Ok(migrations)
    }
}

#[async_trait]
impl DatabaseMigration for MySqlMigration {
    async fn run_migrations(&self) -> DatabaseResult<()> {
        let migrator = sqlx::migrate::Migrator::new(self.migration_path.clone())
            .await
            .map_err(|e| {
                DatabaseError::migration_failed(format!(
                    "Failed to load migrations from {}: {}",
                    self.migration_path.display(),
                    e
                ))
            })?;

        migrator.run(&self.pool).await.map_err(|e| {
            DatabaseError::migration_failed(format!("Migration failed: {}", e))
        })
    }

    async fn get_migration_status(&self) -> DatabaseResult<Vec<MigrationStatus>> {
        let applied_migrations = self.get_applied_migrations().await?;

        let migrator = sqlx::migrate::Migrator::new(self.migration_path.clone())
            .await
            .map_err(|e| {
                DatabaseError::migration_failed(format!(
                    "Failed to load migrations: {}",
                    e
                ))
            })?;

        let mut statuses = Vec::new();

        for migration in migrator.iter() {
            let version_str = migration.version.to_string();
            let is_applied =
                applied_migrations.iter().any(|(v, _)| *v == migration.version);

            let applied_at = if is_applied {
                let timestamp: Option<chrono::NaiveDateTime> = sqlx::query_scalar(
                    "SELECT installed_on FROM _sqlx_migrations WHERE version = ?",
                )
                .bind(migration.version)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();

                timestamp
            } else {
                None
            };

            statuses.push(MigrationStatus {
                version: version_str,
                description: migration.description.to_string(),
                applied_at,
                is_applied,
            });
        }

        Ok(statuses)
    }

    async fn rollback_migration(&self, _version: &str) -> DatabaseResult<()> {
        Err(DatabaseError::migration_failed(
            "Rollback migrations are not supported for MySQL with sqlx. Consider using a migration tool that supports down migrations.",
        ))
    }

    async fn is_current(&self) -> DatabaseResult<bool> {
        let applied_migrations = self.get_applied_migrations().await?;

        let migrator = sqlx::migrate::Migrator::new(self.migration_path.clone())
            .await
            .map_err(|e| {
                DatabaseError::migration_failed(format!(
                    "Failed to load migrations: {}",
                    e
                ))
            })?;

        let total_migrations = migrator.iter().count();
        let applied_count = applied_migrations.len();

        Ok(total_migrations == applied_count && total_migrations > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use tempfile::TempDir;

    fn create_test_migrations(dir: &Path) -> std::io::Result<()> {
        let migration1 = dir.join("20241201120001_test_table.sql");
        let mut file1 = fs::File::create(migration1)?;
        writeln!(
            file1,
            "-- Add migration script here\nCREATE TABLE test_table (id INT PRIMARY KEY);"
        )?;

        let migration2 = dir.join("20241201120002_test_table2.sql");
        let mut file2 = fs::File::create(migration2)?;
        writeln!(
            file2,
            "-- Add migration script here\nCREATE TABLE test_table2 (id INT PRIMARY KEY);"
        )?;

        Ok(())
    }

    #[tokio::test]
    async fn test_mysql_migration_with_invalid_path() {
        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");
        let invalid_path = PathBuf::from("/nonexistent/path");
        let result = MySqlMigration::with_migration_path(&config, invalid_path).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_mysql_migration_path() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config =
            MySqlConfig::from_connection_string("mysql://user:pass@localhost/testdb");

        if MySql::database_exists(config.connection_string()).await.unwrap_or(false) {
            let migration_result =
                MySqlMigration::with_migration_path(&config, migrations_dir.clone())
                    .await;

            if migration_result.is_ok() {
                let migration = migration_result.unwrap();
                assert_eq!(migration.migration_path(), migrations_dir.as_path());
            }
        }
    }
}
