CREATE TABLE "books" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "title" varchar);
CREATE VIRTUAL TABLE books_search USING fts5(title, content='books', content_rowid='id')
/* books_search(title) */;
CREATE TABLE 'books_search_data'(id INTEGER PRIMARY KEY, block BLOB);
CREATE TABLE 'books_search_idx'(segid, term, pgno, PRIMARY KEY(segid, term)) WITHOUT ROWID;
CREATE TABLE 'books_search_docsize'(id INTEGER PRIMARY KEY, sz BLOB);
CREATE TABLE 'books_search_config'(k PRIMARY KEY, v) WITHOUT ROWID;
