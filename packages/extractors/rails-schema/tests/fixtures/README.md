---
description: "rails-schema's goldens: a differential corpus of schema files and the output the Rust reader wrote for each"
---

# rails-schema's goldens

Each case in [`goldens.json`](goldens.json) is a repository (`repository`, a
directory here) and the definition's `inputs`. Its golden, in
[`goldens/`](goldens), is what `rails-schema` writes for it, byte for byte: the
extraction as `<name>.json`, or the failure as `<name>.txt`, and the
diagnostics it logs as `<name>.diagnostics.txt` when it logs any.

The cases are a differential corpus: their goldens are the output of the Rust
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

The goldens were written by the Rust reader: the `rails-schema` crate's
`tests/output.rs`, with the `active-record` library and `sql-ddl` (sqlparser
0.64), at commit `c8c75df09`, by:

```sh
PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-rails-schema --test output
```

`inflections-unicode`, whose rules read `\w`, `\d` and `\b` by Unicode and
POSIX classes by ASCII as the Rust reader's regular expressions did, was written
the same way later, by the same reader at `ad790a341`.

The SQLite dumps were written by sqlite3 3.54's `.schema --nosys` and
`.schema --indent` from the statements Rails' migrations run, with the
`schema_migrations` rows Rails appends. The PostgreSQL and MySQL dumps are
written by hand, as pg_dump 16 and mysqldump 8 (with Rails' `--no-data
--routines --skip-comments`) write them.

## Changing them

The Rust reader is gone: the Ruby library's golden test
([`test/golden_test.rb`](../../../sdk-ruby/rails/test/golden_test.rb)) holds the
library to every golden, byte for byte, and this crate's `tests/output.rs` holds
the built-in, the program run through its bridge, to them, its items in ID
order. A golden changes only when the output should: the library's golden test
writes them,

```sh
cd packages/extractors/sdk-ruby/rails
PROJECTIONS_UPDATE_GOLDEN=1 ruby -S rake test TESTOPTS=--name=/GoldenTest/
```

and every file it changed is read in review. A new case is an entry in
`goldens.json` and its repository here; its golden is then the Ruby reader's,
not a differential one.
