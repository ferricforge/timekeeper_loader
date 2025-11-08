use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use timekeeper_dbi::{
    DatabaseInterface, DatabaseResult,
    model::{project, project_session, project_task, task_time},
};
use tracing::debug;
use uuid::Uuid;

/// CSV Project structure - represents a project with sessions from CSV data
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Project {
    pub project_id: Uuid,
    pub project_name: String,
    pub pay_rate: Decimal,
    pub sessions: Vec<ProjectSession>,
}

/// CSV ProjectSession structure - represents a work session within a project
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct ProjectSession {
    pub session_id: Uuid,
    pub project_id: Uuid,
    pub session_start: NaiveDateTime,
    pub session_end: NaiveDateTime,
    pub session_duration: i64,
    pub session_pay: Decimal,
    pub tasks: Vec<ProjectTask>,
}

/// CSV ProjectTask structure - represents a task within a project session
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct ProjectTask {
    pub task_id: Uuid,
    pub project_id: Uuid,
    pub session_id: Uuid,
    pub task_name: String,
    pub task_date_time: NaiveDateTime,
    pub task_duration: i64,
    pub token_response_id: Option<Uuid>,
    pub task_identifier: Option<String>,
    pub task_identifier_type: Option<String>,
    pub task_times: Vec<TaskTime>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct TaskTime {
    pub task_time_id: u64,
    pub task_id: Uuid,
    pub start_time: NaiveDateTime,
    pub end_time: NaiveDateTime,
}

/// Prepare and save a Project to the database
pub async fn add_project(
    csv_project: &Project,
    db: &DatabaseInterface,
) -> DatabaseResult<u64> {
    debug!(
        "Adding project {} with {} sessions",
        csv_project.project_name,
        csv_project.sessions.len()
    );

    // Create and insert the project
    let db_project = project::Project {
        project_id: csv_project.project_id,
        project_name: csv_project.project_name.clone(),
        pay_rate: csv_project.pay_rate,
    };

    let result = db.insert_project(&db_project).await?;
    debug!("Inserted project record");

    // Insert all sessions for this project
    add_project_sessions(&csv_project.sessions, db).await?;

    Ok(result)
}

async fn add_project_sessions(
    sessions: &[ProjectSession],
    db: &DatabaseInterface,
) -> DatabaseResult<u64> {
    for csv_session in sessions {
        // Insert the session
        let db_session = project_session::ProjectSession {
            session_id: csv_session.session_id,
            project_id: csv_session.project_id,
            session_start: csv_session.session_start,
            session_end: csv_session.session_end,
            start_date: csv_session.session_start.date(),
            end_date: csv_session.session_end.date(),
            session_duration: csv_session.session_duration,
            session_pay: csv_session.session_pay,
        };

        db.insert_project_session(&db_session).await?;

        // Insert all tasks for this session
        add_project_tasks(&csv_session.tasks, db).await?;
    }
    Ok(0)
}

async fn add_project_tasks(
    tasks: &[ProjectTask],
    db: &DatabaseInterface,
) -> DatabaseResult<u64> {
    for csv_task in tasks {
        let task = project_task::ProjectTask {
            task_id: csv_task.task_id,
            project_id: csv_task.project_id,
            session_id: csv_task.session_id,
            task_name: csv_task.task_name.clone(),
            task_date_time: csv_task.task_date_time,
            task_duration: csv_task.task_duration,
            token_response_id: csv_task.token_response_id,
            task_identifier: csv_task.task_identifier.clone(),
            task_identifier_type: csv_task.task_identifier_type.clone(),
        };

        db.insert_project_task(&task).await?;
        add_task_times(&csv_task.task_times, db).await?;
    }
    Ok(0)
}

async fn add_task_times(
    times: &[TaskTime],
    db: &DatabaseInterface,
) -> DatabaseResult<u64> {
    for csv_time in times {
        let task_time = task_time::TaskTime {
            task_time_id: 0,
            task_id: csv_time.task_id,
            start_time: csv_time.start_time,
            end_time: csv_time.end_time,
        };
        db.insert_task_time(&task_time).await?;
    }
    Ok(0)
}
