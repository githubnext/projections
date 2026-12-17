---
section: built-ins
---

- **`sql-schema`: the database schema your SQL declares, for teams without an ORM** (#PR). It reads a hand-written `schema.sql`, or replays migrations in the order their tool runs them (Flyway, golang-migrate, dbmate, goose, Liquibase formatted SQL, Atlas, sqlc's configuration, or plain numbered files), in PostgreSQL's, MySQL's or SQLite's dialect, and the `database` renderer draws the tables, views, columns, keys, indexes, checks, foreign keys and enums. It reads the files with sqlparser and never runs SQL or connects to a database, so it needs no `--trust`; statements it can't read are listed with bounded diagnostics. It's composable: a team reads its own conventions (an `-- @owner` comment, a `-- @pii` tag) with a small pass over the public [`sql-ddl`](packages/extractors/sql-ddl/README.md) library, which `rails-schema` now reads `db/structure.sql` with too, its output unchanged. See [its page](docs/builtins/extractors/sql-schema.md).
