---
description: "rails-schema's differential corpus: schema files and the output the Rust reader wrote for each, packed as JSON Lines"
---

# rails-schema's differential corpus

The corpus is packed into two JSON Lines files in [`corpus/`](corpus), so that
its 140-odd files don't each add a path to the repository:

- [`repositories.jsonl`](corpus/repositories.jsonl): a line per repository, by
  name, `{"name", "files"}`, each file `{"path", "text"}`, or `{"path",
  "base64"}` for bytes that aren't UTF-8, byte for byte (a byte order mark and
  CRLF line endings included), by path.
- [`cases.jsonl`](corpus/cases.jsonl): a line per case, in order,
  `{"name", "repository", "inputs", ...}` and its capture, what `rails-schema`
  wrote for it, byte for byte: `extraction` (the extraction as pretty JSON) or
  `failure` (the failure's text), and `diagnostics`, the log, when it logged
  anything. A case whose repository is one of the fixture directories here,
  which other tests read too (`storefront`, `legacy`, `storefront-sql`), names
  it as `directory` instead.

The tests materialize each case's repository into a directory of their own and
run the case on it.

The cases are a differential corpus: their captures are the output of the Rust
reader that `rails-schema` was before it moved to Ruby, so the Ruby reader is
held to it. They cover:

- the fixtures the built-in started with (`storefront`, `legacy`,
  `storefront-sql`) and the cases its Rust tests pinned (`before` through
  `absent`);
- `db/structure.sql` dumps written as each database's dump tool writes them:
  pg_dump's (`pg-dump`, and `pg-unusual`, with the statements Rails' schema
  dumper doesn't read: partitions, domains, policies, rules, composite and range
  types), mysqldump's and MariaDB's (`mysql-dump`, `mysql-unusual`: conditional
  comments, `DELIMITER` blocks, views, triggers and procedures), and sqlite3's
  `.schema`, written by sqlite3 itself (`sqlite-dump`, `sqlite-indent`,
  `sqlite-fts`, `sqlite-legacy`), and dumps that are empty, unterminated or in
  CRLF lines (`sql-*`);
- `db/schema.rb` as Rails dumps it for PostgreSQL, MySQL and SQLite
  (`rb-postgres`, `rb-mysql`, `rb-sqlite`), the statements the reader skips
  (`rb-skipped`), Ruby's literal syntax (`rb-edge`), schemas
  (`rb-namespace`), inflections (`inflections*`), several databases
  (`multi-sql*`), snapshots (`snapshot*`) and invalid inputs (`input-*`).

## Where they came from

The captures were written by the Rust reader, as golden files beside the
repositories they were written for: the `rails-schema` crate's
`tests/output.rs`, with the `active-record` library and `sql-ddl` (sqlparser
0.64), at commit `c8c75df09`, by:

```sh
PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-rails-schema --test output
```

`inflections-unicode`, whose rules read `\w`, `\d` and `\b` by Unicode and
POSIX classes by ASCII as the Rust reader's regular expressions did, was written
the same way later, by the same reader at `ad790a341`. They were then packed
here unchanged, every capture checked equal to its golden file byte for byte
before the files were removed.

The SQLite dumps were written by sqlite3 3.54's `.schema --nosys` and
`.schema --indent` from the statements Rails' migrations run, with the
`schema_migrations` rows Rails appends. The PostgreSQL and MySQL dumps are
written by hand, as pg_dump 16 and mysqldump 8 (with Rails' `--no-data
--routines --skip-comments`) write them.

## Changing them

The Rust reader is gone: the Ruby library's golden test
([`test/golden_test.rb`](../../../sdk-ruby/rails/test/golden_test.rb)) holds the
library to every capture, byte for byte, and this crate's `tests/output.rs`
holds the built-in, the program run through its bridge, to them, its items in ID
order. A capture changes only when the output should: the library's golden test
rewrites them in place, each case's line in order with its fields in order,

```sh
cd packages/extractors/sdk-ruby/rails
PROJECTIONS_UPDATE_GOLDEN=1 ruby -S rake test TESTOPTS=--name=/GoldenTest/
```

and every capture it changed is read in review. A new case is a line of
`cases.jsonl`, and its repository a line of `repositories.jsonl`; its capture is
then the Ruby reader's, not a differential one.
