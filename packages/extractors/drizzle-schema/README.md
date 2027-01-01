---
description: "The built-in extractor for Drizzle ORM migration snapshots (database/v0)"
---

# Drizzle schema (`database/v0`)

`drizzle-schema` is the snapshot reader of the TypeScript library
[`@githubnext/projections-drizzle`](../drizzle-typescript/README.md), its
[default stages](../drizzle-typescript/README.md) run by its own entry,
[`src/run.ts`](src/run.ts). Until the library publishes to npm, the CLI ships it
bundled with the parts of Drizzle Kit it reads histories with, as one program
that runs with the machine's Node.js 20.19 or newer (22.12 or newer on
Node.js 22)
([0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)).
This crate describes the built-in and holds what runs without Node: the
extraction of a revision with nothing to read, and the rules for which files are
a config or a migrations folder, which `projections explore` uses. The
[user guide](../../../docs/builtins/extractors/drizzle-schema.md) lists
supported snapshots and explains how to select a migrations folder.

## Extraction

PostgreSQL table IDs include the schema, even for `public`. For example,
`table:public/books` and `table:archive/books` appear as `books` and
`archive.books`. MySQL and SQLite use `table:books`.

The [database SDK](../sdk/src/database.rs) percent-encodes each part of an ID.
The `id` column of `public.books` has the ID `column:table%3Apublic%2Fbooks/id`.

<!-- prettier-ignore -->
| Entity | Data |
|---|---|
| `table` | PostgreSQL `namespace` and `rowLevelSecurity` when enabled |
| `column` | `table`, `type`, `nullable`, `primaryKey`, `list`, `hasDefault`, `default` and, where applicable, `dimensions`, `autoIncrement`, `identity`, `generated`, `generatedType` |
| `constraint` | `table`, `type`, `columns` and an optional `databaseName` |
| `enum` | PostgreSQL `namespace` and `values` |
| `view` | `definition`, `materialized` and PostgreSQL `namespace` |

A PostgreSQL item's `namespace` is its schema, left out for the default
`public`, as `database/v0` writes the default schema.

Primary keys and unique constraints use their columns as part of the ID. Foreign
keys also include the target table, so changing `onDelete` or `onUpdate`
preserves the ID. The `target` and `references` fields identify the referenced
table and columns.

Indexes and checks use their names. An index can record `orders`, `expressions`,
`where` and `method`. A unique index has `type: "unique"` and `index: true`,
except where MySQL and SQLite write a unique constraint as a plain unique index,
which reads as the constraint. A check stores its SQL in `expression`.

| Relationship  | From        | To                   |
| ------------- | ----------- | -------------------- |
| `contains`    | Table       | Column or constraint |
| `constrains`  | Constraint  | Column               |
| `references`  | Foreign key | Target table         |
| `foreign-key` | Column      | Referenced column    |
| `enum-type`   | Column      | Enum                 |

The `metadata` object records `dialect`, `migrations`, `format`, `latest`,
`sources` and `limitations`.

## Extending

Compose a stage of your own on top of the library's `defaults()` in a program of
your own, as the [library's README](../drizzle-typescript/README.md) shows, and
run it as a custom extractor.
[`extend.test.ts`](../drizzle-typescript/test/extend.test.ts) adds an owner for
each table this way.

## Tests

The library's tests
(`npm run tools -- test packages/extractors/drizzle-typescript`) read every
[fixture](tests/fixtures/README.md) and compare the two snapshot formats after
each migration against the expected extractions in `tests/fixtures/expected`.
This crate's tests (`cargo test -p projections-extractor-drizzle-schema`) check
what it decides without Node against the same files.
