# Conventions

A team's conventions are what it means by its own code: an annotation that names
an owner, a documentation tag that marks personal data, a prefix its ORM puts on
every table. A built-in extractor that adopts them reads them from its
definition's `inputs.conventions`, as options of its own:

- **Data**: a table of what the convention is. No code, no `--trust`.
- **CEL hooks**, where the built-in offers them: an expression for what a table
  can't say, such as a value computed from a tag or a name built from two
  others. No code, no `--trust`.

Hooks are those built-ins' own options, not a tier of Projections: whether a
built-in accepts an expression, and where, is its own design. A built-in that
does uses CEL, through the Rust extractor SDK's optional `hooks` feature, as
`prisma-schema` and `go-orm-schema` do. For what neither can say (joins, other
files, state), a team writes code: stages of its own in a custom extractor, on
top of the built-in's library, which needs `--trust`. See
[built-ins from public parts](../design/built-ins-from-public-parts.md).

Conventions are sugar over code: each convention builds a named stage that the
built-in's library also exports, and each built-in's conformance test checks
that a convention and the stage it stands for give the same extraction. A team
that outgrows a convention moves it into code without changing what is drawn.

Built-ins adopt conventions one at a time. These read them:

| Built-in                                                   | Sections | Notes                                                                         |
| ---------------------------------------------------------- | -------- | ----------------------------------------------------------------------------- |
| [`prisma-schema`](../builtins/extractors/prisma-schema.md) | `fields` | Documentation tags (`/// @pii`); no `naming`, since Prisma applies none       |
| [`go-orm-schema`](../builtins/extractors/go-orm-schema.md) | `naming` | `tables` only: the tables xorm or GORM names, not those a `TableName()` names |

A built-in that reads no conventions rejects `inputs.conventions` when its
definition loads.

## The shape

`inputs.conventions` is an object of sections. A section means the same in every
built-in that reads it, so a team that uses two built-ins writes one vocabulary:

- **Shared sections** every built-in can read: `fields`, data a built-in draws
  on its items.
- **Per-format sections**, shared by the built-ins whose model has them:
  `naming`, for the database built-ins whose ORM derives names.

More shared sections (`groups`, `references`, `exclude`, `mark`) and per-format
ones (`workloads`, `macros`) are added as built-ins adopt them; until then, a
definition that names one fails to load. Sections only ever gain fields.

The schema is published at
`https://schemas.projections.githubnext.com/conventions/v0.json`
([reference](../reference/schemas/conventions.md)). Its root is the union of the
sections. A built-in that adopts conventions adds its own sections as a `$defs`
entry named for it (`prismaSchema`, `goOrmSchema`), which the
[definition schema](../reference/schemas/definition.md) applies to a definition
that names the built-in, so an editor completes and checks them.

### When a definition loads

The CLI checks a built-in's conventions when it loads the definition, before it
extracts anything: in `projections check`, `view`, CI and every other command.
Each problem names where it is, as a JSON pointer into the definition:

- a section the built-in doesn't read (`/inputs/conventions/columns`), and for a
  shared one it declines, why;
- an unknown field, a missing or second source, or a kind the built-in draws no
  data on;
- a data key the built-in already draws on that kind (`type` on a column);
- a hook that doesn't parse, names a variable or field it can't see, calls a
  function that doesn't exist, has the wrong type, or returns a value with no
  JSON form (bytes, a type, an optional).

Conventions are part of the definition, so its digest covers them: changing one
makes the extractions it produced incomparable, as changing any input does.

## `fields`

Data a built-in draws on its items. Each entry's key is the data key it sets;
`on` lists the kinds of item it is drawn on, as the extraction names them; and
exactly one source gives its value:

```json
{
  "fields": {
    "pii": { "on": ["column"], "tag": "pii" },
    "owner": { "on": ["table", "view"], "tag": "owner" },
    "retentionDays": {
      "on": ["column"],
      "value": "has(field.tags.retention) ? int(field.tags.retention) : null"
    }
  }
}
```

- `tag` (data): a documentation tag, written without its `@`. A documentation
  line that starts with `@` and the tag's name carries it: the field is `true`
  for the tag alone (`/// @pii`) and the tag's text when it has some
  (`/// @owner payments` is `"payments"`). Without the tag, the item has no such
  field. A tag written twice keeps its first.
- `value` (a hook): a CEL hook, which returns the field's value, or `null` to
  leave it out. What it sees depends on the kind; see the built-in's page.

A data key is a letter followed by letters, digits, `_`, `-` or `.`. It can't be
one the built-in already draws on that kind. A section holds at most 256 fields.

## `naming`

For the database built-ins whose ORM derives table and column names from names
in code (a GORM `NamingStrategy`, a JPA physical naming strategy, Drizzle's
`casing`). A rule applies only to a name the ORM derives, never to one the
schema states, and after the ORM's own default:

```json
{
  "naming": {
    "tables": { "prefix": "shop_" },
    "columns": { "case": "snake" }
  }
}
```

A rule is data or a hook:

- `prefix`, `suffix` and `case` (data): the ORM's name, put in `case` (`snake`,
  `camel` or `pascal`) if given, between the prefix and the suffix. Words split
  at `_`, `-`, spaces and case changes, and a run of capitals is one word
  (`HTTPServer` is `http_server` in snake case).
- `name` (a hook): a CEL hook that sees `logical`, the name in code, and `name`,
  the ORM's name, both strings, and returns the name, or `null` for the ORM's.

```json
{ "tables": { "name": "logical.endsWith('Audit') ? 'audit_' + name : null" } }
```

Prisma names tables and columns only with `@@map` and `@map`, so `prisma-schema`
doesn't read `naming`.

## CEL hooks

Hooks are [CEL](https://cel.dev) expressions, the language of
[custom comparators](comparisons.md#comparator-files) and
[structural rules](structural-rules.md). A hook sees one item at a time, as
named variables the built-in declares with their types. It can call:

- CEL's own functions, its `strings`, `lists` and `math` extensions, and
  `optional`;
- the standard library's pure functions, which see only their arguments (`json`,
  `ids.*`, `lists.*`, `maps.*`, `prose.*`, `findings.classify`,
  `generated.because`, `graph.depths` and `graph.components`; see
  [the standard library](../design/declarative-comparators.md)), and the
  `match`, `cond`, `collect` and `template` macros;
- the helpers its built-in declares, if any.

A hook can't call the functions that read a comparison (`graph.entity`,
`graph.relationship`, `graph.parents`, `graph.children` and `generated.only`),
and nothing it can call reads a file, runs a program, reads the environment or
reaches the network. It reads only the values it is given, so it needs no
`--trust`.

Hooks run on the rules interpreter: the same interpreter, checker, standard
library and cost meter as comparator files. A built-in links it natively,
through the Rust extractor SDK's `hooks` feature, which a custom extractor can
use too, where comparators run it as `rules.wasm` in a WebAssembly sandbox; a
test holds the two to the same results. A comparator is sandboxed because a pull
request's base judges its head in the reviewer's process. A convention is the
extracted commit's own configuration, read by the extractor that reads that
commit, so it runs where the extractor does, and keeps working inside a custom
extractor that composes the built-in's defaults.

- **When the definition loads**, each hook is type-checked against what each
  kind it runs on sees. A problem only some kinds have names them: a hook on
  tables and columns that reads `field` fails "For table".
- **Bounded before it runs.** A hook whose nested `match`es or `template`s would
  expand to more than 100,000 nodes or nest more than 256 levels, or that nests
  more than six comprehensions (`map`, `filter`, …), fails to load. A function's
  arguments and the hook's result are charged to its budget by size (a value and
  a byte of text a unit) before they are copied.
- **When it runs**, every hook in an extraction shares one deterministic cost
  budget (200,000,000 units, as a comparison's). A hook that fails, or exceeds
  the budget, fails the extraction, naming the convention, the item and its file
  and line. A hook never fails silently.
- **Its time** is bounded by the extractor's timeout (`execution.timeoutMs`):
  the cost budget charges each call, not the work inside one of CEL's own
  functions (a `contains` over a long string, say).
- **Its memory** is bounded by the built-in extractor's process, not the cost
  budget: CEL can allocate before the budget charges it (a `replace` that
  repeats a long string, say), so the runner stops a built-in's process that
  holds more than its memory ceiling, 4 GiB by default, and fails its extraction
  ([Extractor memory](../runner/execution.md#extractor-memory)). A custom
  extractor that evaluates hooks through the SDK relies on its own limits.

The values a hook sees are flat and refer to each other by ID, like an
extraction's items, with a namespaced `kind` (such as `prisma.field`). Unknown
fields are absent to `has()`, never an error. Built-ins may later let hooks
query their other facts by kind and ID; that is additive.
