---
description: "OpenRewrite data tables: Java sources' package uses and build dependencies (graph/v0)"
---

# OpenRewrite data tables — `graph/v0`

Reads the `TypeUses`, `MethodCalls` and `DependenciesInUse` data tables that a
project's own OpenRewrite or Moderne run exported as CSV. It maps them to which
external packages (or types) each Java source file uses, grouped in its build
module, and which artifacts each build project depends on.

It runs nothing: no JVM, no build, no download, and no call to Moderne. It
depends only on the extractor SDK, and parses CSV with its own reader
(`src/csv.rs`), so it pulls in no third-party code.

The user guide, including how to produce the tables, is
[its page](../../../docs/builtins/extractors/openrewrite-data-tables.md).

## Inputs

<!-- prettier-ignore -->
| Key | Meaning |
|---|---|
| `tables` | A directory, or an array of directories and `.csv` files, holding the tables. Default: the one directory with files named after them. |
| `detail` | `package` (default) or `type`. |
| `packages` | Package prefixes to show. Default: all. |
| `projects` | Build project names mapped to module directories. |

## Layout

<!-- prettier-ignore -->
| File | Contents |
|---|---|
| `src/csv.rs` | The CSV reader: RFC 4180 quoting, and the `# @name` comment lines OpenRewrite writes above the header |
| `src/tables.rs` | The tables this extractor reads, their columns (field and display names), and how a file is identified |
| `src/graph.rs` | The mapping to modules, sources, packages, types, projects and artifacts |
| `tests/migration.rs` | Golden extractions of a JUnit 4 to 5 migration, and errors for missing tables and columns |

Regenerate the golden extractions with
`PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-openrewrite-data-tables`.
