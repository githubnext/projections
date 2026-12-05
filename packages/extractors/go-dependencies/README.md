---
description: "The modules a go.mod requires, read without Go (graph/v0)"
---

# Go dependencies — `graph/v0`

Reads a Go module's `go.mod` from the revision's files: the modules it requires,
direct or `// indirect`, with their versions, replacements and exclusions, its
`go` and `toolchain` versions and its `tool` packages. Nothing runs: no Go
toolchain, no module downloads, no network, so it needs no `--trust` and reads
any history revision. The user guide is
[its page](../../../docs/builtins/extractors/go-dependencies.md).

## Inputs

<!-- prettier-ignore -->
| Key | Meaning |
|---|---|
| `module` | Repository-relative directory of the `go.mod`. Default `"."`. |

The `go.mod` is the subject: a revision without it is
[absent](../../../docs/contracts/extractions.md#presence).

## Reading go.mod

`src/gomod.rs` reads the file as the go command does: directives alone or in
parenthesized blocks, bare, `"quoted"` or `` `raw` `` tokens, and `//` comments,
of which `// indirect` (or `// indirect; …`) marks a requirement the main module
doesn't import itself. It reads `module`, `go`, `toolchain`, `require`,
`replace` (with or without versions, to a module or a directory), `exclude` and
`tool`; `retract`, `godebug` and `ignore` describe the module to others and are
skipped, as is any directive a newer go command adds. A malformed directive or
an unclosed block is an error naming the line.

## Model

<!-- prettier-ignore -->
| Entity | `id` | `kind` | `data` |
|---|---|---|---|
| The module | `project-root` | `project` | `path` (its directory), `go`, `toolchain`, `tools`, `exclude` (`path@version`) |
| A required module | `package:<module path>` | `package` | `version`; `replace` (`<module> <version>`, or a directory) when a replacement applies |

The module's label is its module path. A required module's path is its identity,
and from v2 on it carries the major version (`/v2`), so a new major version is
another module, as it is to Go, and an update within one is one modified package
whose version is data. A replacement for the required version wins over one for
every version, as in Go.

Relationships are `depends-on` from the module to each requirement (ID
`depends-on:project-root:<package>`), with `data.indirect` for an `// indirect`
one: go.mod doesn't record which module needs it, and the `dependencies`
renderer folds such modules into the module's summary rather than counting them
as direct. `metadata` names the `manifest`, the `module` path and `limitations`.
Entities and relationships are sorted by ID; evidence names the go.mod line.

## Tests

`tests/fixtures/go-cli/v1` and `v2` are one command-line tool's `go.mod` a year
apart, committed as `go.mod.fixture` so GitHub's dependency graph doesn't read
their old pins as this repository's dependencies (the tests copy them in as
`go.mod`), with `go.mod.json`, the go command's own reading of each
(`go mod edit -json`). `tests/gomod.rs` checks every requirement, indirect mark,
exclusion and tool against it, compares `v2` with `go-cli.expected.json`
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites it), and checks replacements, an update
within a module path and across one (`go-github/v62` to `/v72`), and a revision
without the module.
