CREATE TABLE app.users (id bigint NOT NULL);
CREATE TABLE app.posts (id bigint, user_id bigint);
ALTER TABLE ONLY app.posts ADD CONSTRAINT p FOREIGN KEY (user_id) REFERENCES app.users(id);
CREATE INDEX i ON app.users (id);
