---
description: "The one inputs.conventions shape built-in extractors read: shared sections, documentation tags, database naming and CEL hooks"
---

# Conventions

`projections-extractor-conventions` reads a built-in extractor's
`inputs.conventions` ([Conventions](../../../docs/contracts/conventions.md)): a
team's conventions as data or, where a built-in offers them, CEL hooks, with no
code and no `--trust`. Hooks are those built-ins' own options, not a tier of
Projections. Each built-in that adopts conventions reads them with it, so a
section means the same in every built-in:

- `fields`: data a built-in draws on its items, from a documentation `tag` or a
  `value` hook. A built-in declares the kinds it draws data on, the data it
  already draws there, and what a hook on each sees (`fields::Spec`).
- `naming`: the shared database vocabulary for the names an ORM derives
  (`tables`, `columns`: `prefix`, `suffix` and `case`, or a `name` hook over
  `logical` and `name`). A built-in names the rules it applies
  (`naming::Targets`) and why it declines the others.
- `tags`: documentation tags (`@pii`, `@owner payments`) in an item's
  documentation lines.

Every reader reports `Problems`, each at its JSON pointer into the definition,
so a built-in checks its conventions when the definition loads
(`projections-extractor-catalog`'s `check_inputs`) and again when it extracts.
A built-in fails with `Problems::invalid`, or `Problems::failed_on` for a hook
that fails while it's drawn: a summary in the built-in's own words, the
problems the first error's message, which stays in the run's log. Hooks run on
the rules interpreter through the Rust extractor SDK's `hooks` feature.

`prisma-schema` reads `fields`, through the `prisma` library's `conventions`
module, and `go-orm-schema` reads `naming.tables`, through the `go-orm`
library's. Built-ins adopt conventions one at a time, each in its own library:
each convention builds a stage the library exports, and the library's
conformance test holds a convention to the hand-written stage it stands for.

## Tests

```sh
cargo test -p projections-extractor-conventions
```
