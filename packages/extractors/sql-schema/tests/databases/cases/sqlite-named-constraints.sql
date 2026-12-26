-- dialect: sqlite
-- SQLite's catalog drops the names keys are declared with, but its CREATE TABLE keeps them.
CREATE TABLE teams (id INTEGER, code TEXT, CONSTRAINT teams_key PRIMARY KEY (id), CONSTRAINT teams_code UNIQUE (code));
CREATE TABLE people (
  id INTEGER PRIMARY KEY,
  team_id INTEGER CONSTRAINT people_team REFERENCES teams (id),
  email TEXT CONSTRAINT people_email UNIQUE,
  manager_id INTEGER,
  CONSTRAINT people_manager FOREIGN KEY (manager_id) REFERENCES people (id)
);
