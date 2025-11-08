-- Create Projects Table
CREATE TABLE IF NOT EXISTS Projects (
  ProjectId   BINARY(16) NOT NULL UNIQUE,
  ProjectName VARCHAR(255) NOT NULL,
  PayRate     DOUBLE NOT NULL,
  CONSTRAINT pk_Projects PRIMARY KEY(ProjectId)
);
