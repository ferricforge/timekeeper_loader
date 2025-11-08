-- Create ProjectSessions Table (tracks continuous work periods)
CREATE TABLE IF NOT EXISTS ProjectSessions (
  SessionId       BINARY(16) NOT NULL UNIQUE,
  ProjectId       BINARY(16) NOT NULL,
  SessionStart    DATETIME NOT NULL,
  SessionEnd      DATETIME NOT NULL,
  StartDate       DATE NOT NULL,
  EndDate         DATE NOT NULL,
  SessionDuration BIGINT NOT NULL,
  SessionPay      DOUBLE NOT NULL,
  CONSTRAINT pk_ProjectSessions PRIMARY KEY(SessionId),
  CONSTRAINT fk_ProjectSessionsProjects FOREIGN KEY(ProjectId)
    REFERENCES Projects(ProjectId) ON DELETE CASCADE
);
