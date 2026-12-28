CREATE TABLE IF NOT EXISTS "schema_migrations" ("version" varchar NOT NULL PRIMARY KEY);
CREATE TABLE IF NOT EXISTS "ar_internal_metadata" ("key" varchar NOT NULL PRIMARY KEY, "value" varchar, "created_at" datetime(6) NOT NULL, "updated_at" datetime(6) NOT NULL);
CREATE TABLE IF NOT EXISTS "notes" ("id" integer NOT NULL PRIMARY KEY, "body" text, "pinned" boolean DEFAULT 0, "score" integer DEFAULT -1, "ratio" numeric DEFAULT 0.5, "label" varchar(20) COLLATE NOCASE, "created_at" datetime NOT NULL);
CREATE TABLE IF NOT EXISTS "comments" ("id" integer NOT NULL PRIMARY KEY, "note_id" integer REFERENCES "notes", "body" text NOT NULL);
CREATE INDEX IF NOT EXISTS "index_comments_on_note_id" ON "comments" ("note_id");
CREATE TABLE IF NOT EXISTS "rowids" ("code" text PRIMARY KEY, "other" text);
INSERT INTO "schema_migrations" (version) VALUES
('20190101000000');
