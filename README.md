# Timekeeper Loader

A Rust application for loading project and task time tracking data from CSV files into databases. This tool processes time tracking data with project information, tasks, and time entries, organizing them into a structured database for analysis and reporting.

## Purpose

The Timekeeper Loader reads CSV files containing project time tracking data and loads it into a database through a pluggable database abstraction layer. SQLite is supported by default, with a framework ready for MySQL and PostgreSQL support. The application is designed to handle time tracking data with the following structure:

- **Projects**: Named projects with pay rates and dates
- **Tasks**: Individual tasks within projects
- **Time Entries**: Start/end times and durations for each task

The application processes CSV data that may have sparse entries (where project information is only specified once per project, with subsequent rows containing only task and time information).

## Project Structure

This is a Rust workspace containing two main crates:

- **`timekeeper_dbi`**: Database abstraction library with pluggable backend support and models
- **`timekeeper_load_csv`**: Command-line application for loading CSV data

## Prerequisites

- Rust 1.85+ (with edition 2024)
- SQLite3 (for SQLite support)
- Git (for cloning the repository)

## Setup and Build

### 1. Clone the Repository

```bash
git clone <repository-url>
cd timekeeper_loader
```

### 2. Build the Application

From the project root directory:

```bash
# Build all workspace members (SQLite enabled by default)
cargo build

# Build in release mode
cargo build --release

# Build with specific database features
cargo build --features sqlite
cargo build --all-features  # For future MySQL/PostgreSQL support
```

### 3. Install Dependencies

The project uses standard Rust dependencies managed through Cargo. All dependencies are specified in the workspace `Cargo.toml` and individual crate `Cargo.toml` files.

## Running the Application

### Basic Usage

```bash
# Run with a CSV file (uses in-memory database by default)
cargo run -- test_data/test_data.csv

# Run with a specific database file
cargo run -- -f test_data/test_data.csv -d projects.db3

# Run without headers in the CSV file
cargo run -- -f test_data/test_data.csv -n
```

### Command Line Options

- `-f, --file <file>`: Specify the CSV file to process
- `-d, --database <database>`: Specify the database URL or file path (default: in-memory database)
- `-n, --no-headers`: Indicate the CSV file does not have headers
- `-h, --help`: Display help information

### Database URL Examples

- `sqlite::memory:` - SQLite in-memory database
- `data.db3` - SQLite file database (auto-detected from extension)
- `sqlite:./data.db` - SQLite file with explicit scheme
- `mysql://user:pass@host/db` - MySQL (future support)
- `postgresql://user:pass@host/db` - PostgreSQL (future support)

### Example Commands

```bash
# Process test data with persistent SQLite database
cargo run -- -f test_data/test_data.csv -d test_data/target.db3

# Process with in-memory database (fastest)
cargo run -- -f test_data/test_data.csv -d sqlite::memory:

# Process a file without headers
cargo run -- -f data.csv -n -d output.db3

# Explicit SQLite connection string
cargo run -- -f data.csv -d sqlite:./data.db?cache=shared
```

## CSV Format

The application expects CSV files with headers and the following columns (in this order):

| Column | Type / Parse format | Notes | Example |
|--------|---------------------|-------|---------|
| Date | MM/DD/YYYY | Optional on continuation rows; if present it becomes the current date used for subsequent rows | 8/1/2024 |
| Project | string | Project name; when present a new project (and session) is started | Diamond |
| Pay Rate | decimal | Hourly pay rate (e.g. 35 or 40.00). If missing for a project the loader falls back to a default of 40.00 | 35 |
| Task ID | string | Task name / label. When present a new task is started. If empty, the row is treated as an additional time slice for the current task | Task 01 |
| Start Time | 12-hour time with AM/PM | Parsed using 12-hour format (e.g. "9:30 AM") | 9:30 AM |
| End Time | 12-hour time with AM/PM | Parsed using 12-hour format (e.g. "11:00 AM") | 11:00 AM |
| Duration | HH:MM:SS | Used for informational purposes; the code currently parses it but calculates durations from start/end times | 1:30:00 |
| Token Response ID | UUID (optional) | Optional GUID that will be stored on the task if present | 550e8400-e29b-41d4-a716-446655440000 |
| Task Identifier | string (optional) | Optional external identifier for the task | DIAMOND_001 |
| Task Identifier Type | string (optional) | Optional identifier type (e.g. "TaskId", "FileId") | TaskId |

Notes about parsing and behavior

- The CSV parser expects headers by default. Use the `-n` / `--no-headers` flag if your file doesn't include the header row.
- The loader supports sparse CSV rows: empty cells indicate continuation of the previous value. Typical usage is to provide Date/Project/Pay Rate once, then multiple rows with empty leading columns to add additional time slices or task segments for the same project/task.
- When a `Project` value appears it closes the previous project (if any) and starts a new project and session. A `Date` is required for starting a new project/session (either on the same row or previously set by an earlier row).
- When a `Task ID` is present a new task is created for the current session. If `Task ID` is empty the row is treated as an additional time interval for the current task (its start/end are appended and the task duration is incremented).
- `Pay Rate` is parsed as a decimal. If omitted for a project the loader uses a default pay rate of 40.00 (this default is applied in code when `Pay Rate` is missing).
- `Start Time` and `End Time` are parsed using a 12-hour clock with AM/PM. The code constructs full datetimes using the most-recent `Date` value.
- `Duration` is expected as `HH:MM:SS`. The code parses it, but session/task durations are computed from the start/end datetime values.

Example rows (taken from `test_data/test_data.csv`):

```csv
Date,Project,Pay Rate,Task ID,Start Time,End Time,Duration,Token Response ID,Task Identifier,Task Identifier Type
8/1/2024,Diamond,35,Task 01,9:30 AM,11:00 AM,1:30:00,550e8400-e29b-41d4-a716-446655440000,DIAMOND_001,TaskId
,,,,11:15 AM,12:01 PM,0:46:00,,DIAMOND_001,TaskId
8/2/2024,Ruby,45,Collate,8:30 AM,11:15 AM,2:45:00,550e8400-e29b-41d4-a716-446655440001,RUBY_COL,CollateId
,,,,12:30 PM,4:15 PM,3:45:00,,RUBY_COL,CollateId
```

## Database Schema

The database schema is created by the SQL migration files located in `migrations/`. The current schema (as of the included migrations and models) contains the following tables and columns:

### Projects
- `ProjectId`: GUID NOT NULL PRIMARY KEY
- `ProjectName`: VARCHAR(255) NOT NULL
- `PayRate`: REAL NOT NULL

Notes: `Projects` stores the canonical project identifier, name, and hourly pay rate.

### ProjectSessions
- `SessionId`: GUID NOT NULL PRIMARY KEY
- `ProjectId`: GUID NOT NULL (foreign key -> `Projects.ProjectId` ON DELETE CASCADE)
- `SessionStart`: TIMESTAMP NOT NULL
- `SessionEnd`: TIMESTAMP NOT NULL
- `StartDate`: DATE NOT NULL
- `EndDate`: DATE NOT NULL
- `SessionDuration`: INTEGER NOT NULL  -- duration in milliseconds
- `SessionPay`: REAL NOT NULL

Notes: A `ProjectSession` represents a continuous block of work for a project. The session records start/end datetimes as well as an aggregated duration and pay amount.

### ProjectTasks
- `TaskId`: GUID NOT NULL PRIMARY KEY
- `ProjectId`: GUID NOT NULL (foreign key -> `Projects.ProjectId` ON DELETE CASCADE)
- `SessionId`: GUID NOT NULL (foreign key -> `ProjectSessions.SessionId` ON DELETE CASCADE)
- `TaskName`: VARCHAR(255) NOT NULL
- `TaskDateTime`: DATETIME NOT NULL
- `TaskDuration`: INTEGER NOT NULL  -- duration in milliseconds
- `TokenResponseId`: GUID NULL
- `TaskIdentifier`: VARCHAR(255) NULL
- `TaskIdentifierType`: VARCHAR(50) NULL

Notes: `ProjectTasks` are associated to a project and a session. Optional columns support an external token/response UUID and flexible identifiers for integration with other systems.

### TaskTimes
- `TaskTimeId`: INTEGER PRIMARY KEY AUTOINCREMENT
- `TaskId`: GUID NOT NULL (foreign key -> `ProjectTasks.TaskId` ON DELETE CASCADE)
- `StartTime`: TIMESTAMP NOT NULL
- `EndTime`: TIMESTAMP NOT NULL

Notes: `TaskTimes` store individual start/end time slices for a task. The application inserts one or more `TaskTimes` for a given `TaskId` and the task duration is maintained on the `ProjectTasks` row as milliseconds.

Foreign keys and constraints: The migrations create referential integrity constraints so deleting a `Projects` row cascades deletes to sessions, tasks, and task times belonging to that project.

## Database Abstraction

The application uses a pluggable database abstraction layer that supports multiple database backends:

### Supported Backends

- **SQLite** (default): File-based or in-memory databases
- **MySQL** (planned): Full MySQL support via feature flag
- **PostgreSQL** (planned): Full PostgreSQL support via feature flag

### Feature Flags

```toml
[features]
default = ["sqlite"]
sqlite = ["timekeeper_dbi/sqlite"]
mysql = ["timekeeper_dbi/mysql"]     # Future
postgres = ["timekeeper_dbi/postgres"]  # Future
```

### Database Interface

The `DatabaseInterface` provides a clean, database-agnostic API:

```rust
use timekeeper_dbi::DatabaseInterface;

// Auto-detect database type from URL
let db = DatabaseInterface::from_url("data.db3").await?;

// In-memory database
let db = DatabaseInterface::memory().await?;

// Insert data using the same interface regardless of backend
db.insert_project(&project).await?;
let projects = db.get_all_projects().await?;
```

## Running SQLx Migrations Manually

The project includes SQLx migrations for database schema management. To run migrations manually:

### 1. Install SQLx CLI

```bash
cargo install sqlx-cli
```

### 2. Set Up Database

```bash
# Create a new database file
sqlx database create --database-url sqlite:projects.db3

# Run all migrations
sqlx migrate run --database-url sqlite:projects.db3
```

### 3. Individual Migration Files

The migrations are located in the `migrations/` directory:

- `20241201120001_Projects.sql`: Creates the `Projects` table
- `20241201120002_ProjectSessions.sql`: Creates the `ProjectSessions` table
- `20241201120003_ProjectTasks.sql`: Creates the `ProjectTasks` table
- `20241201120004_TaskTimes.sql`: Creates the `TaskTimes` table

### 4. Manual Migration Execution

You can also run individual migration files directly:

```bash
# Run a specific migration
sqlx migrate run --database-url sqlite:projects.db3 --source migrations/

# Check migration status
sqlx migrate info --database-url sqlite:projects.db3
```

### 5. Alternative: Direct SQL Execution

You can also execute the SQL files directly using SQLite:

```bash
# Create database and run migrations
sqlite3 projects.db3 < CreateTables.sql

# Or run individual migration files
sqlite3 projects.db3 < migrations/20240805032951_Projects.sql
sqlite3 projects.db3 < migrations/20240805033010_ProjectTasks.sql
sqlite3 projects.db3 < migrations/20240805033029_TaskTimes.sql
sqlite3 projects.db3 < migrations/20240811190310_ProjectTasks_AddTime.sql
```

## Development

### Running Tests

```bash
# Run all tests
cargo test

# Run tests for specific crate
cargo test -p timekeeper_dbi
cargo test -p timekeeper_load_csv
```

### Code Formatting

```bash
# Format all code
cargo fmt

# Check formatting
cargo fmt -- --check
```

### Linting

```bash
# Run clippy
cargo clippy

# Run clippy with all targets
cargo clippy --all-targets --all-features
```

## Example Usage

1. **Prepare your CSV file** with time tracking data in the expected format
2. **Run the application** to load data into the database:
   ```bash
   cargo run -- -f your_data.csv -d output.db3
   ```
3. **Query the database** using SQLite tools or the database interface library

## Dependencies

Key dependencies include:
- `sqlx`: Async SQL toolkit with compile-time checked queries
- `async-trait`: Async trait support for database abstraction
- `chrono`: Date and time handling
- `csv`: CSV parsing
- `serde`: Serialization framework
- `tokio`: Async runtime
- `uuid`: UUID generation
- `anyhow`: Error handling
- `thiserror`: Structured error types
