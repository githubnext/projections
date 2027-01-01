---
description: "Build a database diagram from Drizzle migrations or an exported PostgreSQL schema"
---

# @githubnext/projections-drizzle

Use the snapshot reader to review migrations for PostgreSQL, MySQL or SQLite.
For PostgreSQL, you can also point the schema reader at a TypeScript module to
see edits before running `drizzle-kit generate`.

## Try it locally

The package is unpublished. Use Node.js 22.18 or later and Projections 0.14.0.
From a Projections checkout with dependencies installed, run
`npm run tools -- build packages/extractors/drizzle-typescript`. Save the
example below as `.github/projections/schema/projection.json` and run
`projections show -p schema --trust` to see the library fixture.

```json
{
  "id": "schema",
  "title": "Library database",
  "extractor": {"command": ["node", "node_modules/@githubnext/projections-drizzle/dist/run.js"]},
  "renderer": "database",
  "inputs": {"out": "packages/extractors/drizzle-schema/tests/fixtures/library/postgresql/1.0/drizzle"},
  "execution": {"scope": ["packages/extractors/drizzle-schema/tests/fixtures/library/postgresql/1.0/drizzle"]}
}
```

To try it in another repository, pack the workspace with
`npm pack -w @githubnext/projections-drizzle`. Install the resulting tarball as
a development dependency alongside the
[TypeScript SDK](../../../docs/guides/write-an-extractor.md#1-install-the-sdk).

## The `drizzle-schema` built-in

The `drizzle-schema` built-in is this package's snapshot reader: Projections
ships it bundled with the CLI and runs it with the machine's Node.js 20.19 or
newer (22.12 or newer on Node.js 22, as Drizzle Kit requires), without
`--trust`, until the package publishes to npm. Use it as is with
`"extractor": "drizzle-schema"`. To compose stages of your own, run the package
from a program of your own instead ([Extending](#extending)): keep your
projection ID, `database` renderer and any `out` or `config` input, replace the
extractor with the command above, and include your migrations in the scope. For
the default folder, use these fields:

```json
{
  "inputs": {"out": "drizzle"},
  "execution": {"scope": ["drizzle"]}
}
```

Both Node commands require `--trust` because Projections runs an installed
package. They read the same as the built-in: the same entity IDs and source
locations.

## Read migrations

Omit `out` to discover a single migrations directory. If there are several,
choose one with `out` or set `config` to a Drizzle config with a literal `out`.
Include the config and migrations in the scope. The reader never runs the config
or imports the schema. If the config computes its output path, set `out`
directly.

The reader follows the last journal entry in Drizzle Kit 0.x. For 1.0 RC it
reads each migration's `snapshot.json` beside `migration.sql`. PostgreSQL uses
Drizzle's `up()` for older snapshots and `reconstruct()` for migration
histories. MySQL and SQLite store full snapshots in both formats.

A history with two or more latest migrations, such as two branches that each
added a migration, fails: reading one alone would drop the other's changes, and
only Drizzle Kit can combine them. Generate a merge migration with
`drizzle-kit generate` and commit it. The failure names the latest migrations
and gives Drizzle Kit's own message.

## Read a PostgreSQL module

Replace the command, inputs and scope in the library example with these fields.

```json
{
  "extractor": {"command": ["node", "node_modules/@githubnext/projections-drizzle/dist/run-schema.js"]},
  "inputs": {"schema": "src/db/schema.ts"},
  "execution": {"scope": ["src/db", "package.json"]}
}
```

This command **executes the module and its imports**. Use `--trust` only with
code you trust. Export tables by name and include the files they import in the
scope. If the project needs a TypeScript loader, pass it to Node (for example,
`node --import tsx`). Drizzle returns no declaration lines, so the diagram links
to the entry module.

For drizzle-orm 0.x, install the matching drizzle-kit 0.x in the app. If your
Drizzle config sets `casing`, set `inputs.casing` to the same value
(`snake_case` or `camelCase`). This affects only columns without an explicit
database name. Omit `casing` for 1.0 RC.

## Extending

Both commands run the same stages. `read(request, options)` finds the migrations
and builds the model before the pipeline runs. Use `before(DRIZZLE.ENTITIES, …)`
to change the model: `DRIZZLE.ENTITIES` creates the items, then
`DRIZZLE.RELATIONSHIPS` links them. If you extended the Rust library
`projections-extractor-drizzle`, which this replaces, its `STAGE_FILES`,
`STAGE_ROWS` and `STAGE_SCHEMA` are `read()`, and its `STAGE_ENTITIES` is
`DRIZZLE.ENTITIES`.

The pipeline factory gets the validated Drizzle options and the full `inputs`
object. For example, set `"softDeleteColumn": "deleted_at"` in `inputs` to mark
tables that have that column.

```ts
import {defaults, DRIZZLE, run} from '@githubnext/projections-drizzle'

await run((_options, inputs) =>
  defaults().before(DRIZZLE.ENTITIES, {
    name: 'library/soft-delete',
    run({analysis}) {
      for (const table of analysis.tables) {
        if (table.columns.some(column => column.name === inputs.softDeleteColumn)) table.data.softDelete = true
      }
    },
  }),
)
```

For schema modules use `runSchema` from
`@githubnext/projections-drizzle/schema`. To add your own entities or links,
insert a stage after `DRIZZLE.ENTITIES` and use `graph.draw()` or
`graph.connect()`. The [extension tests](test/schema.test.ts) exercise both
approaches, and [`extend.test.ts`](test/extend.test.ts) composes one on top of
the built-in.
