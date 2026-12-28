CREATE TABLE "plain" ("id" integer NOT NULL PRIMARY KEY, "name" varchar);
-- A comment; with a semicolon
CREATE INDEX "index_plain_on_name" ON "plain" ("name");
