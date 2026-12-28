CREATE TABLE "schema_migrations"("version" varchar NOT NULL PRIMARY KEY);
CREATE TABLE "ar_internal_metadata"(
  "key" varchar NOT NULL PRIMARY KEY,
  "value" varchar,
  "created_at" datetime(6) NOT NULL,
  "updated_at" datetime(6) NOT NULL
);
CREATE TABLE "authors"(
  "id" integer PRIMARY KEY AUTOINCREMENT NOT NULL,
  "name" varchar NOT NULL,
  "email" varchar(320),
  "bio" text,
  "rating" float DEFAULT 0.0,
  "active" boolean DEFAULT 1 NOT NULL,
  "created_at" datetime(6) NOT NULL,
  "updated_at" datetime(6) NOT NULL
);
CREATE TABLE sqlite_sequence(name,seq);
CREATE UNIQUE INDEX "index_authors_on_email" ON "authors"("email");
CREATE TABLE "books"(
  "id" integer PRIMARY KEY AUTOINCREMENT NOT NULL,
  "author_id" integer NOT NULL,
  "title" varchar DEFAULT 'Untitled' NOT NULL,
  "price" decimal(10,2),
  "pages" integer DEFAULT 0,
  "metadata" json DEFAULT '{}' NOT NULL,
  "cover" blob,
  "published_on" date,
  "isbn" varchar(13),
  "lowered" varchar GENERATED ALWAYS AS(lower(title)) VIRTUAL,
  "created_at" datetime(6) NOT NULL,
  "updated_at" datetime(6) NOT NULL,
  CONSTRAINT "fk_rails_53d51ce16a"
  FOREIGN KEY("author_id")
  REFERENCES "authors"("id")
  ON DELETE CASCADE,
  CONSTRAINT books_price_positive CHECK(price > 0)
);
CREATE INDEX "index_books_on_author_id" ON "books"("author_id");
CREATE UNIQUE INDEX "index_books_on_isbn" ON "books"(
  "isbn"
) WHERE isbn IS NOT NULL;
CREATE INDEX "index_books_on_lower_title" ON "books"(lower(title));
CREATE INDEX "index_books_on_title_desc" ON "books"(
  "title" COLLATE NOCASE DESC
);
CREATE TABLE "taggings"(
  "book_id" bigint NOT NULL,
  "tag" varchar NOT NULL,
  PRIMARY KEY("book_id", "tag")
) WITHOUT ROWID;
CREATE TABLE "events"(
  "id" integer PRIMARY KEY,
  "payload" text NOT NULL,
  "at" real
) STRICT;
CREATE VIEW "recent_books" AS SELECT id, title FROM books WHERE created_at > date('now', '-7 days')
/* recent_books(id,title) */;
CREATE TRIGGER books_touch AFTER UPDATE ON books BEGIN UPDATE books SET updated_at = CURRENT_TIMESTAMP WHERE id = NEW.id; END;
INSERT INTO "schema_migrations" (version) VALUES
('20240503120000');

