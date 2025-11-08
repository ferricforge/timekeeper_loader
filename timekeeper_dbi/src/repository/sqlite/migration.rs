use async_trait::async_trait;
use sqlx::{Pool, Sqlite, migrate::MigrateDatabase};
use std::path::{Path, PathBuf};

use crate::repository::{
    config::DatabaseConfig,
    error::{DatabaseError, DatabaseResult},
    traits::{DatabaseMigration, MigrationStatus},
};

use super::config::SqliteConfig;

/// SQLite migration manager
pub struct SqliteMigration {
    pool: Pool<Sqlite>,
    migration_path: PathBuf,
}

impl SqliteMigration {
    /// Create a new SQLite migration manager with default migration path
    pub async fn new(config: &SqliteConfig) -> DatabaseResult<Self> {
        let migration_path = config
            .migration_path()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("./migrations"));

        Self::with_migration_path(config, migration_path).await
    }

    /// Create a new SQLite migration manager with custom migration path
    pub async fn with_migration_path(
        config: &SqliteConfig,
        migration_path: PathBuf,
    ) -> DatabaseResult<Self> {
        // Validate migration path exists
        if !migration_path.exists() {
            return Err(DatabaseError::migration_failed(format!(
                "Migration path does not exist: {}",
                migration_path.display()
            )));
        }

        // Ensure the database exists
        if !config.connection_string().eq("sqlite::memory:")
            && !Sqlite::database_exists(config.connection_string()).await.unwrap_or(false)
        {
            Sqlite::create_database(config.connection_string()).await.map_err(|e| {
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

    /// Get the pool reference
    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    /// Get the migration path
    pub fn migration_path(&self) -> &Path {
        &self.migration_path
    }

    /// Get applied migrations from the database
    async fn get_applied_migrations(&self) -> DatabaseResult<Vec<(i64, String)>> {
        // Check if _sqlx_migrations table exists
        let table_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'"
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DatabaseError::migration_failed(format!("Failed to check migrations table: {}", e)))?;

        if table_exists == 0 {
            return Ok(Vec::new());
        }

        // Get all applied migrations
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
impl DatabaseMigration for SqliteMigration {
    async fn run_migrations(&self) -> DatabaseResult<()> {
        // Use the migration_path field instead of hardcoded path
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

        // Load migration files to get all available migrations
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
                // Get the actual applied timestamp from database
                let timestamp: Option<String> = sqlx::query_scalar(
                    "SELECT installed_on FROM _sqlx_migrations WHERE version = ?1",
                )
                .bind(migration.version)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();

                timestamp.and_then(|ts| {
                    chrono::NaiveDateTime::parse_from_str(&ts, "%Y-%m-%d %H:%M:%S%.f")
                        .ok()
                })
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
        // SQLx doesn't support rollback migrations out of the box
        // This would need to be implemented manually with down migrations
        Err(DatabaseError::migration_failed(
            "Rollback migrations are not supported for SQLite with sqlx. Consider using a migration tool that supports down migrations.",
        ))
    }

    async fn is_current(&self) -> DatabaseResult<bool> {
        let applied_migrations = self.get_applied_migrations().await?;

        // Load all available migrations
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
    use crate::repository::sqlite::SqliteConfig;
    use std::fs;
    use std::io::Write;
    use tempfile::TempDir;

    fn create_test_migrations(dir: &Path) -> std::io::Result<()> {
        let migration1 = dir.join("20241201120001_test_table.sql");
        let mut file1 = fs::File::create(migration1)?;
        writeln!(
            file1,
            "-- Add migration script here\nCREATE TABLE test_table (id INTEGER PRIMARY KEY);"
        )?;

        let migration2 = dir.join("20241201120002_test_table2.sql");
        let mut file2 = fs::File::create(migration2)?;
        writeln!(
            file2,
            "-- Add migration script here\nCREATE TABLE test_table2 (id INTEGER PRIMARY KEY);"
        )?;

        Ok(())
    }

    #[tokio::test]
    async fn test_sqlite_migration_new_with_default_path() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let db_path = temp_dir.path().join("test.db");
        let mut config = SqliteConfig::file(db_path.to_str().unwrap());
        config.set_migration_path(migrations_dir.to_str().unwrap());

        let migration = SqliteMigration::new(&config).await;
        assert!(migration.is_ok());
    }

    #[tokio::test]
    async fn test_sqlite_migration_with_custom_path() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("custom_migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config = SqliteConfig::memory();
        let migration =
            SqliteMigration::with_migration_path(&config, migrations_dir.clone()).await;
        assert!(migration.is_ok());

        let migration = migration.unwrap();
        assert_eq!(migration.migration_path(), migrations_dir.as_path());
    }

    #[tokio::test]
    async fn test_migration_with_invalid_path() {
        let config = SqliteConfig::memory();
        let invalid_path = PathBuf::from("/nonexistent/path");
        let result = SqliteMigration::with_migration_path(&config, invalid_path).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_run_migrations() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config = SqliteConfig::memory();
        let migration =
            SqliteMigration::with_migration_path(&config, migrations_dir).await.unwrap();

        let result = migration.run_migrations().await;
        assert!(result.is_ok());

        // Verify tables were created
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='test_table'",
        )
        .fetch_one(migration.pool())
        .await
        .unwrap();

        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn test_migration_status() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config = SqliteConfig::memory();
        let migration =
            SqliteMigration::with_migration_path(&config, migrations_dir).await.unwrap();

        migration.run_migrations().await.unwrap();

        let status = migration.get_migration_status().await.unwrap();
        assert_eq!(status.len(), 2);
        assert!(status.iter().all(|s| s.is_applied));
    }

    #[tokio::test]
    async fn test_is_current() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config = SqliteConfig::memory();
        let migration =
            SqliteMigration::with_migration_path(&config, migrations_dir).await.unwrap();

        let current_before = migration.is_current().await.unwrap();
        assert!(!current_before);

        migration.run_migrations().await.unwrap();

        let current_after = migration.is_current().await.unwrap();
        assert!(current_after);
    }

    #[tokio::test]
    async fn test_get_applied_migrations() {
        let temp_dir = TempDir::new().unwrap();
        let migrations_dir = temp_dir.path().join("migrations");
        fs::create_dir(&migrations_dir).unwrap();
        create_test_migrations(&migrations_dir).unwrap();

        let config = SqliteConfig::memory();
        let migration =
            SqliteMigration::with_migration_path(&config, migrations_dir).await.unwrap();

        let before = migration.get_applied_migrations().await.unwrap();
        assert_eq!(before.len(), 0);

        migration.run_migrations().await.unwrap();

        let after = migration.get_applied_migrations().await.unwrap();
        assert_eq!(after.len(), 2);
    }
}
