pub mod csv_loader;
pub mod logging;
pub mod models;

pub use csv_loader::CsvProjectLoader;
pub use logging::{LogConfig, init_logging};
pub use models::add_project;

#[cfg(test)]
mod test_init {
    #[ctor::ctor]
    fn init() {
        // Only initialize logging if TEST_LOG environment variable is set
        // Examples:
        //   TEST_LOG=1 cargo test
        //   TEST_LOG=debug cargo test
        //   TEST_LOG=trace cargo test
        if std::env::var("TEST_LOG").is_err() {
            return;
        }

        use tracing_subscriber::{
            EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt,
        };

        // Use TEST_LOG value as log level, or default to "trace"
        let log_level = std::env::var("TEST_LOG")
            .ok()
            .and_then(|v| if v == "1" || v.is_empty() { None } else { Some(v) })
            .unwrap_or_else(|| "trace".to_string());

        let filter =
            format!("timekeeper_load_csv={},timekeeper_dbi={}", log_level, log_level);

        let _ = tracing_subscriber::registry()
            .with(EnvFilter::new(&filter))
            .with(
                fmt::layer()
                    .event_format(crate::logging::CustomFormatter::new(true))
                    .with_test_writer(),
            )
            .try_init();
    }
}
