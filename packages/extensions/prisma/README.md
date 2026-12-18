---
description: A Projections extension for Prisma 8. Reads the contract.json a Prisma 8 project commits and builds its database schema. Experimental.
---

# @projections/prisma (experimental)

A Projections extension for Prisma 8, versioned and installed separately from
Projections: a project adds it with its package manager, like any other
development dependency. It reads the data contract a Prisma 8 project commits,
`contract.json`, and builds a `database/v0` extraction of its tables, columns,
keys, indexes, foreign keys and enums, which the built-in `database` renderer
draws. `@projections/prisma` is a working name; the package isn't published yet,
and it stays experimental until Prisma 8.0 ships.

Prisma 8 writes its schema in a new Prisma Schema Language or in TypeScript, and
emits `contract.json` from either: a deterministic, versioned description of the
database that Prisma documents for tools
([Data Contract](https://github.com/prisma/orm/blob/main/docs/architecture%20docs/subsystems/1.%20Data%20Contract.md)).
Prisma 8 projects commit it, so reading it runs nothing. The built-in
`prisma-schema` parses Prisma 5–7 schemas and can't read Prisma 8's.

## Use it

```sh
npm install --save-dev @projections/prisma @githubnext/projections-sdk
```

`.github/projections/schema/projection.json` runs its default extractor:

```json
{
  "id": "schema",
  "title": "Database schema",
  "extractor": {"command": ["node", "node_modules/@projections/prisma/dist/run.js"]},
  "renderer": "database",
  "inputs": {"contract": "prisma/contract.json"}
}
```

| Input      | Meaning                                                                                                                                                                                                     |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `contract` | The committed `contract.json` to read. Otherwise the revision's one `contract.json` that Prisma emitted, outside `migrations/` (Prisma's own snapshots) and `node_modules/`.                                |
| `emit`     | `true`: have the project's own Prisma 8 emit the contract for the run instead (`prisma contract emit --output-path`, offline, telemetry off). That runs the project's Prisma config, so it needs `--trust`. |
| `config`   | With `emit`, the Prisma config to emit with; Prisma's default is `prisma.config.ts`.                                                                                                                        |

A revision without the contract gives an absent extraction, so a comparison can
add or remove one. A contract whose `formatVersion` is newer than the extension
reads fails before anything else is read, naming the version. `emit` without the
project's `@prisma/orm-toolchain` installed fails with what to install. The
extension installs and downloads nothing.

It gives items the IDs `prisma-schema` gives the same tables, columns, enums and
constraints, so a project moving from Prisma 7 keeps them. A column's
`data.type` is its database type (`int4`, `text`, `uuid`) or its enum, with
`databaseType` adding the type's parameters (`varchar(160)`): the contract
records storage types, not Prisma 7's scalar names. Evidence names the contract
file without a line, since the contract records no source locations.

## Its building blocks

Everything the default extractor runs is exported, so a team's own extension
imports it and adds its conventions, without forking it:

- **The reader.** `read(context)` reads the revision's contract (or emits it),
  typed as `Contract`, and records where it came from.
  `parseContract(text, source)` checks and types one, naming `source` (its path)
  in what it reports. `tables(contract)` lists each table with its namespace.
- **The default build.** `defaults(options)` is the named passes `enums`,
  `tables`, `keys`, `foreign-keys` and `many-to-many` (`PASS_ENUMS` and the
  rest), whose bodies are `addEnums(flow)`, `addTables(flow)` and so on.
  `build(analysis, passes)` runs passes over a contract. Put a pass of your own
  before or after one of them, or replace or remove one, with `before`, `after`,
  `replace` and `without`. `tableId`, `columnId` and `enumId` give the IDs the
  default build uses, so your pass can link to what it built.
- **The default entry point.** `extract(context, compose?)` reads and builds an
  extraction, by default with `defaults`. `main(compose?)` runs it as an
  extractor process: the request on stdin and the extraction on stdout.

The default build's IDs start with `table:`, `column:`, `constraint:` and
`enum:`. Add your items in a namespace of your own with `flow.graph.draw`, which
rejects the default build's.

## A team's extension

[`examples/extensions/prisma-soft-delete`](../../../examples/extensions/prisma-soft-delete/README.md)
is a team's repository whose tables with a `deleted_at` column are soft-deleted.
Its extension is one file that imports this package and adds one pass:

```ts
import {defaults, main, PASS_TABLES, tableId, tables, type ContractPass} from '@projections/prisma'

const softDelete: ContractPass = {
  name: 'soft-delete',
  run(flow) {
    const {contract} = flow.analysis
    for (const [namespace, name, table] of tables(contract)) {
      if (!('deleted_at' in table.columns)) continue
      const id = `soft-delete:${name}`
      flow.graph.draw({id, kind: 'soft-delete', label: `${name} (soft-deleted)`, data: {column: 'deleted_at'}})
      flow.graph.connect({kind: 'soft-deletes', from: id, to: tableId(contract, namespace, name)})
    }
  },
}

await main(options => defaults(options).after(PASS_TABLES, softDelete))
```

Its definition runs that file instead of the default extractor. Its extraction
keeps every item the extension builds and adds `soft-delete:customers`.
[`example.test.ts`](test/example.test.ts) runs both through the extractor
protocol and checks exactly that.
