# Test Logging Configuration

## Overview

Test logging is **disabled by default** to keep test output clean. You can enable it on-demand using the `TEST_LOG` environment variable.

## Usage

### Disable Logging (Default)
```powershell
cargo test
```

No log output will be shown.

### Enable Logging with Default Level (trace)
```powershell
# PowerShell
$env:TEST_LOG="1"; cargo test

# Bash/Linux/macOS
TEST_LOG=1 cargo test
```

Shows all logs (TRACE, DEBUG, INFO, WARN, ERROR).

### Enable Logging with Specific Level
```powershell
# PowerShell
$env:TEST_LOG="debug"; cargo test
$env:TEST_LOG="info"; cargo test
$env:TEST_LOG="warn"; cargo test

# Bash/Linux/macOS
TEST_LOG=debug cargo test
TEST_LOG=info cargo test
TEST_LOG=warn cargo test
```

### Enable Logging for Specific Tests
```powershell
# PowerShell
$env:TEST_LOG="trace"; cargo test test_insert_and_get_project -- --nocapture

# Bash/Linux/macOS
TEST_LOG=trace cargo test test_insert_and_get_project -- --nocapture
```

## Log Levels

From most verbose to least verbose:
- `trace` - Shows everything (most detailed)
- `debug` - Shows debug, info, warn, and error
- `info` - Shows info, warn, and error
- `warn` - Shows warn and error only
- `error` - Shows only errors

## Log Format

Logs are formatted to match production logging:
```
[2025-10-13 14:22:43] DEBUG repository\sqlite\repository.rs:150 Upserting project project_id=...
[2025-10-13 14:22:43] TRACE csv_loader.rs:164............. Processing CSV record
```

- Colored log levels (ERROR=Red, WARN=Yellow, INFO=Green, DEBUG=Blue, TRACE=Purple)
- Timestamps in local timezone
- File location with line numbers
- Dotted padding for alignment

## Filtering

The current configuration shows logs only from:
- `timekeeper_load_csv` crate
- `timekeeper_dbi` crate

Library dependencies (like `sqlx`, `tokio`, etc.) are automatically filtered out.

## Implementation

The test initialization uses the `ctor` crate to run before all tests:
- `timekeeper_load_csv/src/lib.rs` - Main binary crate test init
- `timekeeper_dbi/src/lib.rs` - Library crate test init

Both check for the `TEST_LOG` environment variable before enabling logging.

