---
description: A Projections extractor for Prisma. Reads Prisma 8's contract.json, or a Prisma 5–7 schema with the project's own Prisma, and builds its database schema.
---

# @githubnext/projections-prisma

A Projections extractor for Prisma, versioned and installed separately from
Projections: a project adds it with its package manager, like any other
development dependency. It builds a `database/v0` extraction of a Prisma data
model's tables, columns, keys, indexes, foreign keys and enums, which the
built-in `database` renderer draws, with two readers:

- **Prisma 8:** the data contract a Prisma 8 project commits, `contract.json`
  (`@githubnext/projections-prisma`, below).
- **Prisma 5, 6 and 7:** the project's `.prisma` files, read by the project's
  own installed Prisma (`@githubnext/projections-prisma/schema`; see
  [Prisma 5–7](#prisma-57)).

Prisma 8 writes its schema in a new Prisma Schema Language or in TypeScript, and
emits `contract.json` from either: a deterministic, versioned description of the
database that Prisma documents for tools
([Data Contract](https://github.com/prisma/orm/blob/main/docs/architecture%20docs/subsystems/1.%20Data%20Contract.md)).
Prisma 8 projects commit it, so reading it runs nothing. This package is
Projections' Prisma extractor
([decision 0116](https://github.com/githubnext/projections/blob/main/.decisions/0116-prisma-read-by-the-prisma-package.md)):
the built-in `prisma-schema` runs it, bundled with the CLI until the package
publishes to npm, with its own inputs: the same IDs, so a project that moves
from the built-in to the package keeps its items' history.

## Use it

The package is released with the CLI and has the same version, and it requires
`@githubnext/projections-sdk` at exactly that version. Install the version that
matches your `projections --version`. Neither is on npm yet: each
[GitHub release](https://github.com/githubnext/projections/releases) attaches
them as `githubnext-projections-prisma-<version>.tgz` and
`githubnext-projections-sdk-<version>.tgz`, each with a `.sha256` and the
release's attestation. Run as a custom extractor, it needs Node.js 22.12 or
newer, as the SDK does; the built-in `prisma-schema`, which the CLI bundles,
runs on Node.js 20 or newer. Install both from their URLs in one command, so npm
finds the SDK the package requires:

```sh
version=$(projections --version | cut -d' ' -f2)
release="https://github.com/githubnext/projections/releases/download/v$version"
npm install --save-dev "$release/githubnext-projections-prisma-$version.tgz" "$release/githubnext-projections-sdk-$version.tgz"
```

When you upgrade the CLI, install both again at its version.

`.github/projections/schema/projection.json` runs its default extractor:

```json
{
  "id": "schema",
  "title": "Database schema",
  "extractor": {"command": ["node", "node_modules/@githubnext/projections-prisma/dist/run.js"]},
  "renderer": "database",
  "inputs": {"contract": "prisma/contract.json"}
}
```

| Input        | Meaning                                                                                                                                                                                                                                                                                                                                                       |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `contract`   | The committed `contract.json` to read. Otherwise the revision's one `contract.json` that Prisma emitted, outside `migrations/` (Prisma's own snapshots) and `node_modules/`.                                                                                                                                                                                  |
| `emit`       | `true`: have the project's own Prisma 8 emit the contract for the run instead (`prisma contract emit --output-path`, offline, telemetry off). That runs the project's Prisma config, so it needs `--trust`.                                                                                                                                                   |
| `config`     | With `emit`, the Prisma config to emit with; Prisma's default is `prisma.config.ts`.                                                                                                                                                                                                                                                                          |
| `namespaces` | `"all"`: name the default database schema in IDs too (`table:public/User`), as `prisma-schema` does for a Prisma 7 model that declares `@@schema("public")`. The contract can't tell that from the default, so a project moving from a multi-schema Prisma 7 schema sets it to keep its items' history. Otherwise (`"named"`) the default schema is left out. |
| `snapshot`   | A pre-exported `database/v0` extraction to read instead of a contract, as it is: its authority is `pre-exported database schema` and `metadata.snapshot` names it. A revision without it is absent.                                                                                                                                                           |

The extractor parses its inputs once, against `CONTRACT_OPTIONS` (JSON Schema,
written with TypeBox): an unknown input, or one of the wrong type, fails naming
it (`inputs.emit must be boolean`). `contract`, `emit` and `snapshot` are
alternatives: give one at most. A revision without the contract gives an absent
extraction, so a comparison can add or remove one. A contract whose
`formatVersion` is newer than the extractor reads fails before anything else is
read, naming the version. `emit` without the project's `@prisma/orm-toolchain`
installed fails with what to install. The extractor installs and downloads
nothing.

It gives items the IDs `prisma-schema` gives the same tables, columns, enums and
constraints, so a project moving from Prisma 7 keeps them. A column's
`data.type` is its database type (`int4`, `text`, `uuid`) or its enum, with
`databaseType` adding the type's parameters (`varchar(160)`): the contract
records storage types, not Prisma 7's scalar names. An index column's order
(`sort(placedAt, Desc, nulls: Last)`) is its field's `sortOrder`
(`desc nulls last`), as `prisma-schema` writes a Prisma 7 `sort:` (`desc`). A
partial index's predicate is `data.where`, and an index type's options are
`data.options`. An expression index (`@@index(expression: …)`) has no fields:
its SQL is `data.expression`.

How keys are identified:

- **An index Prisma 8 named itself** (written without `map:`; the contract
  records the `prefix` it hashed) is identified by what Prisma identifies it by,
  always: its content, not its name. Prisma refuses two with the same content
  and keeps apart two with one prefix. That is its columns, each its name as
  JSON with its order after the quotes when it gives one, or an expression
  index's SQL as JSON, then ` using <type>`, ` with <options>` (JSON, keys in
  order) and ` where <predicate>` when it has them:
  `index/["placed_at" desc nulls last]`, `index/["slug"] using hash`,
  `index/["slug"] using btree with {"fillfactor":"70"}`,
  `index/["email"] where deleted_at IS NULL`, `unique/"lower(handle)"`. Each
  keeps its own ID whatever else the table has, and a column named
  `placed_at desc` is `["placed_at desc"]`, apart from `["placed_at" desc]`. One
  with none of these has the column-only ID `prisma-schema` gives
  (`index/["slug"]`). SQL and option values are in the ID as Prisma compares
  them (whitespace collapsed, keeping a line comment's line break; `70` and
  `"70"` one value, and empty options none), so respelling them keeps the ID,
  while the label and data keep the contract's spelling. Changing its columns,
  an order, its SQL, method, options or predicate changes the ID, so a
  comparison shows the index removed and added, as the database drops and
  recreates it.
- **Every other key** is identified as `prisma-schema` identifies it: by the
  name the schema gave it (`map:`), or by its column names when it has Prisma
  7's conventional name (`posts_slug_idx`), whatever order, method, options or
  predicate it has. Prisma 7 refuses two keys with one name, so these never
  collide, and a contract `prisma7Schema` emits gives `prisma-schema`'s IDs.
- **One case still collides:** an index with Prisma 7's conventional name for
  its columns, written with `map:` in a Prisma 8 schema, beside an index Prisma
  8 named on the same columns with no order, method, options or predicate. Both
  are `index/["a"]`, and the extraction keeps only the first. Give the first
  another `map:` name, or drop its `map:`.

Evidence names the contract file without a line, since the contract records no
source locations.

## Its building blocks

Everything the default extractor runs is exported, so a team's own extractor
imports it and adds its conventions, without forking it:

- **The reader.** `read(request, options)` reads the revision's contract (or
  emits it), typed as `Contract`, and records where it came from. `options` are
  the parsed inputs (`contractOptions(request)`). `parseContract(text, source)`
  checks and types one, naming `source` (its path) in what it reports.
  `tables(contract)` lists each table with its namespace.
- **The default build.** `defaults(options)` is a pipeline of the named stages
  `prisma/enums`, `prisma/tables`, `prisma/keys`, `prisma/foreign-keys` and
  `prisma/many-to-many` (`PRISMA.ENUMS` and the rest), each made by its factory
  (`enumsStage()`, `tablesStage()`, `keysStage()`, `foreignKeysStage()` and
  `manyToManyStage()`), whose bodies are `addEnums(context)`,
  `addTables(context)` and so on. `build(analysis, pipeline)` runs a pipeline
  over a contract. Put a stage of your own before or after one of them, or
  replace or remove one, with `before`, `after`, `replace` and `without`, and
  name it in a namespace of your own (`shop/soft-delete`): a stage's name is its
  namespace, a slash and its own name. `tableId`, `columnId` and `enumId` give
  the IDs the default build uses, so your stage can link to what it built.
- **The default entry point.** `extract(request, compose?)` reads and builds an
  extraction, by default with `defaults`; `compose` gets the parsed options.
  `extractWith(request, options, compose?)` does the same with options already
  parsed. `contractRequest(request)` turns the SDK's `Request` (from stdin, or
  `fixtureRequest` in a test) into what the reader reads. `run(compose?)` runs
  it as an extractor process: the request on stdin and the extraction on stdout.

A contract's late-bound namespace (`unbound`, or `__unbound__` as earlier Prisma
8 releases spell it) is the database's default schema, as PostgreSQL's `public`
is, so it's left out of IDs.

`@githubnext/projections-prisma/library` exports the same building blocks
without the options' JSON Schema (`CONTRACT_OPTIONS`, which loads TypeBox),
`extract` and `run`, for a host that bundles them, such as Projections' own
`prisma-schema`.

The default build's IDs start with `table:`, `column:`, `constraint:` and
`enum:`. Add your items in a namespace of your own with `context.graph.draw`,
which rejects the default build's.

## A team's extractor

[`examples/extractors/prisma-soft-delete`](https://github.com/githubnext/projections/blob/main/examples/extractors/prisma-soft-delete/README.md)
is a team's repository whose tables with a `deleted_at` column are soft-deleted.
Its extractor is one file that imports this package and adds one stage:

```ts
import {defaults, PRISMA, run, tableId, tables, type ContractStage} from '@githubnext/projections-prisma'

const softDelete: ContractStage = {
  name: 'shop/soft-delete',
  run(context) {
    const {contract} = context.analysis
    for (const [namespace, name, table] of tables(contract)) {
      if (!('deleted_at' in table.columns)) continue
      const id = `soft-delete:${name}`
      context.graph.draw({id, kind: 'soft-delete', label: `${name} (soft-deleted)`, data: {column: 'deleted_at'}})
      context.graph.connect({kind: 'soft-deletes', from: id, to: tableId(contract, namespace, name)})
    }
  },
}

await run(options => defaults(options).after(PRISMA.TABLES, softDelete))
```

Its definition runs that file instead of the default extractor. Its extraction
keeps every item this package builds and adds `soft-delete:customers`.
[`example.test.ts`](https://github.com/githubnext/projections/blob/main/packages/extractors/prisma-typescript/test/example.test.ts)
runs both through the extractor protocol and checks exactly that.

## Prisma 5–7

`@githubnext/projections-prisma/schema` reads Prisma 5, 6 and 7 schemas with the
project's own Prisma: the schema engine its `prisma` CLI ships
(`build/prisma_schema_build_bg.wasm`), which `prisma validate` and
`prisma generate` run. A Prisma project installs no other Prisma package that
parses schemas, so the reader drives that engine directly. It finds the engine
only within the repository checkout, never above it, globally or through a link
out of it. The engine runs in V8's WebAssembly sandbox with no imports beyond
building errors and messages, so it can't read files, start programs or reach
the network: V8 is that boundary, and the run's timeout limits how long it runs.
It gives the items the built-in `prisma-schema` gives the same schema: same IDs,
same data, same evidence lines.

```json
{
  "id": "schema",
  "title": "Database schema",
  "extractor": {"command": ["node", "node_modules/@githubnext/projections-prisma/dist/run-schema.js"]},
  "renderer": "database",
  "inputs": {"schema": "prisma/schema.prisma"}
}
```

`schema` names a schema file or a folder of them, and `schemas` several. With
neither, the reader reads every `.prisma` file, as `prisma-schema` does.
`snapshot`, an alternative to both, names a pre-exported `database/v0`
extraction to read as it is, as the contract reader's does. The reader parses
its inputs once, against `SCHEMA_OPTIONS`; any other input fails, naming it,
including `prisma-schema`'s `conventions`, which this reader doesn't take (draw
documentation tags with [`tags`](#documentation-tags) instead). A revision
without schema files gives an absent extraction. An invalid schema fails with
Prisma's own message. Without the project's `prisma` installed, it fails with
what to install; it installs and downloads nothing.

- **The reader.** `read(request, options)` returns Prisma's data model (DMMF,
  typed as `Datamodel`), the datasource's provider, the schema's files and their
  `spans`. Prisma's DMMF has no source locations, so a light scanner records
  where each block, field and block attribute is, and what DMMF leaves out:
  which blocks are views, an enum's `@@schema`, and, for Prisma 5, `@db.*`
  native types and `onUpdate`.
- **The default build.** `schemaDefaults()` is a pipeline of the same named
  stages as the Prisma 8 reader's (`PRISMA.ENUMS`, `PRISMA.TABLES` and the
  rest); `tableId`, `columnId` and `enumId` give their IDs.
- **The default entry point.** `extractSchema(request, compose?)` reads and
  builds, giving `compose` the parsed options (`schemaRequest` turns a `Request`
  into what it reads); `extractSchemaWith(request, options, compose?)` takes
  them parsed, and `runSchema(compose?)` runs it as an extractor process.
- **A project of either generation.**
  `extractProject(request, options, builds?)` reads a project as `prisma-schema`
  does: the schema files `options` select, with the project's Prisma, or, for
  Prisma 8 schema files (marked `// use prisma-8`), the contract beside them
  (`locateContract`), else the revision's only `contract.json`, with the
  contract reader. `builds.schema` and `builds.contract` compose each reader's
  build. Schema files of both generations read together fail, naming the schema
  to select. `@githubnext/projections-prisma/schema/library` exports these
  building blocks without the options' JSON Schema and entry points.

DMMF keeps each model's, field's and enum value's `///` documentation comments,
so a team's stage reads its conventions there. This one marks each column whose
field's comment says `@pii`:

```ts
import {columnId, PRISMA, runSchema, schemaDefaults, type SchemaStage} from '@githubnext/projections-prisma/schema'

const pii: SchemaStage = {
  name: 'team/pii',
  run(context) {
    for (const model of context.analysis.datamodel.models) {
      for (const field of model.fields) {
        if (!field.documentation?.split('\n').some(line => line.trim() === '@pii')) continue
        const column = columnId(context.analysis, model, field.name)
        context.graph.draw({id: `pii:${column}`, kind: 'pii', label: `${model.name}.${field.name}`})
        context.graph.connect({kind: 'marks', from: `pii:${column}`, to: column})
      }
    }
  },
}

await runSchema(options => schemaDefaults(options).after(PRISMA.TABLES, pii))
```

[`schema.test.ts`](https://github.com/githubnext/projections/blob/main/packages/extractors/prisma-typescript/test/schema.test.ts)
checks the reader against every fixture `prisma-schema`'s own tests pin, and
checks this stage.

### Documentation tags

The convention Prisma teams most often have, a tag in a documentation comment,
is a ready-made stage: `tags(spec)`, named `prisma/tags` (`PRISMA.TAGS`), draws
each tag as data on the tables, views, columns and enums it documents: `true`
for the tag alone (`/// @pii`), its text when it has some (`/// @owner payments`
is `"payments"`), nothing without it. A tag written twice keeps its first. Put
it after the tables:

```ts
import {PRISMA, runSchema, schemaDefaults, tags} from '@githubnext/projections-prisma/schema'

await runSchema(options => schemaDefaults(options).after(PRISMA.TABLES, tags({pii: 'column', owner: ['table', 'view']})))
```

Each key of `spec` is the data key, drawn on the kinds it names (`'table'`,
`'view'`, `'column'` or `'enum'`, or a list of them); `{on, tag}` reads a tag of
another name (`{note: {on: 'column', tag: 'deprecated'}}`). `tags` throws,
before it draws anything, on a key or tag that isn't a name (a letter, then
letters, digits, `_`, `-` or `.`), a kind it isn't drawn on, or data the default
build already draws on that kind, such as a column's `type`. A value a tag can't
give as written, such as `@retention 30` as a number of days, is a stage of your
own, like the one above; `annotate(context, id, key, value)` gives an item the
default build drew data of your own, as `tags` does. A Prisma 8 contract records
no documentation comments, so the contract reader has no tags to read.
