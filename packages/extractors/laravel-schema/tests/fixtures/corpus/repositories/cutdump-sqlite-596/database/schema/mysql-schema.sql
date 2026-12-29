CREATE TABLE IF NOT EXISTS "migrations" ("id" integer primary key autoincrement not null, "migration" varchar not null, "batch" integer not null);
CREATE TABLE IF NOT EXISTS "users" ("id" integer primary key autoincrement not null, "name" varchar not null, "email" varchar not null, "remember_token" varchar, "created_at" datetime, "updated_at" datetime, "score" numeric not null default '0', "active" tinyint(1) not null default '1', "role" varchar check ("role" in ('a', 'b')) not null default 'a');
CREATE UNIQUE INDEX "users_email_unique" on "users" ("email");
CREATE TABLE IF NOT EXISTS "pos