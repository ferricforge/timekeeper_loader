# MySQL Database Backend Support

This document describes the MySQL database backend support for the Timekeeper Loader application.

## Overview

The Timekeeper Loader application now supports MySQL as an alternative database backend to SQLite. The implementation follows the existing plugin architecture, allowing users to seamlessly switch between database backends.

## Features

- **Feature Flag**: MySQL support is controlled via the `mysql` feature flag
- **Plugin Architecture**: Follows the same `DatabaseRepository` trait as SQLite
- **Connection Pooling**: Uses SQLx connection pooling with configurable pool size
- **Migrations**: Automated schema migrations using SQLx migration system
- **Configuration**: Flexible configuration through builder pattern or connection strings

## Building with MySQL Support

### Enable MySQL Feature

To build the application with MySQL support:

```bash
# Build with both SQLite and MySQL
cargo build --features "sqlite,mysql"

# Build with MySQL only
cargo build --no-default-features --features "mysql"
```

### Dependencies

The MySQL feature automatically enables:
- `sqlx` with `mysql` feature
- MySQL-specific connection and query implementations

## Configuration

### Connection String Format

MySQL connection strings follow the standard format:

```
mysql://username:password@host:port/database
```

Examples:
```
mysql://root:password@localhost:3306/timekeeper
mysql://user:pass@192.168.1.100/mydb
mysql://app_user:secret@db.example.com:3307/app_database
```

### Programmatic Configuration

```rust
use timekeeper_dbi::{MySqlConfig, DatabaseInterface};

// Simple configuration from connection string
let config = MySqlConfig::from_connection_string(
    "mysql://user:pass@localhost/timekeeper"
);

// Advanced configuration with builder
let config = MySqlConfig::builder()
    .host_and_database("localhost", "timekeeper", "user", "password")
    .max_connections(10)
    .migration_path("./migrations_mysql")
    .ssl_mode(MySqlSslMode::Required)
    .enable_foreign_keys(true)
    .build()
    .unwrap();

// Create database interface
let db = DatabaseInterface::with_mysql_config(config).await?;
```

### Configuration Options

- **`connection_string`**: MySQL connection URL (required)
- **`max_connections`**: Maximum connections in the pool (default: 10)
- **`migration_path`**: Path to migration files (default: "./migrations_mysql")
- **`ssl_mode`**: SSL/TLS mode for connections (default: Preferred)
  - `Disabled`: No SSL
  - `Preferred`: Use SSL if available
  - `Required`: Require SSL
  - `VerifyCa`: Verify certificate authority
  - `VerifyIdentity`: Full certificate validation
- **`enable_foreign_keys`**: Enable foreign key constraints (default: true)

## Command-Line Usage

### Specifying MySQL Backend

Use the `--backend` or `-b` flag to specify the database backend:

```bash
# Using MySQL with connection string
./timekeeper_load_csv \
    -f data.csv \
    -d "mysql://user:pass@localhost/timekeeper" \
    -b mysql

# The backend flag validates support before attempting connection
./timekeeper_load_csv \
    -f data.csv \
    -d "mysql://root:password@localhost:3306/timekeeper" \
    --backend mysql
```

### Error Handling

If a specified backend is not available (feature not enabled), the application will:
1. Display an error message indicating the backend is not supported
2. List all supported backends
3. Exit gracefully without panicking

Example error output:
```
ERROR Database backend 'mysql' is not supported or not enabled
ERROR Database backend 'mysql' is not supported. Supported backends: [Sqlite]
```

## Database Schema

MySQL-specific migrations are located in `./migrations_mysql/`. The schema differs slightly from SQLite to accommodate MySQL data types:

### Key Differences from SQLite

1. **UUID Storage**: UUIDs are stored as `BINARY(16)` instead of native GUID type
   - `BINARY(16)` is used for fixed-length UUID strings in standard format (xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx)
   - More efficient than `VARBINARY(16)` for fixed-size data
   - Standard practice for UUID storage in MySQL
2. **Auto-increment**: `AUTO_INCREMENT` instead of `AUTOINCREMENT`
3. **Real Numbers**: `DOUBLE` instead of `REAL`
4. **Integer Types**: `BIGINT` for large integers

### Tables

#### Projects
```sql
CREATE TABLE IF NOT EXISTS Projects (
  ProjectId   BINARY(16) NOT NULL UNIQUE,
  ProjectName VARCHAR(255) NOT NULL,
  PayRate     DOUBLE NOT NULL,
  CONSTRAINT pk_Projects PRIMARY KEY(ProjectId)
);
```

#### ProjectSessions
```sql
CREATE TABLE IF NOT EXISTS ProjectSessions (
  SessionId       BINARY(16) NOT NULL UNIQUE,
  ProjectId       BINARY(16) NOT NULL,
  SessionStart    DATETIME NOT NULL,
  SessionEnd      DATETIME NOT NULL,
  StartDate       DATE NOT NULL,
  EndDate         DATE NOT NULL,
  SessionDuration BIGINT NOT NULL,
  SessionPay      DOUBLE NOT NULL,
  CONSTRAINT pk_ProjectSessions PRIMARY KEY(SessionId),
  CONSTRAINT fk_ProjectSessionsProjects FOREIGN KEY(ProjectId)
    REFERENCES Projects(ProjectId) ON DELETE CASCADE
);
```

#### ProjectTasks
```sql
CREATE TABLE IF NOT EXISTS ProjectTasks (
  TaskId             BINARY(16) NOT NULL,
  ProjectId          BINARY(16) NOT NULL,
  SessionId          BINARY(16) NOT NULL,
  TaskName           VARCHAR(255) NOT NULL,
  TaskDateTime       DATETIME NOT NULL,
  TaskDuration       BIGINT NOT NULL,
  TokenResponseId    BINARY(16) NULL,
  TaskIdentifier     VARCHAR(255) NULL,
  TaskIdentifierType VARCHAR(50) NULL,
  CONSTRAINT pk_Tasks PRIMARY KEY(TaskId),
  CONSTRAINT fk_TasksProjects FOREIGN KEY(ProjectId)
    REFERENCES Projects(ProjectId) ON DELETE CASCADE,
  CONSTRAINT fk_TasksSessions FOREIGN KEY(SessionId)
    REFERENCES ProjectSessions(SessionId) ON DELETE CASCADE
);
```

#### TaskTimes
```sql
CREATE TABLE IF NOT EXISTS TaskTimes (
  TaskTimeId BIGINT NOT NULL AUTO_INCREMENT UNIQUE,
  TaskId     BINARY(16) NOT NULL,
  StartTime  DATETIME NOT NULL,
  EndTime    DATETIME NOT NULL,
  CONSTRAINT pk_TaskTimes  PRIMARY KEY(TaskTimeId),
  CONSTRAINT fk_TimesTasks FOREIGN KEY(TaskId)
    REFERENCES ProjectTasks(TaskId) ON DELETE CASCADE
);
```

## Migrations

### Running Migrations

Migrations run automatically when creating a repository instance. To use custom migration paths:

```rust
let mut config = MySqlConfig::from_connection_string("mysql://...");
config.set_migration_path("./migrations_mysql");
let repo = MySqlRepository::new(config).await?;
```

### Migration Files

Migration files must follow the naming convention:
```
YYYYMMDDHHMMSS_description.sql
```

Example:
```
20241201120001_Projects.sql
20241201120002_ProjectSessions.sql
```

## Implementation Details

### Architecture

The MySQL backend follows the same plugin architecture as SQLite:

```
timekeeper_dbi/src/repository/
├── mysql/
│   ├── config.rs      # MySQL configuration
│   ├── migration.rs   # Migration management
│   ├── repository.rs  # Repository implementation
│   └── mod.rs
```

### Key Components

1. **MySqlConfig**: Configuration management with builder pattern
2. **MySqlMigration**: Handles schema migrations
3. **MySqlRepository**: Implements `DatabaseRepository` trait
4. **MySqlRepositoryFactory**: Implements `RepositoryFactory` trait

### FromRow Implementations

All domain models (`Project`, `ProjectSession`, `ProjectTask`, `TaskTime`) have MySQL-specific `FromRow` implementations to handle:
- UUID string conversion
- Type mapping between MySQL and Rust types
- Optional field handling

### Error Handling

The unified `DatabaseError` type handles errors from both SQLite and MySQL, detecting:
- Duplicate entry errors
- Foreign key violations
- Connection failures
- Query execution errors

## Testing

### Unit Tests

All public methods have unit tests:

```bash
# Run all tests with MySQL support
cargo test --features "sqlite,mysql"

# Run MySQL-specific tests only
cargo test --features "mysql" repository::mysql
```

### Test Coverage

- Configuration validation
- Connection string parsing
- Builder pattern
- Migration path handling
- Data validation
- Repository factory

## Performance Considerations

### Connection Pooling

MySQL uses connection pooling with configurable size:
- Default: 10 connections
- Recommended for production: 10-20 connections
- Consider server capacity and concurrent users

### Batch Operations

For bulk inserts, consider transaction batching:
```rust
for project in projects {
    repo.insert_project(&project).await?;
}
```

### Indexing

The default migrations include primary keys and foreign keys. Consider adding indexes for:
- Frequently queried fields
- Join columns
- Sort/filter fields

## Troubleshooting

### Connection Issues

**Problem**: "Failed to connect to database"
- Verify MySQL server is running
- Check host/port in connection string
- Confirm user credentials
- Ensure database exists

**Problem**: "Access denied"
- Verify user permissions
- Check password correctness
- Ensure user has required privileges

### Migration Issues

**Problem**: "Migration path does not exist"
- Verify migration path is correct
- Check file permissions
- Ensure migration files exist

**Problem**: "Migration failed"
- Check MySQL user has CREATE/ALTER permissions
- Review migration SQL for syntax errors
- Verify no conflicting schema exists

### Type Conversion Issues

**Problem**: "Column decode error"
- Verify data types match schema
- Check for NULL values in non-null fields
- Ensure UUID format is correct

## Security Considerations

### Connection Strings

- Never commit connection strings with credentials
- Use environment variables for sensitive data
- Consider using SSL/TLS for network connections

### SQL Injection

The implementation uses prepared statements (parameterized queries) to prevent SQL injection attacks.

### Permissions

Grant minimal required permissions:
```sql
GRANT SELECT, INSERT, UPDATE, DELETE, CREATE, ALTER
ON timekeeper.* TO 'app_user'@'localhost';
```

## Future Enhancements

Potential improvements for MySQL backend:
- [ ] Batch insert optimization
- [ ] Read replicas support
- [ ] Connection retry logic
- [ ] Query performance monitoring
- [ ] Schema versioning tools
- [ ] Backup/restore utilities

## Contributing

When adding MySQL features:
1. Follow existing plugin architecture
2. Add unit tests for all public methods
3. Update documentation
4. Test with multiple MySQL versions
5. Run `cargo fmt` before committing
6. Ensure code compiles without warnings

## License

Same as the main project.
