---
id: '0118'
title: "An extractor takes a tool's reading of its own files from that tool, and fails when the tool can't give one"
status: accepted
date: 2026-12-30
kind: decision
supersedes: []
superseded_by: []
keywords:
  - source of truth
  - the tool's own reading
  - the project's own tool
  - tool version
  - reimplement
  - reimplementing
  - reproduce
  - port
  - porting
  - our own copy
  - copy of a tool's logic
  - guess
  - guessing
  - fail
  - fails
  - failure
  - the tool's reason
  - migration history
  - migration tool
  - schema engine
  - compiler
  - Drizzle Kit
  - drizzle-kit
  - reconstruct
  - unmerged migrations
  - unmerged branches
  - merge migration
  - branches
  - tips
  - latest migrations
  - Prisma
  - drizzle-schema
paths:
  - "packages/extractors/**"
  - ".built-ins/extractors/**"
  - "docs/builtins/extractors/**"
  - docs/guides/contribute-a-built-in-extractor.md
links:
  - ".decisions/0017-correctness-over-zero-setup.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0102-built-ins-bundled-until-their-package-publishes.md"
  - ".decisions/0116-prisma-read-by-the-prisma-package.md"
  - docs/builtins/extractors/drizzle-schema.md
  - packages/extractors/drizzle-typescript/README.md
  - "https://github.com/githubnext/projections/issues/2047"
---

# An extractor takes a tool's reading of its own files from that tool, and fails when the tool can't give one

## Decision

When a tool defines how its files combine or what they mean, such as a migration
tool's history, a schema engine or a compiler, an extractor asks that tool, at
the version the project uses, rather than reproducing its logic. When the tool
can't answer for an input, the extraction fails with the tool's reason, rather
than guessing or using our own copy of its logic. A copy of a tool's logic is
used only where we can show that it matches every version of the tool a project
may use, now and as the tool changes.

## Why

- **A guess looks like an answer.** On a PostgreSQL history with two unmerged
  branches, Drizzle Kit 1.0.0-rc.6's `reconstruct()` refuses to pick one. Asked
  to reconstruct one branch's latest migration, it succeeds and silently drops
  the other branch's tables
  ([#2047](https://github.com/githubnext/projections/issues/2047)). A diagram
  missing tables reads as a change the project never made.
- **Even the tool's own answer can depend on what it was given.** When two
  branches set the same column's default and an empty merge migration joins
  them, the reconstructed default depends on the order of the merge's parents
  ([#2047](https://github.com/githubnext/projections/issues/2047)). Our own copy
  of the merge would have to choose an order too, and could only guess at what
  the tool does now or will do next.
- **The tool changes.** Drizzle Kit's snapshot format changed three times in its
  1.0 pre-releases. A copy of its logic drifts with every release, and a project
  sees the drift as changes in its schema.
- Correctness comes before working on every input
  ([0017](0017-correctness-over-zero-setup.md)): a failure that gives the tool's
  reason is something a team can act on, and a wrong diagram isn't.

## Implications

- `drizzle-schema` fails on a PostgreSQL history with two or more latest
  migrations, instead of combining compatible branches as its Rust reader did.
  The failure says to merge them with Drizzle Kit, and its details name the
  latest migrations and give Drizzle Kit's own message. It never reconstructs
  one branch alone. For a merged history it gives what Drizzle Kit reconstructs.
- `drizzle-schema` reads with the Drizzle Kit it bundles (1.0.0-rc.6), the one
  its library depends on, not the project's own, until the library reads with
  the project's installation.
- Prisma already follows this: `@githubnext/projections-prisma` asks the schema
  engine the project's own Prisma ships, and accepts and refuses what that
  Prisma version does, with Prisma's own messages
  ([0116](0116-prisma-read-by-the-prisma-package.md)).
- A built-in moving to its ecosystem's language
  ([0092](0092-built-ins-may-require-ecosystem-runtimes.md),
  [0102](0102-built-ins-bundled-until-their-package-publishes.md)) drops a Rust
  copy of its tool's logic, and the behavior that copy alone gave, rather than
  porting it.

## Rejected alternatives

- Porting the Rust reader's branch merge to TypeScript, so `drizzle-schema`
  keeps combining compatible unmerged PostgreSQL branches: it is our own copy of
  Drizzle Kit's logic, which can't be shown to match every version a project may
  use, and it combines what Drizzle Kit itself refuses to.
- Reading one of the latest migrations, the newest say: it silently drops the
  other branches' changes.
