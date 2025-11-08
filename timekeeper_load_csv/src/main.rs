use anyhow::Result;
use getopts::Options;
use std::{env, process};
use timekeeper_dbi::DatabaseInterface;
use timekeeper_load_csv::{CsvProjectLoader, LogConfig, add_project, init_logging};
use tracing::{debug, error, info};

#[derive(Debug, Default)]
pub struct AppOptions {
    pub file: String,
    pub db_name: String,
    pub has_headers: bool,
    pub log_file: Option<String>,
    pub log_level: String,
    pub log_stdout: bool,
    pub db_backend: Option<String>,
}

#[tokio::main]
async fn main() {
    let opts = process_options();

    // Initialize logging
    let log_config = LogConfig {
        stdout: opts.log_stdout,
        file: opts.log_file.clone(),
        level: opts.log_level.clone(),
    };

    if let Err(e) = init_logging(log_config) {
        eprintln!("Failed to initialize logging: {}", e);
        process::exit(1);
    }

    info!("Starting CSV import");
    debug!("Options: {:?}", opts);

    if let Err(err) = run(&opts).await {
        error!("Application error: {}", err);
        process::exit(1);
    }

    info!("CSV import completed successfully");
}

async fn run(opts: &AppOptions) -> Result<()> {
    info!("Opening database: {}", opts.db_name);

    if let Some(backend) = &opts.db_backend {
        let db_type_result: Result<timekeeper_dbi::DatabaseType, _> = backend.parse();
        match db_type_result {
            Ok(db_type) => {
                if !timekeeper_dbi::RepositoryManager::is_supported(&db_type) {
                    error!(
                        "Database backend '{}' is not supported or not enabled",
                        backend
                    );
                    anyhow::bail!(
                        "Database backend '{}' is not supported. Supported backends: {:?}",
                        backend,
                        timekeeper_dbi::RepositoryManager::supported_database_types()
                    );
                }
                info!("Using database backend: {}", db_type);
            }
            Err(e) => {
                error!("Invalid database backend specified: {}", backend);
                anyhow::bail!(
                    "Invalid database backend '{}': {}. Supported backends: {:?}",
                    backend,
                    e,
                    timekeeper_dbi::RepositoryManager::supported_database_types()
                );
            }
        }
    }

    let db = DatabaseInterface::from_url(&opts.db_name).await?;

    info!("Loading CSV file: {}", opts.file);
    let loader = CsvProjectLoader::from_file(&opts.file, opts.has_headers)?;

    debug!("Streaming projects from CSV");
    let mut project_count = 0;

    for result in loader {
        let project = result?;
        debug!("Loaded project: {} (ID: {})", project.project_name, project.project_id);
        project_count += 1;

        debug!(
            "Inserting project: {} with {} sessions",
            project.project_name,
            project.sessions.len()
        );

        match add_project(&project, &db).await {
            Ok(x) => {
                debug!(
                    "Successfully inserted project: {} ({} rows)",
                    project.project_name, x
                );
            }
            Err(e) => {
                error!("Failed to insert project '{}': {}", project.project_name, e);
                return Err(anyhow::anyhow!(
                    "Failed to insert project '{}': {}",
                    project.project_name,
                    e
                ));
            }
        }
    }

    info!("Successfully imported {} projects", project_count);

    Ok(())
}

/// Parse command line arguments and return application options
pub fn process_options() -> AppOptions {
    let args: Vec<String> = env::args().collect();
    let program = args[0].clone();

    let mut opts = Options::new();
    opts.optopt("f", "file", "The name of the CSV file to be processed", "<file>");
    opts.optflag("n", "no-headers", "Indicate the file does not have headers");
    opts.optflag("h", "help", "Print this help menu");
    opts.optopt("d", "database", "The database URL or file path", "<database>");
    opts.optopt("b", "backend", "Database backend to use (sqlite, mysql)", "<backend>");
    opts.optopt("l", "log-file", "Write logs to this file", "<file>");
    opts.optopt(
        "L",
        "log-level",
        "Set log level (error, warn, info, debug, trace)",
        "<level>",
    );
    opts.optflag("q", "quiet", "Disable stdout logging (file logging only)");

    let matches = match opts.parse(&args[1..]) {
        Ok(m) => m,
        Err(f) => {
            eprintln!("Error parsing arguments: {}", f);
            print_usage(&program, opts);
            process::exit(1);
        }
    };

    if matches.opt_present("h") {
        print_usage(&program, opts);
        std::process::exit(0);
    }

    let mut app_opts = AppOptions {
        has_headers: true,
        log_stdout: !matches.opt_present("q"),
        log_level: matches.opt_str("L").unwrap_or_else(|| "info".to_string()),
        db_backend: matches.opt_str("b"),
        ..Default::default()
    };

    let file = matches.opt_str("f");
    if let Some(fname) = file {
        app_opts.file = fname;
    } else if !matches.free.is_empty() {
        app_opts.file = matches.free[0].clone();
    } else {
        print_usage(&program, opts);
        std::process::exit(1);
    }

    let db = matches.opt_str("d");
    if let Some(db_file) = db {
        app_opts.db_name = db_file;
    } else {
        app_opts.db_name = "sqlite::memory:".to_string();
    }

    if matches.opt_present("n") {
        app_opts.has_headers = false;
    }

    app_opts.log_file = matches.opt_str("l");

    app_opts
}

fn print_usage(program: &str, opts: Options) {
    let brief = format!("Usage: {} FILE [options]", program);
    print!("{}", opts.usage(&brief));
}
