---
section: fixes
---

- **`@githubnext/projections-prisma` reads sorted and expression indexes in Prisma 8 contracts** (#1794). From Prisma 8.0.0-rc.29 (and so in 8.0.1, release 8.0), `contract.json` writes an index column with a sort direction or nulls placement, such as `sort(placedAt, Desc, nulls: Last)` or a Prisma 7 schema's `placedAt(sort: Desc)` read through `prisma7Schema`, as `{name, direction, nulls}` with `formatVersion` still 1. The extractor read it as a column named `[object Object]`, linking the index to a column that doesn't exist; it now keeps the index's ID and columns, and gives each field a `sortOrder` (`desc`, or `desc nulls last` with a nulls placement), as `prisma-schema` writes Prisma 7's `sort:`. An expression index (`@@index(expression: …)`), which has no columns, failed the `prisma/keys` stage; it now has its SQL as `data.expression` and is identified by the name the schema gave it. Indexes whose columns are plain names are unchanged.
