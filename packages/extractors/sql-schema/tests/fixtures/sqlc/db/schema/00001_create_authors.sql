-- +goose Up
CREATE TABLE authors (
  id   BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
  name TEXT   NOT NULL,
  bio  TEXT
);

-- +goose Down
DROP TABLE authors;
