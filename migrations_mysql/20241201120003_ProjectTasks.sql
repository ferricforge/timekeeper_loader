-- Create Tasks Table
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
