-- migrate:up
CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE) STRICT;
CREATE TABLE note_tags (
  note_id INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tags (id),
  PRIMARY KEY (note_id, tag_id)
) WITHOUT ROWID;
ALTER TABLE notes RENAME COLUMN body TO content;

-- migrate:down
DROP TABLE note_tags;
DROP TABLE tags;
