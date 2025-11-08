// csv_loader.rs

use anyhow::{Context, Result};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use csv::ReaderBuilder;
use rust_decimal::Decimal;
use rust_decimal::prelude::RoundingStrategy;
use serde::{Deserialize, Deserializer};
use std::{fs::File, io::Read};
use thiserror::Error;
use time::Time;
use time::macros::format_description;
use timekeeper_dbi::utils::make_uuid;
use tracing::{debug, trace, warn};
use uuid::Uuid;

use crate::models::{Project, ProjectSession, ProjectTask, TaskTime};

/// Errors that can occur during CSV loading and parsing
#[derive(Debug, Error)]
pub enum CsvLoaderError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("CSV parsing error: {0}")]
    CsvError(#[from] csv::Error),
    #[error("Missing required date for {context}")]
    MissingDate { context: String },
    #[error("Missing required project for {context}")]
    MissingProject { context: String },
    #[error("Missing required session for task '{task_name}'")]
    MissingSession { task_name: String },
    #[error("Invalid data: {0}")]
    InvalidData(String),
}

/// CSV Record structure matching the header:
/// Date,Project,Pay Rate,Task ID,Start Time,End Time,Duration,Token Response ID,Task Identifier,Task Identifier Type
#[derive(Debug, Default, Clone, Deserialize)]
struct Record {
    #[serde(rename = "Date", deserialize_with = "from_date_string")]
    date: Option<NaiveDate>,
    #[serde(rename = "Project", deserialize_with = "csv::invalid_option")]
    project: Option<String>,
    #[serde(rename = "Pay Rate", deserialize_with = "from_decimal_option")]
    pay_rate: Option<Decimal>,
    #[serde(rename = "Task ID", deserialize_with = "csv::invalid_option")]
    task_name: Option<String>,
    #[serde(rename = "Start Time", deserialize_with = "parse_time")]
    start_time: NaiveTime,
    #[serde(rename = "End Time", deserialize_with = "parse_time")]
    end_time: NaiveTime,
    #[serde(rename = "Duration", deserialize_with = "from_time_string")]
    duration: TimeDelta,
    #[serde(rename = "Token Response ID", deserialize_with = "from_uuid_option")]
    token_response_id: Option<uuid::Uuid>,
    #[serde(rename = "Task Identifier", deserialize_with = "csv::invalid_option")]
    task_identifier: Option<String>,
    #[serde(rename = "Task Identifier Type", deserialize_with = "csv::invalid_option")]
    task_identifier_type: Option<String>,
}

/// Current state while building projects from CSV records
#[derive(Debug, Default)]
struct BuildState {
    current_project: Option<Project>,
    current_session: Option<ProjectSession>,
    current_task: Option<ProjectTask>,
    current_date: Option<NaiveDate>,
}

impl BuildState {
    /// Save the current task to the current session if both exist
    fn save_current_task(&mut self) {
        if let Some(task) = self.current_task.take() {
            if let Some(ref mut session) = self.current_session {
                trace!("Saving task '{}' to current session", task.task_name);
                // Add task duration to session duration
                session.session_duration += task.task_duration;
                session.tasks.push(task);
            }
        }
    }

    /// Finalize and return the current project, saving any pending task and session
    fn finalize_current_project(&mut self) -> Option<Project> {
        if let Some(mut project) = self.current_project.take() {
            debug!("Finalizing project '{}'", project.project_name);
            self.save_current_task();
            if let Some(mut session) = self.current_session.take() {
                // Calculate session_pay based on total session duration using Decimal arithmetic
                let duration_ms = Decimal::from(session.session_duration);
                let ms_per_hour = Decimal::new(3600000, 0); // 3,600,000 milliseconds per hour
                let hours = duration_ms / ms_per_hour;
                let raw_pay = hours * project.pay_rate;

                // Round to 2 decimal places using round half-up
                session.session_pay = raw_pay
                    .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);

                // Validate the session before adding it
                if let Err(e) = validate_session(&session) {
                    warn!(
                        "Validation warning for project '{}': {}",
                        project.project_name, e
                    );
                }
                project.sessions.push(session);
            }
            tracing::info!("Project: {:#?}", project);
            Some(project)
        } else {
            None
        }
    }
}

/// Validate that a session's task durations match and that session duration is sum of tasks
fn validate_session(session: &ProjectSession) -> Result<(), String> {
    let mut total_task_duration: i64 = 0;

    for task in &session.tasks {
        let mut task_time_duration: i64 = 0;
        for task_time in &task.task_times {
            let duration = (task_time.end_time - task_time.start_time).num_milliseconds();
            task_time_duration += duration;
        }

        if task.task_duration != task_time_duration {
            return Err(format!(
                "Task '{}' duration mismatch: claimed {} ms but task times sum to {} ms",
                task.task_name, task.task_duration, task_time_duration
            ));
        }

        total_task_duration += task.task_duration;
    }

    if session.session_duration != total_task_duration {
        return Err(format!(
            "Session duration mismatch: claimed {} ms but tasks sum to {} ms",
            session.session_duration, total_task_duration
        ));
    }

    Ok(())
}

/// A streaming CSV project loader that yields complete projects one at a time
pub struct CsvProjectLoader<R: Read> {
    reader: csv::Reader<R>,
    state: BuildState,
    finished: bool,
}

impl CsvProjectLoader<File> {
    /// Create a new loader from a file path
    pub fn from_file(path: &str, has_headers: bool) -> Result<Self> {
        let file = File::open(path)
            .with_context(|| format!("Failed to open CSV file: {}", path))?;
        Ok(Self::new(file, has_headers))
    }
}

impl<R: Read> CsvProjectLoader<R> {
    /// Create a new loader from any Read source
    pub fn new(reader: R, has_headers: bool) -> Self {
        let csv_reader =
            ReaderBuilder::new().has_headers(has_headers).from_reader(reader);

        Self { reader: csv_reader, state: BuildState::default(), finished: false }
    }

    /// Process a single record and potentially yield a completed project
    fn process_record(&mut self, rec: Record) -> Result<Option<Project>> {
        trace!("Processing CSV record");

        // Update the current date if provided
        if let Some(date) = rec.date {
            trace!("Date updated to: {}", date);
            self.state.current_date = Some(date);
        }

        let mut completed_project = None;

        // Check if this is a new project/session (indicated by non-empty Project field)
        if let Some(ref project_name) = rec.project {
            debug!("New project/session detected: {}", project_name);
            completed_project = self.handle_new_project(&rec, project_name)?;
        }

        // Handle task-related data
        if rec.task_name.is_some() {
            // New task within current session
            self.handle_new_task(&rec)?;
        } else if !rec.start_time.to_string().is_empty() {
            // Additional task time for current task
            self.handle_task_time(&rec)?;
        }

        Ok(completed_project)
    }

    /// Handle the start of a new project, returning any completed project
    fn handle_new_project(
        &mut self,
        rec: &Record,
        project_name: &str,
    ) -> Result<Option<Project>> {
        // First, finalize any existing project
        let completed_project = self.state.finalize_current_project();

        // Ensure pay rate is rounded to 2 decimal places
        let pay_rate = rec
            .pay_rate
            .unwrap_or(Decimal::new(4000, 2))
            .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);

        // Create the new project
        self.state.current_project = Some(Project {
            project_id: make_uuid(&project_name.to_string()),
            project_name: project_name.to_string(),
            pay_rate,
            sessions: Vec::new(),
        });

        // Create the initial session for this project
        self.create_session(rec, project_name)?;

        Ok(completed_project)
    }

    /// Create a new session from the current record
    fn create_session(&mut self, rec: &Record, project_name: &str) -> Result<()> {
        let session_date =
            self.state.current_date.ok_or_else(|| CsvLoaderError::MissingDate {
                context: format!("new project '{}'", project_name),
            })?;

        let session_start = NaiveDateTime::new(session_date, rec.start_time);

        // Generate session ID from project name, start time, and pay rate
        let pay_rate = rec.pay_rate.unwrap_or(Decimal::new(4000, 2));
        let session_id = make_uuid(&format!(
            "{}_{}_{:.2}",
            project_name,
            session_start.format("%Y%m%d_%H%M%S"),
            pay_rate
        ));

        let project = self.state.current_project.as_ref().ok_or_else(|| {
            CsvLoaderError::MissingProject { context: "creating session".to_string() }
        })?;

        trace!(
            "Creating session {} for project '{}' starting at {}",
            session_id, project_name, session_start
        );

        // session_pay will be calculated in finalize_current_project based on total task durations
        self.state.current_session = Some(ProjectSession {
            session_id,
            project_id: project.project_id,
            session_start,
            session_end: session_start, // Will be updated as we add tasks
            session_duration: 0,        // Will be calculated from task durations
            session_pay: Decimal::ZERO, // Will be calculated in finalize_current_project
            tasks: Vec::new(),
        });

        Ok(())
    }

    /// Handle a new task within the current project/session
    fn handle_new_task(&mut self, rec: &Record) -> Result<()> {
        let task_name = rec.task_name.as_ref().ok_or_else(|| {
            CsvLoaderError::InvalidData("Task name should be present".to_string())
        })?;

        // Save any previous task
        self.state.save_current_task();

        let task_date = self.state.current_date.ok_or_else(|| {
            CsvLoaderError::MissingDate { context: format!("task '{}'", task_name) }
        })?;

        let start_time = NaiveDateTime::new(task_date, rec.start_time);
        let end_time = NaiveDateTime::new(task_date, rec.end_time);
        let duration = rec.duration.num_milliseconds();

        let project = self.state.current_project.as_ref().ok_or_else(|| {
            CsvLoaderError::MissingProject { context: format!("task '{}'", task_name) }
        })?;

        let session = self.state.current_session.as_ref().ok_or_else(|| {
            CsvLoaderError::MissingSession { task_name: task_name.clone() }
        })?;

        let task_id = make_uuid(&format!("{}_{}", project.project_id, task_name));

        trace!("Creating task '{}' (ID: {})", task_name, task_id);

        self.state.current_task = Some(ProjectTask {
            task_id,
            project_id: project.project_id,
            session_id: session.session_id,
            task_name: task_name.clone(),
            task_date_time: start_time,
            task_duration: duration,
            token_response_id: rec.token_response_id,
            task_identifier: rec
                .task_identifier
                .clone()
                .or_else(|| Some(task_name.clone())),
            task_identifier_type: rec
                .task_identifier_type
                .clone()
                .or_else(|| Some("TaskId".to_string())),
            task_times: vec![TaskTime { task_time_id: 0, task_id, start_time, end_time }],
        });

        // Update session end time
        if let Some(ref mut session) = self.state.current_session {
            if end_time > session.session_end {
                session.session_end = end_time;
            }
        }

        Ok(())
    }

    /// Handle additional task time for the current task
    fn handle_task_time(&mut self, rec: &Record) -> Result<()> {
        if let Some(ref mut task) = self.state.current_task {
            let task_date = self.state.current_date.ok_or_else(|| {
                CsvLoaderError::MissingDate { context: "task time".to_string() }
            })?;

            let start_time = NaiveDateTime::new(task_date, rec.start_time);
            let end_time = NaiveDateTime::new(task_date, rec.end_time);
            let duration = rec.duration.num_milliseconds();

            trace!("Adding task time to '{}': duration {} ms", task.task_name, duration);

            // Add to task duration
            task.task_duration += duration;

            // Add task time entry
            task.task_times.push(TaskTime {
                task_time_id: 0,
                task_id: task.task_id,
                start_time,
                end_time,
            });

            // Update session end time if needed
            if let Some(ref mut session) = self.state.current_session {
                if end_time > session.session_end {
                    session.session_end = end_time;
                }
            }
        }

        Ok(())
    }

    /// Finalize and return any remaining project
    fn finalize(&mut self) -> Option<Project> {
        self.state.finalize_current_project()
    }
}

impl<R: Read> Iterator for CsvProjectLoader<R> {
    type Item = Result<Project>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }

        // Keep processing records until we have a complete project or reach EOF
        loop {
            let result = self.reader.deserialize::<Record>().next();

            match result {
                Some(Ok(record)) => {
                    match self.process_record(record) {
                        Ok(Some(project)) => {
                            tracing::info!("Project: {:#?}", project);
                            // We have a complete project to return
                            return Some(Ok(project));
                        }
                        Ok(None) => {
                            // No complete project yet, continue reading
                            continue;
                        }
                        Err(e) => {
                            self.finished = true;
                            return Some(Err(e));
                        }
                    }
                }
                Some(Err(e)) => {
                    self.finished = true;
                    return Some(Err(CsvLoaderError::CsvError(e).into()));
                }
                None => {
                    // End of file - return any remaining project
                    self.finished = true;
                    return self.finalize().map(Ok);
                }
            }
        }
    }
}

// ============================================================================
// Custom deserializers for CSV fields
// ============================================================================

/// Convert a duration string in "HH:MM:SS" format to a TimeDelta
fn from_time_string<'de, D>(deserializer: D) -> Result<TimeDelta, D::Error>
where
    D: Deserializer<'de>,
{
    let s: &str = Deserialize::deserialize(deserializer)?;
    let dur: Vec<&str> = s.split(':').collect();

    if dur.len() != 3 {
        return Err(serde::de::Error::custom(format!(
            "Invalid duration format: expected HH:MM:SS, got '{}'",
            s
        )));
    }

    let hh: i64 = dur[0].parse().map_err(|_| {
        serde::de::Error::custom(format!("Invalid hour value in duration: '{}'", dur[0]))
    })?;
    let mm: i64 = dur[1].parse().map_err(|_| {
        serde::de::Error::custom(format!(
            "Invalid minute value in duration: '{}'",
            dur[1]
        ))
    })?;
    let ss: i64 = dur[2].parse().map_err(|_| {
        serde::de::Error::custom(format!(
            "Invalid second value in duration: '{}'",
            dur[2]
        ))
    })?;

    Ok(TimeDelta::hours(hh) + TimeDelta::minutes(mm) + TimeDelta::seconds(ss))
}

/// Convert a date string in "M/D/YYYY" format to an optional NaiveDate
fn from_date_string<'de, D>(deserializer: D) -> Result<Option<NaiveDate>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: &str = Deserialize::deserialize(deserializer)?;
    if s.is_empty() || s.trim().is_empty() {
        return Ok(None);
    }

    NaiveDate::parse_from_str(s, "%-m/%-d/%Y").map(Some).map_err(|e| {
        serde::de::Error::custom(format!("Unable to parse date '{}': {}", s, e))
    })
}

/// Parse a time string in "H:MM AM/PM" format to NaiveTime
fn parse_time<'de, D>(deserializer: D) -> Result<NaiveTime, D::Error>
where
    D: Deserializer<'de>,
{
    let s: &str = Deserialize::deserialize(deserializer)?;
    let format = format_description!("[hour padding:none repr:12]:[minute] [period]");
    let t = Time::parse(s, &format).map_err(|e| {
        serde::de::Error::custom(format!("Failed to parse time '{}': {}", s, e))
    })?;

    NaiveTime::from_hms_opt(t.hour().into(), t.minute().into(), t.second().into())
        .ok_or_else(|| {
            serde::de::Error::custom(format!("Invalid time components from '{}'", s))
        })
}

/// Parse an optional decimal value from a string
fn from_decimal_option<'de, D>(deserializer: D) -> Result<Option<Decimal>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: &str = Deserialize::deserialize(deserializer)?;
    if s.is_empty() {
        return Ok(None);
    }

    s.parse::<Decimal>()
        .map(|d| {
            Some(d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero))
        })
        .or(Ok(None))
}

/// Parse an optional UUID from a string
fn from_uuid_option<'de, D>(deserializer: D) -> Result<Option<Uuid>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: &str = Deserialize::deserialize(deserializer)?;
    if s.is_empty() {
        return Ok(None);
    }

    Uuid::parse_str(s)
        .map(Some)
        .map_err(|e| serde::de::Error::custom(format!("Invalid UUID '{}': {}", s, e)))
}
