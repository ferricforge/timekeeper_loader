-- Create Tasks Table
CREATE TABLE IF NOT EXISTS ProjectTasks (
  TaskId             GUID NOT NULL,
  ProjectId          GUID NOT NULL,
  SessionId          GUID NOT NULL,       -- Links task to project session
  TaskName           VARCHAR(255) NOT NULL,
  TaskDateTime       DATETIME NOT NULL,
  TaskDuration       INTEGER NOT NULL,    -- The duration in milliseconds
  TokenResponseId    GUID NULL,           -- Token/Response ID (typically GUID)
  TaskIdentifier     VARCHAR(255) NULL,   -- Flexible task identification field
  TaskIdentifierType VARCHAR(50) NULL,    -- Type of identifier (TaskId, PromptId, etc.)
  CONSTRAINT pk_Tasks PRIMARY KEY(TaskId),
  CONSTRAINT fk_TasksProjects FOREIGN KEY(ProjectId)
    REFERENCES Projects(ProjectId) ON DELETE CASCADE,
  CONSTRAINT fk_TasksSessions FOREIGN KEY(SessionId)
    REFERENCES ProjectSessions(SessionId) ON DELETE CASCADE
);
