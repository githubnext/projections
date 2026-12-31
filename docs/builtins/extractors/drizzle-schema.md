# Drizzle schema

`drizzle-schema` shows which tables, columns and keys changed between two
revisions of a [Drizzle ORM](https://orm.drizzle.team) project.

<!-- generated: facts -->

- ID: `drizzle-schema`
- Extraction schema: [`database/v0`](../../reference/schemas/database.md)
- Drawn by default with: [`database`](../renderers/database.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `**/drizzle.config.*`,
  `**/meta/_journal.json`, `**/snapshot.json`

<!-- end generated: facts -->

## When to use it

Use it if you commit the snapshots from `drizzle-kit generate`. Projections
reads the JSON without running your code or connecting to a database. It needs
Node.js 20.19 or newer (22.12 or newer on Node.js 22, as Drizzle Kit requires)
on `PATH`, outside the repository, to read them; it never uses the project's
`node_modules`.

Changes to `schema.ts` appear in the diagram once you generate and commit a new
snapshot. Before the first migration, Projections reports the schema as
[absent](../../contracts/extractions.md#presence).

## What it reads

The supported snapshot versions depend on the database. Turso uses the SQLite
format.

| drizzle-kit | PostgreSQL | MySQL | SQLite |
| ----------- | ---------- | ----- | ------ |
| 0.x         | 7          | 5     | 6      |
| 1.0 RC      | 10         | 6     | 7      |

For **0.x**, the last entry in `meta/_journal.json` selects the snapshot in
`meta/<prefix>_snapshot.json`. Run `drizzle-kit up` to upgrade older snapshots.

For **1.0 RC**, commit each migration folder with both `migration.sql` and
`snapshot.json`. A missing parent snapshot stops extraction. If a 0.x journal
remains after an upgrade, Projections ignores it and warns you.

On PostgreSQL, Drizzle Kit's own `reconstruct()` replays the migrations from the
first snapshot. A history with two or more latest migrations, such as two
branches that each added a migration, fails: reading either one alone would drop
the other's changes, and only Drizzle Kit can combine them
([0118](../../../.decisions/0118-extractors-take-a-tools-reading-from-the-tool.md)).
Merge them with `drizzle-kit generate`, which writes a merge migration, and
commit it. The failure names the latest migrations and gives Drizzle Kit's own
message. Run `drizzle-kit check` to see whether the branches conflict.

MySQL and SQLite store the full schema each time. If two branches have different
latest snapshots, merge them first.

## Options

<!-- generated: inputs -->
<!-- prettier-ignore -->
| Input | Meaning |
|---|---|
| `config` | Config file relative to the project root. By default, look for `drizzle.config.*`. |
| `out` | Migrations folder relative to the project root. Overrides `config`. By default, look for migrations and read the config's `out`. |

<!-- end generated: inputs -->

When there are several `drizzle.config.*` files, `projections explore` suggests
a projection for each one. Otherwise, it suggests one per migrations folder.

A config file's `out` path is relative to that file and defaults to `./drizzle`.
For example, if `apps/api/drizzle.config.ts` sets `out: "./db/migrations"`, set
`inputs.config` to `apps/api/drizzle.config.ts` or `inputs.out` to
`apps/api/db/migrations`. Use `inputs.out` for computed paths such as
`process.env.OUT`.

## What a comparison shows

In the
[library example](../../../packages/extractors/drizzle-schema/tests/fixtures/schemas/pg-2.ts),
the second migration makes `lending.loans.member_id` required and changes
`ON DELETE SET NULL` to `ON DELETE CASCADE`. Deleting a member now deletes their
loans too.

The diagram shows both changes on the `member_id` row. It also shows changes to
types, defaults, indexes, checks, views and PostgreSQL enums. Source links open
the snapshot at the relevant line.

A rename changes the table or column ID, so it appears as a removal and an
addition. To show a single change, map the old ID to the new one in the
projection's `correspondence`.

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "drizzle-schema",
  "id": "drizzle-schema",
  "renderer": "database",
  "title": "Drizzle schema"
}
```

<!-- end generated: definition -->

## Limitations

- Projections doesn't parse migration SQL. If `drizzle-kit generate --custom`
  writes an empty `deltas` array, the diagram won't show your SQL changes.
- Links between tables come from foreign keys. Projections doesn't read
  Drizzle's `relations()` declarations.
- The diagram omits sequences, roles, privileges, row-level security policies,
  view columns and views declared with `.existing()`.
- Projections hides primary key names and any foreign key or unique constraint
  name that matches drizzle-kit's naming conventions, including one PostgreSQL
  shortened. On PostgreSQL, a name longer than 63 bytes shows as PostgreSQL
  stores it: its first 63 bytes.
- Index comparisons ignore operator classes, storage parameters, null ordering
  and `CONCURRENTLY`.

## Related

- [Database renderer](../renderers/database.md)
- [Prisma schema](prisma-schema.md)

## How it works

The built-in is the snapshot reader of the TypeScript library
[`@githubnext/projections-drizzle`](../../../packages/extractors/drizzle-typescript/README.md),
which Projections ships with the CLI and runs with the machine's Node.js until
the library publishes to npm. The
[package README](../../../packages/extractors/drizzle-schema/README.md)
describes the output and how to extend it.
