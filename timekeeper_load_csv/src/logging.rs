use ansi_term::Color;
use anyhow::Result;
use std::fmt;
use std::io;
use std::path::Path;
use time::{OffsetDateTime, UtcOffset};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::{self, FormatEvent};
use tracing_subscriber::fmt::{FmtContext, FormatFields};
use tracing_subscriber::registry::LookupSpan;

/// Custom formatter for log output
pub struct CustomFormatter {
    use_colors: bool,
    local_offset: UtcOffset,
}

impl CustomFormatter {
    pub fn new(use_colors: bool) -> Self {
        // Try to get local timezone offset, fall back to UTC if unavailable
        let local_offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);

        Self { use_colors, local_offset }
    }

    fn level_color(&self, level: &Level) -> Color {
        match *level {
            Level::ERROR => Color::Red,
            Level::WARN => Color::Yellow,
            Level::INFO => Color::Green,
            Level::DEBUG => Color::Blue,
            Level::TRACE => Color::Purple,
        }
    }

    fn format_level(&self, level: &Level) -> String {
        let level_str = match *level {
            Level::ERROR => "ERROR",
            Level::WARN => "WARN ",
            Level::INFO => "INFO ",
            Level::DEBUG => "DEBUG",
            Level::TRACE => "TRACE",
        };

        if self.use_colors {
            self.level_color(level).bold().paint(level_str).to_string()
        } else {
            level_str.to_string()
        }
    }

    fn format_timestamp(&self, level: &Level) -> String {
        let now = OffsetDateTime::now_utc().to_offset(self.local_offset);
        let timestamp = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        );

        if self.use_colors {
            self.level_color(level).paint(timestamp).to_string()
        } else {
            timestamp
        }
    }

    fn format_file_location(&self, event: &Event) -> String {
        let metadata = event.metadata();

        let file = metadata.file().unwrap_or("unknown");
        let line = metadata.line().unwrap_or(0);

        // Convert to relative path
        let relative_file = if let Some(src_idx) = file.rfind("/src/") {
            &file[src_idx + 5..] // Skip "/src/"
        } else if let Some(src_idx) = file.rfind("\\src\\") {
            &file[src_idx + 5..] // Skip "\src\" for Windows
        } else {
            // Try to get just the filename
            Path::new(file).file_name().and_then(|f| f.to_str()).unwrap_or(file)
        };

        format!("{}:{}", relative_file, line)
    }
}

impl<S, N> FormatEvent<S, N> for CustomFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: format::Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let metadata = event.metadata();
        let level = metadata.level();

        // Format: [TIMESTAMP] LEVEL file.rs:line message
        write!(
            writer,
            "[{}] {} {:.<30} ",
            self.format_timestamp(level),
            self.format_level(level),
            self.format_file_location(event)
        )?;

        // Write the formatted fields (the actual message)
        ctx.field_format().format_fields(writer.by_ref(), event)?;

        writeln!(writer)
    }
}

/// Logging configuration options
#[derive(Debug, Clone)]
pub struct LogConfig {
    /// Enable logging to stdout
    pub stdout: bool,
    /// Optional file path for file logging
    pub file: Option<String>,
    /// Log level filter (e.g., "info", "debug", "trace")
    pub level: String,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self { stdout: true, file: None, level: "info".to_string() }
    }
}

/// Initialize the logging system based on configuration
pub fn init_logging(config: LogConfig) -> Result<()> {
    use tracing_subscriber::fmt;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    // Parse the log level filter
    let filter =
        EnvFilter::try_new(&config.level).or_else(|_| EnvFilter::try_new("info"))?;

    let registry = tracing_subscriber::registry().with(filter);

    match (config.stdout, config.file) {
        (true, Some(file_path)) => {
            // Both stdout and file logging
            let stdout_layer = fmt::layer()
                .event_format(CustomFormatter::new(true))
                .with_writer(io::stdout);

            let file =
                std::fs::OpenOptions::new().create(true).append(true).open(&file_path)?;

            let file_layer = fmt::layer()
                .event_format(CustomFormatter::new(false))
                .with_writer(move || {
                    file.try_clone().expect("Failed to clone file handle")
                })
                .with_ansi(false);

            registry.with(stdout_layer).with(file_layer).init();
        }
        (true, None) => {
            // Stdout only
            let stdout_layer = fmt::layer()
                .event_format(CustomFormatter::new(true))
                .with_writer(io::stdout);

            registry.with(stdout_layer).init();
        }
        (false, Some(file_path)) => {
            // File only
            let file =
                std::fs::OpenOptions::new().create(true).append(true).open(&file_path)?;

            let file_layer = fmt::layer()
                .event_format(CustomFormatter::new(false))
                .with_writer(move || {
                    file.try_clone().expect("Failed to clone file handle")
                })
                .with_ansi(false);

            registry.with(file_layer).init();
        }
        (false, None) => {
            // No logging - use a no-op subscriber
            registry.init();
        }
    }

    Ok(())
}
