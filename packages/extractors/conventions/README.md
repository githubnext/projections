---
description: "The one inputs.conventions shape built-in extractors read: shared sections, documentation tags and database naming"
---

# Conventions

> **Deprecated**
> ([decision 0117](../../../.decisions/0117-conventions-are-code.md)): a team's
> conventions are code, stages a built-in's library exports or the team writes.
> `prisma-schema` and `go-orm-schema` read `inputs.conventions` with this crate
> until they move to their ecosystems' SDKs, whose packages don't adopt it.

`projections-extractor-conventions` reads a built-in extractor's
`inputs.conventions` ([Conventions](../../../docs/contracts/conventions.md)): a
team's conventions as data, with no code and no `--trust`. What data can't say
is a stage in the team's own extractor, in its own language. Each built-in that
adopts conventions reads them with it, so a section means the same in every
built-in:

- `fields`: data a built-in draws on its items, from a documentation `tag`. A
  built-in declares the kinds it draws data on and the data it already draws
  there (`fields::Spec`).
- `naming`: the shared database vocabulary for the names an ORM derives
  (`tables`, `columns`: `prefix`, `suffix` and `case`). A built-in names the
  rules it applies (`naming::Targets`) and why it declines the others.
- `tags`: documentation tags (`@pii`, `@owner payments`) in an item's
  documentation lines.

Every reader reports `Problems`, each at its JSON pointer into the definition,
so a built-in checks its conventions when the definition loads
(`projections-extractor-catalog`'s `check_inputs`) and again when it extracts. A
built-in fails with `Problems::invalid`: a summary in the built-in's own words,
the problems the first error's message, which stays in the run's log. A CEL hook
(`fields.<key>.value`, `naming.<rule>.name`), which conventions no longer take,
is a problem that says to use a stage instead.

`prisma-schema` reads `fields`, through the `prisma` library's `conventions`
module, and `go-orm-schema` reads `naming.tables`, through the `go-orm`
library's. Built-ins adopt conventions one at a time, each in its own library:
each convention builds a stage the library exports, and the library's
conformance test holds a convention to the hand-written stage it stands for.

## Tests

```sh
cargo test -p projections-extractor-conventions
```
