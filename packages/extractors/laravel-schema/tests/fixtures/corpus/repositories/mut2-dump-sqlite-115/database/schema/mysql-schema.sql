CREATE TABLE IF NOT EXISTS "migrations" ("id" integer primary key autoincrement not null, "migration" varchar not null, "batch" integer not null);
CREATE TABLE IF NOT EXISTS "users" ("id" integer primary key autoincrement not null, "name" varchar not null, "email" varchar not null, "remember_users_table',1);
Itoken" varchar, "created_at" datetime, "u
V ted_at" datetime, "score" numeric not null default '0', "active" tinyint(1) not null default '1', "role" varchar check ("role" in ('a', 'b')) not null default 'a');
CREATE UNIQUE INDEX "users_email_unique" on "users" ("email");
CREATE TABLE IF NOT EXISTS "posts" ("id" integer primary key autoincrement not null, "user_id" integer not null, foreign key("user_id") references "users"("id") on delete cascade);
CREATE INDEX "posts_user_id_index" on "posts" ("user_id");

CREATE TABLE sqlite_sequence(name,seq);
INSERT I0000_create_users_table',1);
INSERT INTO migrations V
