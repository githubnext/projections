---
section: authoring
---

- **One `inputs.conventions` shape for every built-in** (#conventions-shape). Built-in extractors read a team's conventions as data (tier 1) or CEL hooks (tier 2) from `inputs.conventions`, with no code and no `--trust`: shared sections mean the same in every built-in that reads them (`fields`, data drawn on items, from a documentation `tag` or a `value` hook), and the database built-ins share `naming`, for the names an ORM derives. The schema is published as [`conventions/v0.json`](docs/reference/schemas/conventions.md), each built-in's own sections a `$defs` entry the definition schema applies to it, so editors complete and check them, and the CLI checks them when a definition loads: an unknown convention or an ill-typed hook fails, naming where it is. A built-in that reads no conventions yet rejects them. See [Conventions](docs/contracts/conventions.md).
