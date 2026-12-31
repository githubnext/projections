---
description: A Prisma data model as a database schema (database/v0), read by @githubnext/projections-prisma
---

# Prisma schema — `database/v0`

`prisma-schema` describes a Prisma data model as `table`, `view`, `column`,
`constraint` and `enum` entities. `contains`, `constrains`, `references`,
`foreign-key`, `enum-type` and `many-to-many` relationships connect them. Every
column has a string `data.type`. The extraction is the schema's **desired
model**, not the actual database, migrations, drift or generated SQL.

```json
{
  "id": "database",
  "extractor": "prisma-schema",
  "inputs": { "schema": "prisma/schema" }
}
```

- `inputs.schema`: one repository-relative schema file, or a schema folder.
- `inputs.schemas`: a nonempty array of schema files or folders; takes
  precedence over `schema`.
- A folder contributes every `.prisma` file beneath it, including nested
  folders, as Prisma's multi-file schemas (`prismaSchemaFolder`, and the
  `prisma/schema` folder convention) do.
- Without either input, all of the repository's `.prisma` files form one schema.
  Select explicitly when a repository contains independent schemas.
- `inputs.snapshot`: a pre-exported `database/v0` extraction; see below.
- `inputs.conventions` (deprecated): data fields from documentation tags; see
  [Conventions](#conventions).

## How schemas are read

The built-in is
[`@githubnext/projections-prisma`](../prisma-typescript/README.md)'s composition
([decision 0116](../../../.decisions/0116-prisma-read-by-the-prisma-package.md)):
`extractProject` from its `./schema/library`, in
[`src/prisma.ts`](src/prisma.ts), which the Node helper Projections ships runs
([`typescript-support`](../typescript-support/README.md)) with the machine's
Node.js 20 or newer. It is bundled with the CLI until the package publishes to
npm
([decision 0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)).
This crate describes it and holds what must run before or without Node: its
inputs' checks, `inputs.conventions` included; a pre-exported snapshot; the
extraction of a revision without a schema; and whether a schema is Prisma 8,
which `projections explore` reads too.

- **Prisma 5, 6 and 7.** The project's own installed Prisma reads the schema:
  the schema engine its `prisma` CLI ships, which `prisma validate` runs. An
  invalid schema fails with Prisma's own message. Without the project's `prisma`
  installed, it fails with what to install. It installs and downloads nothing.
  It finds the engine only within the repository checkout, never above it,
  globally or through a link out of it. The engine runs in V8's WebAssembly
  sandbox with no imports beyond building errors and messages, so it can't read
  files, start programs or reach the network: V8 is that boundary, and the run's
  timeout limits how long it runs. So the built-in needs no `--trust`. A
  comparison of another commit reads that commit's own Prisma: with `--trust`
  and `--remote`, the runner installs a commit's packages when its JavaScript
  lockfile differs from the working tree's.
- **Prisma 8.** A schema marked `// use prisma-8` (or the legacy
  `// use prisma-next`) on its first line is read from the `contract.json`
  Prisma emits from it (`prisma contract emit`), which the project commits: the
  one beside it, where Prisma writes it by default, else the revision's only
  `contract.json` outside `migrations/` and `node_modules/`. Reading it runs
  nothing. If the contract is out of date with its schema, so is the extraction.
  Prisma 8 and earlier schema files read together fail, naming the schema to
  select.

Datasource URLs and environment variables are never read or included.

## What the extraction contains

- `table`: identified by database namespace (`@@schema`) and table name
  (`@@map`, otherwise the model name). Data: `namespace`, `provider`.
- `view`: a `view` block, identified by its database namespace and name, as for
  tables. Its columns and constraints belong to it as a table's do. Data:
  `namespace`, `provider`.
- `column`: identified by table and column name (`@map`, otherwise the field
  name). Data: `type` (scalar or enum ID), `nativeType` (`[name, [args]]`),
  `databaseType` (the `@db.*` native type as the database names it:
  `@db.VarChar(200)` is `varchar(200)`, `@db.DoublePrecision` is
  `double precision`, MySQL's `@db.UnsignedInt` is `int unsigned`; `null`
  without one), `nullable`, `list`, `hasDefault`, `default`, `updatedAt`.
- `constraint`: identified by table, kind and database name (`map`), or ordered
  columns when unnamed; foreign keys also name their target table. Data: `type`
  (`primary-key`, `unique`, `index` or `foreign-key`); `fields` with
  `sortOrder`, `length` and `operatorClass`; `indexType` (`normal` or
  `fulltext`), `algorithm`, `clustered`, `databaseName`; foreign keys'
  `columns`, `target`, `references`, `onDelete`, `onUpdate`.
- `enum`: identified by database name (`@@map`), within its database namespace
  when multiSchema's `@@schema` names one (`enum:<schema>/<name>`). Data:
  `values`, using mapped value names; `namespace`.

Defaults are literals, or `{name, args}` for functions such as
`autoincrement()`, `uuid()` (`args: [4]`), `cuid()` (`args: [1]`), `nanoid()`,
`now()` and `dbgenerated(...)`. `BigInt` defaults are strings, `DateTime`
defaults are normalized RFC 3339 strings, and enum defaults use mapped value
names.

Implicit many-to-many relations are `many-to-many` relationships between the two
tables, named by the relation, not invented join tables. Fields marked `@ignore`
or typed `Unsupported(...)`, models marked `@@ignore`, composite types and their
fields are not columns; an index over an `Unsupported` column keeps the column
name without a `constrains` relationship.

Each Prisma 5–7 item's evidence names its schema file and line, from a scan of
the files, since Prisma reports no source locations. A Prisma 8 contract records
none, so evidence names the contract without a line, and a column's `data.type`
is the database type the contract records (`int4`, `text`), not its Prisma
scalar. A contract's late-bound namespace (`unbound`) is the default schema.

## Pre-exported extractions

`inputs.snapshot` names a repository-relative, pre-exported `database/v0`
extraction JSON file. It is read here, without Node, requires no trust,
validates graph structure and column types, and labels its authority
`pre-exported database schema`. A revision without it is absent. A pre-exported
file's freshness and claims are its producer's responsibility.

## Conventions

`inputs.conventions` is deprecated
([decision 0120](../../../.decisions/0120-every-built-in-can-be-customized.md)):
a team's conventions are code. It keeps working here: its `fields` draw
documentation tags (`/// @pii`, `/// @owner payments`) as data on the tables,
views, columns and enums they document, as `@githubnext/projections-prisma`'s
ready-made `tags()` stage does, which the built-in composes from them
([Conventions](../../../docs/contracts/conventions.md)). A Prisma 8 contract
records no documentation comments, so they draw nothing there.

```json
{
  "inputs": {
    "conventions": {
      "fields": {
        "pii": { "on": ["column"], "tag": "pii" },
        "owner": { "on": ["table", "view"], "tag": "owner" }
      }
    }
  }
}
```

## Extending

For a convention of your own, write a small TypeScript extractor on
`@githubnext/projections-prisma`: its default build is a pipeline of named
stages (`schemaDefaults`, `PRISMA.TABLES` and the rest), and a stage of yours
composes on top of it without forking it, keeping every table, column and key
the built-in draws, under the same IDs. The documentation tags above are one
line:

```ts
import {PRISMA, runSchema, schemaDefaults, tags} from '@githubnext/projections-prisma/schema'

await runSchema(options => schemaDefaults(options).after(PRISMA.TABLES, tags({pii: 'column', owner: ['table', 'view']})))
```

See [its building blocks](../prisma-typescript/README.md#its-building-blocks)
and
[`examples/extractors/prisma-soft-delete`](../../../examples/extractors/prisma-soft-delete/README.md).
Run it as a custom extractor, with `--trust`.

## Tests

```sh
cargo test -p projections-extractor-prisma-schema
npm run tools -- test packages/extractors/prisma-typescript
```

The crate's tests cover its inputs' checks, snapshots and absent revisions, and
hold `is_prisma_8` to the cases in
[`tests/prisma-8-markers.txt`](tests/prisma-8-markers.txt), which the package's
`isPrisma8` is held to too. The package's
[`builtin.test.ts`](../prisma-typescript/test/builtin.test.ts) runs the
built-in's entry against the fixtures and goldens in
[`tests/fixtures`](tests/fixtures), which its `schema.test.ts` reads with Prisma
6.19.3.
