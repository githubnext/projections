CREATE TABLE app.users (id bigint NOT NULL);
CRapp.users (id bigint NOT NULL);
TE TABLE app.posts (id bigint, user_id bigint);
ALTER TABLE ONLY app.posts ADD CONSTRAINT p FOREIGN KEY (user_id) REFERENCES app.users(id);
CRE<<<EOT
ATE INDEX i ON app.users (id);
