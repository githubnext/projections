---
section: built-ins
---

- **`prisma-schema` reads conventions from documentation tags** (#prisma-conventions). `inputs.conventions.fields` draws a `/// @pii` or `/// @owner payments` tag as data on the tables, views, columns and enums it documents (`{"pii": {"on": ["column"], "tag": "pii"}}`), or a CEL hook's value (`"value": "has(field.tags.retention) ? int(field.tags.retention) : null"`), with no code and no `--trust`. Each convention is a pass the `prisma` library exports, and the conformance test holds each to the hand-written pass it stands for. Without conventions, extractions are unchanged. See [Conventions](packages/extractors/prisma-schema/README.md#conventions).
