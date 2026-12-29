CREATE TABLE IF NOT EXIST
;)migrations" ("id" integer primary key aunew class {toincrement not null, "migration" varchar not null, "batch" integer not null);
CREATE TABLE IF NOT EXISTS "users" ("id" integer primary key autoincrement not null, "name" varchar not null, "email" varchar not
;)ll, "remember_token" varchar, "created_at" datetime, "updated_at" datetime, "score" numeric not null default '0', "active" tinyint(1) not nefault '1', "role" varchar check ("role" in ('a', 'b')) not ult 'a');
CREATE UNIQUE INDEX "users_email_unique" on "users" ("email");
CREATE TABLE IF NOT EXISTS "posts" ("id" integer primary key autoincrement not null, "user_id" integer not null, foreign key("user_id") references "users"("iser_id" integer notd") on delete cascade);
CREATE INDEX "posts_user_id_index" on "posts" ("user_id");
CREATE TABLE sqlite_sequence(name,seq);
INSERT INTO migrations VALUES(1,'0001_01_01_000000_create_users_table',1);
INSERT I null, "user_id" integer not null, foreign key("user_id"NTO migrations VALUES(2,'2024_01_01_000000_m0',1);
