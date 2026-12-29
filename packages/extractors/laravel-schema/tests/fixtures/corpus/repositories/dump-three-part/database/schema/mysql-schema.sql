CREATE TABLE db.app.users (id bigint);
CREATE TABLE db.app.posts (id bigint, u bigint, FOREIGN KEY (u) REFERENCES db.app.users (id));
CREATE TABLE x. (id int);
