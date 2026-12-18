---
description: A team's own extension of @githubnext/projections-prisma, adding its soft-delete convention
---

# A team's Prisma 8 extension

A repository whose Prisma 8 contract is `prisma/contract.json`. Its team
soft-deletes rows in the tables that have a `deleted_at` column, and wants its
schema projection to show which tables those are.

It installs the extension like any other development dependency
([`package.json`](package.json)) and writes a few lines of its own,
[`.github/projections/schema/extract.ts`](.github/projections/schema/extract.ts):
the extension's default build, `defaults()`, with one pass of its own after the
extension's `tables` pass. The pass adds a `soft-delete` item for each such
table and links it to the table the extension built.
[`projection.json`](.github/projections/schema/projection.json) runs it as a
custom extractor and draws the result with the built-in `database` renderer.

```sh
npm install --save-dev @githubnext/projections-prisma @githubnext/projections-sdk
projections show -p schema --trust
```

A custom extractor is the repository's own code, so Projections runs it only
with `--trust`. The extension's own tests run this script on a shop's contract:
[`example.test.ts`](../../../packages/extensions/prisma/test/example.test.ts).
