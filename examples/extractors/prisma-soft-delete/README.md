---
description: A team's own extractor built on @githubnext/projections-prisma, adding its soft-delete convention
---

# A team's Prisma 8 extractor

A repository whose Prisma 8 contract is `prisma/contract.json`. Its team
soft-deletes rows in the tables that have a `deleted_at` column, and wants its
schema projection to show which tables those are.

It installs `@githubnext/projections-prisma` like any other development
dependency ([`package.json`](package.json)) and writes a few lines of its own,
[`.github/projections/schema/extract.ts`](.github/projections/schema/extract.ts):
the package's default build, `defaults()`, with one stage of its own after the
package's `tables` stage. The stage adds a `soft-delete` item for each such
table and links it to the table the package built.
[`projection.json`](.github/projections/schema/projection.json) runs it as a
custom extractor and draws the result with the built-in `database` renderer.

Each release attaches both packages, at the CLI's version
([installing](../../../packages/extractors/prisma-typescript/README.md#use-it)):

```sh
version=$(projections --version | cut -d' ' -f2)
release="https://github.com/githubnext/projections/releases/download/v$version"
npm install --save-dev "$release/githubnext-projections-prisma-$version.tgz" "$release/githubnext-projections-sdk-$version.tgz"
projections show -p schema --trust
```

A custom extractor is the repository's own code, so Projections runs it only
with `--trust`. The package's own tests run this script on a shop's contract:
[`example.test.ts`](../../../packages/extractors/prisma-typescript/test/example.test.ts).
