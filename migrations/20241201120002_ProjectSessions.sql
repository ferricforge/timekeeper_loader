-- Create ProjectSessions Table (tracks continuous work periods)
CREATE TABLE IF NOT EXISTS ProjectSessions (
  SessionId       GUID NOT NULL UNIQUE,
  ProjectId       GUID NOT NULL,
  SessionStart    TIMESTAMP NOT NULL,     -- When work session began
  SessionEnd      TIMESTAMP NOT NULL,     -- When work session ended
  StartDate       DATE NOT NULL,          -- Date when session started
  EndDate         DATE NOT NULL,          -- Date when session ended
  SessionDuration INTEGER NOT NULL,       -- The duration in milliseconds
  SessionPay      REAL NOT NULL,
  CONSTRAINT pk_ProjectSessions PRIMARY KEY(SessionId),
  CONSTRAINT fk_ProjectSessionsProjects FOREIGN KEY(ProjectId)
    REFERENCES Projects(ProjectId) ON DELETE CASCADE
);
