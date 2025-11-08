-- Create Projects Table
CREATE TABLE IF NOT EXISTS Projects (
  ProjectId   GUID NOT NULL UNIQUE,
  ProjectName VARCHAR(255) NOT NULL,
  PayRate     REAL NOT NULL,
  CONSTRAINT pk_Projects PRIMARY KEY(ProjectId)
);
