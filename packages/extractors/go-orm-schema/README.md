---
description: "Tables, columns, keys and indexes of a Go application's xorm and GORM models, read statically (database/v0)"
---

# Go ORM schema — `database/v0`

Reads the models a Go application registers with [xorm](https://xorm.io) or
[GORM](https://gorm.io), and the tables, columns, keys, indexes and foreign keys
their struct tags declare, from the revision's Go source: no Go toolchain, no
build, no database and no `--trust`. The user guide is
[its page](../../../docs/builtins/extractors/go-orm-schema.md).

## Inputs

<!-- prettier-ignore -->
| Key | Meaning |
|---|---|
| `paths` | Directories or files of Go source to read; default every `.go` file but `_test.go` files and those under `vendor/`, `testdata/` and `node_modules/` |
| `exclude` | Directories or files of Go source not to read, such as migrations that sync snapshots of tables; default none |
| `inferForeignKeys` | `false` to draw only the foreign keys GORM associations declare; default `true` |

The subject is the files that register models: a revision none of whose files
does (before the application had any) is
[absent](../../../docs/contracts/extractions.md#presence).

## Reading Go

- `src/lex.rs` tokenizes Go: identifiers, interpreted and raw strings (a struct
  tag is a raw string), numbers, punctuation and line ends; comments are
  skipped.
- `src/read.rs` reads each file's package directory, imports (by alias, else the
  path's last segment), struct types (single and grouped `type` declarations;
  each field's names, type as written and tag, an embedded field having no
  name), `TableName()` methods returning a string literal (with or without a
  named or pointer receiver), the registrations (`RegisterModel`, `Sync`,
  `Sync2`, `AutoMigrate` with `new(T)`, `&T{}` or `T{}`, `T` optionally `pkg.T`,
  a literal's body skipped), the xorm mappers `SetMapper` (tables and columns),
  `SetTableMapper` and `SetColumnMapper` name, and GORM's `SingularTable: true`.
  Interpreted strings are unquoted as Go's `strconv.Unquote` does, and so is a
  tag's quoted value.
- `src/tags.rs` reads a struct tag as Go's `reflect.StructTag.Get` does, then
  the ORM's own key: xorm's space-separated words (keywords case-insensitive,
  `NAME(argument)` forms, `'column'`, anything else a SQL type) and GORM's
  `;`-separated `key:value` settings.
- `src/naming.rs` names tables and columns as the ORMs do: xorm's `SnakeMapper`,
  `GonicMapper` and `SameMapper`, and GORM's `toDBName` (its common initialisms,
  then snake case) with jinzhu/inflection's common plural rules.

## Model

`src/model.rs` reads the registrations that declare models: every one, unless
some file calls `RegisterModel` (naming its models or not; `src/read.rs` skips a
function's declared name and an interface's methods), whose list then is the
xorm models (a direct `Sync` or `Sync2` being a schema change, such as a
migration's; GORM's `AutoMigrate` still declares its models). It resolves each
registered type (in the registering file's package, or the imported package:
under the module, from its `go.mod`, whose path the import path starts with,
else the directory the import path ends with) and reads its fields, embedded
structs' (xorm `extends`, GORM anonymous and `embedded` fields, `gorm.Model`) as
its own. Any other field is one column: an xorm embedded struct without
`extends` (a `JSON` column, say) as xorm's tag parser reads it, and a GORM field
whose tag sets `type` or a serializer, which GORM never reads as an association.
`src/build.rs` writes the extraction:

<!-- prettier-ignore -->
| Entity | `id` | `kind` | `data` |
|---|---|---|---|
| A model | `table:<table>`; a second model of one table `table:<table>/<package.Type>` | `table` | `name`, `struct`, `package`, `orm`, `tableName` (`TableName()` or `naming`) |
| A column | `column:<table id>/<column>` | `column` | `table`, `type` (Go), `databaseType` (the tag's SQL type or null), `primaryKey`, `nullable` (when known), `hasDefault`, `default`, `field`, `autoIncrement`, `role` (`created`, `updated`, `deleted`, `version`) |
| A key or index | `constraint:<table id>/<type>/<name or columns>` | `constraint` | `table`, `type` (`primary-key`, `unique`, `index`, `foreign-key`), `columns`, `name`; a foreign key's `target`, `references`, `association` or `inferred` |

Relationships are `contains` (table to column and constraint), `constrains`
(constraint to column), `references` (foreign key to its table), `foreign-key`
(column to column) and `many-to-many` (between two tables, with `joinTable`). A
foreign key inferred from a `<table>_id` name, and its relationships, have
`derived` confidence; everything else is `authoritative`. `metadata` names the
ORMs (`framework`), the registering files (`sources`), what wasn't resolved
(`unresolved`, each `{source, line, reason}`) and `limitations`.

## Tests

`tests/fixtures/forge/v1` and `v2` are a synthetic forge's xorm models, in the
shape of Gitea's (`GonicMapper`, an embedded `db.Base`, `TableName()`, composite
`UNIQUE(name)` keys), before and after a change that adds runner groups;
`tests/fixtures/shop` is a GORM shop (`gorm.Model`, belongs-to, has-one,
has-many, many-to-many, named composite indexes, an unresolved model).
`tests/schema.rs` checks both, and variants of them in scratch copies: struct
fields stored as one column, a forge migration whose snapshots `Sync` adds no
tables, a `RegisterModel` call passing a slice, and `exclude`. It writes the
forge's extractions as the `database` renderer's `go-orm-forge` scenario
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them). The unit tests in each module
cover the lexer, the reader, the tag readers and the naming rules.
