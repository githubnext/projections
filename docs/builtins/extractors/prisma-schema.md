# Prisma schema

This extractor reads your Prisma schema with your project's own Prisma to
capture your data model—tables, views, columns with their types, keys, indexes,
foreign keys, and enums. Compared across a pull request, it shows which models,
fields, relations, and enum values were added or removed, and how types,
defaults, and nullability changed.

> **Built on
> [`@githubnext/projections-prisma`](../../../packages/extractors/prisma-typescript/README.md)**
> ([decision 0116](../../../.decisions/0116-prisma-read-by-the-prisma-package.md)).
> This built-in runs the package, which the CLI bundles until it publishes to
> npm
> ([decision 0102](../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)),
> and gives the IDs it gave before, so a project's history carries over. Its
> name is deprecated in favor of the package: once the package publishes, a
> definition runs it as a custom extractor.

<!-- generated: facts -->

- ID: `prisma-schema`
- Extraction schema: [`database/v0`](../../reference/schemas/database.md)
- Drawn by default with: [`database`](../renderers/database.md)
- Needs `--trust`: No (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `*.prisma`, `**/*.prisma`

<!-- end generated: facts -->

## When to use it

Use this extractor in any repository with a Prisma schema when you want to
review data model changes as an entity-relationship diagram instead of a raw
schema file diff. It needs Node.js 20 or newer and, for a Prisma 5, 6 or 7
schema, your project's own installed `prisma` package: install your dependencies
(for example `npm ci`) before Projections runs, as your build does. It loads the
schema engine that package ships, which `prisma validate` runs, found only
within the repository checkout: never above it, globally or through a link out
of it. The engine runs in V8's WebAssembly sandbox with no imports beyond
building errors and messages, so it can't read files, start programs or reach
the network. V8 is that boundary, and the run's timeout (`execution.timeoutMs`)
limits how long it runs. So it needs no database and no `--trust`. A Prisma 8
schema is read from the contract your project commits, with nothing installed.
Moving or reformatting schema files, editing comments, or renaming a model or
field while keeping its `@map` or `@@map` produces no diff.

Keep in mind that this models what your schema files declare, not a live
database. It never connects, reads migrations, or detects drift against
production. For EF Core use [`efcore-schema`](efcore-schema.md), and for Django
use [`django-schema`](django-schema.md).

## What it reads

- Schema files selected by `schema` (a single file or folder) or `schemas` (a
  list of files or folders, taking precedence over `schema`). A folder includes
  every `.prisma` file inside it, matching Prisma's multi-file schema support.
  If neither option is set, every `.prisma` file in the repository is merged
  into one schema—so specify explicit paths if your repository contains multiple
  independent schemas. `projections explore` names the schema it proposes: a
  path a `package.json` names in `prisma.schema`, else each file that declares a
  `datasource` with the `.prisma` files nearest it (its folder when that holds
  nothing else, otherwise the files in `schemas`). It proposes each independent
  schema on its own. Without a named schema or datasource, it proposes all
  files, unless unreadable files require an explicit selection. It proposes a
  Prisma 8 schema too, saying when its contract isn't committed, and a schema of
  both generations as its earlier files alone. For a Prisma 5–7 schema, it says
  when the project's own Prisma isn't installed.
- For a Prisma 8 project, the `contract.json` it commits. Prisma 8 writes its
  schema in a new language, marked `// use prisma-8` (or the legacy
  `// use prisma-next`) on its first line, and `prisma contract emit` writes a
  deterministic, versioned description of the database from it, which the
  project commits. When the schema files it reads are marked, it reads that
  contract instead of parsing them: the one Prisma writes beside them by default
  (`prisma/contract.prisma` emits `prisma/contract.json`), else the revision's
  only `contract.json` outside `migrations/` and `node_modules/` (one a config's
  `output` puts elsewhere). Reading it runs nothing, and needs no `--trust`. It
  reads SQL contracts (PostgreSQL, MySQL and SQLite) of format version 1, and
  refuses a MongoDB contract. Without the contract, it fails and says to commit
  it. An explicit `execution.scope` must include both the schema and its
  contract. Default relevance hints include possible contract files, so
  contract-only changes are sampled by `explore --sweep`.
- `datasource` (its `provider`), `model`, `view`, `enum`, and composite `type`
  blocks, along with field types, modifiers, and database-shaping attributes:
  `@id`, `@unique`, `@default`, `@relation`, `@map`, `@updatedAt`, `@ignore`,
  `@db.*` native types, `@@id`, `@@unique`, `@@index`, `@@fulltext`, `@@map`,
  `@@schema`, and `@@ignore`.

It never runs generators or config scripts and never reads datasource URLs or
environment variables. Rather than guessing on broken input, a malformed or
inconsistent schema fails with Prisma's first error, as `prisma validate` gives
it, naming the file and line. Without the project's `prisma` installed, it fails
and says what to install; it installs nothing.

Each model becomes a `table` (and each `view` block becomes a `view`),
identified by its database name and `@@schema` namespace. Each field becomes a
`column`, with `data.type` holding the Prisma scalar or enum and `databaseType`
holding any `@db.*` native type formatted as the database names it (for example,
`@db.VarChar(200)` becomes `varchar(200)`), along with nullability, list
modifiers, and defaults (`autoincrement()`, `uuid()`, `now()`). Keys, indexes,
and foreign keys become `constraint` entities with their `data.type`, with
foreign keys recording their target, columns, and referential actions. Each
`enum` lists its values using their mapped names.

If you prefer, pass `snapshot` to read a previously exported `database/v0`
extraction instead. Snapshot files are read from each revision being extracted,
so every compared revision needs its own.

A Prisma 8 contract gives each table, column, key and enum the ID the same model
gets from a Prisma 7 schema, so a project that moves from Prisma 7 to Prisma 8
keeps its history: a contract Prisma 8 emits from a Prisma 7 schema
(`prisma7Schema`) gives the same items the same IDs as that schema. A column's
`data.type` is the database type the contract records (`int4`, `varchar`), with
`databaseType` adding its parameters (`varchar(160)`), so a comparison across
the move shows those columns' types changed, under the same IDs. A contract's
late-bound namespace (`unbound`) is the default schema. A key with Prisma 7's
conventional name (`users_email_key`) is identified by its columns, as an
unnamed one is; one the schema named (`map:`) by its name. An index Prisma 8
named itself (written without `map:`, so Prisma hashes its content into the
name) is identified by its columns, each its name as JSON with its order after
the quotes (`["placed_at" desc nulls last]`), then ` using <type>`,
` with <options>` (JSON with its keys sorted) and ` where <predicate>` when it
has them (`["slug"] using hash`,
`["slug"] using btree with {"fillfactor":"70"}`), as Prisma tells its indexes
apart, so indexes on the same columns stay apart, and a column named
`placed_at desc` (`["placed_at desc"]`) stays apart from a sorted one; an
expression index by its SQL, as JSON (`unique/"lower(handle)"`). A partial
index's predicate is `data.where`, an expression index's SQL `data.expression`,
and an index type's options `data.options`. Its SQL and option values are
compared as Prisma compares them: whitespace collapsed, `70` and `"70"` one
value, `true` and `on` one value, so respelling them keeps the ID; the label and
data keep the contract's spelling. One case still collides: an index with Prisma
7's conventional name, written with `map:`, beside an index Prisma 8 named on
the same columns with no order, type, options or predicate. The extraction keeps
the first; give it another `map:` name, or drop its `map:`.

## Options

<!-- generated: inputs -->

| Input         | Meaning                                                          |
| ------------- | ---------------------------------------------------------------- |
| `conventions` | Data fields from documentation tags (fields).                    |
| `schema`      | Prisma schema file or folder; otherwise discovers .prisma files. |
| `schemas`     | Multiple schema files or folders.                                |
| `snapshot`    | Pre-exported effective schema.                                   |

<!-- end generated: inputs -->

## Extending it with your conventions

Prisma accepts no attributes of your own, so teams write conventions in
documentation comments: `/// @pii` above a field that holds personal data,
`/// @owner payments` above a model. `inputs.conventions` turns them into data
on the tables, views, columns and enums they document, with no code and no
`--trust`:

```json
{
  "conventions": {
    "fields": {
      "pii": { "on": ["column"], "tag": "pii" },
      "owner": { "on": ["table", "view"], "tag": "owner" }
    }
  }
}
```

A `tag` is the field's value as data: `true` for the tag alone, its text
otherwise. See
[Conventions](../../../packages/extractors/prisma-schema/README.md#conventions),
and [the contract](../../contracts/conventions.md) for the shape every built-in
shares.

`inputs.conventions` is deprecated
([decision 0117](../../../.decisions/0117-conventions-are-code.md)): a team's
conventions are code. The built-in draws them with
[`@githubnext/projections-prisma`](../../../packages/extractors/prisma-typescript/README.md#documentation-tags)'s
ready-made `tags()` stage, which a small TypeScript extractor composes in one
line. A Prisma 8 contract records no documentation comments, so there's no tag
to read.

For what a tag can't say, such as `@retention 30` as a number of days, the
built-in is composable: it is `@githubnext/projections-prisma`'s default build,
whose readers keep each model's, field's and enum value's comments, so a small
TypeScript extractor, run as a custom extractor, can read them and mark the
tables and columns they describe. It doesn't fork the built-in and keeps every
table, column and key it draws, under the same IDs. Run as a custom extractor,
the package needs Node.js 22.12 or newer, as the SDK does. See
[Extending](../../../packages/extractors/prisma-schema/README.md#extending).

## What a comparison shows

The [`database`](../renderers/database.md) renderer draws each table as a card
with its columns, keys, and indexes, each view as a dashed card, each enum as a
card listing its values, and each foreign key as a link from the dependent row
to the principal one. Columns typed by an enum connect to that enum card with a
dotted line.

- **Tables, views, and enums** highlight additions, removals, and modifications,
  along with columns added or removed inside them.
- **Column changes** call out native type changes (`varchar(120)` to
  `varchar(200)`, or the Prisma type like `String` to `Int` when no `@db.*`
  attribute is present) and nullability shifts—adding or removing `?` appears as
  made optional or made required.
- **Keys, indexes, and foreign keys** track additions, removals, and edits, such
  as an index becoming `@@fulltext`, a changed sort order, or a relation's
  `onDelete` switching from `Cascade` to `Restrict`.
- **Enum values** highlight values added or removed.

The summary bar tallies tables, columns, constraints, foreign keys, and enums
with their deltas (`5 tables +1 · 24 columns +8 ~2`), then summarizes
higher-level shifts: changed column types, columns made required or optional,
renames, and enum value counts with additions and removals (`5 enum values +2`).
Clicking any count filters down to the affected rows.

Because IDs come from database names, changing a table's or column's mapped name
(`@@map`, `@map`) appears as a removal and an addition. Declare the old ID in
`correspondence` in your definition to track it as a rename instead.

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "prisma-schema",
  "id": "prisma-schema",
  "renderer": "database",
  "title": "Prisma schema"
}
```

<!-- end generated: definition -->

## Limitations

- A Prisma 8 project is read from the `contract.json` it commits, as it is in
  the revision: if the contract is out of date with its schema source, so is the
  projection. Prisma 8's documentation has CI check it with
  `prisma contract emit` and `git diff --exit-code`. A Prisma 8 schema written
  in TypeScript (`contract.ts`) has no `.prisma` file, so it isn't detected: run
  `@githubnext/projections-prisma` with `inputs.contract` instead.
- A Prisma 5–7 schema is read with the project's installed `prisma`, so a
  comparison of another commit needs that commit's packages: with `--trust` and
  `--remote`, the runner installs a commit's own when its JavaScript lockfile
  differs from the working tree's. A commit whose schemas are all Prisma 8 reads
  no installed package, so it needs no install, and a lockfile that differs
  doesn't make its extraction approximate. Since what it reads depends on the
  installed `prisma`, its results are cached, and reused by `adopt` after an
  `explore --sweep`, only in the same environment. Prisma's schema engine
  interface is undocumented: a Prisma release that changes it fails clearly
  until a Projections release reads it.
- A Prisma 8 contract records no source lines or documentation comments, so
  evidence names the contract without a line, and documentation-tag conventions
  find nothing. It can't tell a native type that restates its scalar's default
  (`@db.Text` on a String) from none, a key named with its conventional name
  from an unnamed one, or a model's `@@schema("public")` from none. A list
  column is never nullable, as in Prisma 7.
- Implicit many-to-many relations are modeled as relationships between the two
  tables (named after the relation) rather than as Prisma's generated join
  tables; the `database` renderer links the two table headers without an
  arrowhead.
- Fields marked `@ignore` or typed `Unsupported(...)`, models marked `@@ignore`,
  and composite types do not appear as columns.
- Unnamed constraints are identified by their columns rather than
  database-generated names, and neither `relationMode` nor implicit
  referential-action defaults are inferred.
- Provider-specific validation (such as whether a database supports a given
  native type or index algorithm) is left to `prisma validate`.
- Syntax introduced in newer Prisma releases may require a Projections update;
  until then, unrecognized syntax fails rather than being misread.
- Large schemas open at a readable scale (text at least 8 px) and scroll instead
  of shrinking to fit the viewport.

## Related

- [`database`](../renderers/database.md) is the renderer that draws these
  schemas.
- [`efcore-schema`](efcore-schema.md) and [`django-schema`](django-schema.md)
  provide the same model for EF Core and Django.
- [`drizzle-schema`](drizzle-schema.md) reads Drizzle ORM migration snapshots.
- [The default comparator](../comparators/default.md) determines what changed
  between revisions.

## How it works

See the [package README](../../../packages/extractors/prisma-schema/README.md)
for how it reads a project and the extraction model, and
[`@githubnext/projections-prisma`](../../../packages/extractors/prisma-typescript/README.md)
for the readers it runs.

## Build your own

Consider writing a custom extractor when a Prisma schema is not the model you
want to review:

- **Another TypeScript data layer**, such as TypeORM, Sequelize, MikroORM, or
  hand-written SQL migrations.
- **The live database instead of the schema**, including deployed state, schema
  drift, or the migration files added under `prisma/migrations`.
- **Facts the schema does not track**, like row counts from an internal
  inventory. Ownership or personal data written in documentation comments are
  conventions: a stage on
  [`@githubnext/projections-prisma`](../../../packages/extractors/prisma-typescript/README.md).

Try the lighter options first: `schema` or `schemas` picks one schema out of
several, and `snapshot` reads a schema exported by your own tooling. To change
the visual layout, keep this extractor and write a custom renderer; to flag
destructive changes (such as a dropped column or a field made required without a
default), add a comparator file.

**In VS Code**, open the Projections view, choose **+ New Projection…**, and
select **Write a custom extractor, renderer or comparator** › **Custom
extractor** (or **Custom extractor and renderer**). Pick a language to scaffold
the definition and a starter extractor (`extract.mjs`, `extract.py`, or
`extract.go`) under `.github/projections/<id>/`, paired with the built-in graph
renderer. Emit a `database/v0` extraction and set the definition's renderer to
`database` to get the same diagram view. You can also choose **Ask an agent to
write it** and describe what you want to see.

**With the CLI**, scaffold a new extractor while keeping the `database`
renderer:

```sh
projections init <id> --language node --renderer database
```

An extractor is any program that prints an extraction. Run
`projections show -p <id> --trust` while you iterate—an open projection tab
picks up your uncommitted edits ("Your edits") and flags stale results, and the
Testing view runs your projection's checks. Walk through
[Write your first extractor](../../guides/first-extractor.md) to get started,
check [Extraction schema](../../guides/schemas.md#extraction-schema) for the
output format, and see the
[`database/v0` schema](../../reference/schemas/database.md) for the fields the
`database` renderer expects.
