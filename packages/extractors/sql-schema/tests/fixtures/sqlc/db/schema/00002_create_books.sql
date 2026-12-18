-- +goose Up
-- +goose StatementBegin
CREATE TABLE books (
  id        BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,
  author_id BIGINT NOT NULL,
  title     VARCHAR(255) NOT NULL,
  FOREIGN KEY (author_id) REFERENCES authors (id)
);
-- +goose StatementEnd

-- +goose Down
DROP TABLE books;
