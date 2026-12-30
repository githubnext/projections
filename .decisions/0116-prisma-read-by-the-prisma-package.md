---
id: '0116'
title: Prisma is read by @githubnext/projections-prisma
status: accepted
date: 2026-12-29
kind: decision
supersedes: ['0062']
superseded_by: []
keywords:
  - Prisma
  - Prisma 5
  - Prisma 6
  - Prisma 7
  - Prisma 8
  - prisma-schema
  - prisma-typescript
  - "@githubnext/projections-prisma"
  - projections-prisma
  - Prisma extractor
  - one extractor
  - two readers
  - kept in step
  - drift
  - parity
  - contract.json
  - contract.ts
  - contract
  - Data Contract
  - emit
  - prisma contract emit
  - schema engine
  - prisma_schema_build_bg.wasm
  - DMMF
  - the project's own Prisma
  - installed Prisma
  - TypeScript SDK
  - Node
  - trust
  - --trust
  - deprecated
  - deprecation
  - bundled
  - Rust
  - Rust library
  - removed
  - IDs
  - history
  - snapshot
  - explore
  - release tarball
paths:
  - "packages/extractors/prisma/**"
  - "packages/extractors/prisma-schema/**"
  - "packages/extractors/prisma-typescript/**"
  - "packages/cli/src/explore/prisma*"
  - "packages/cli/src/explore/prisma/**"
  - "examples/extractors/prisma-soft-delete/**"
  - docs/builtins/extractors/prisma-schema.md
  - docs/design/proposals/extractor-sdks.md
links:
  - ".decisions/0017-correctness-over-zero-setup.md"
  - ".decisions/0019-extractors-are-stage-pipelines.md"
  - ".decisions/0048-deprecation-optional-before-1-0.md"
  - ".decisions/0062-prisma-8-contract-in-prisma-schema.md"
  - ".decisions/0092-built-ins-may-require-ecosystem-runtimes.md"
  - ".decisions/0117-conventions-are-code.md"
  - packages/extractors/prisma-typescript/README.md
  - examples/extractors/prisma-soft-delete/README.md
  - docs/builtins/extractors/prisma-schema.md
  - "https://github.com/githubnext/projections/pull/1312"
  - "https://github.com/githubnext/projections/pull/1794"
  - "https://github.com/githubnext/projections/pull/2048"
  - "https://github.com/githubnext/projections/issues/2053"
  - "https://github.com/prisma/orm/blob/main/docs/architecture%20docs/subsystems/1.%20Data%20Contract.md"
---

# Prisma is read by @githubnext/projections-prisma

## Decision

Prisma projects are read by `@githubnext/projections-prisma`, an extractor on
the TypeScript SDK, with a reader for each Prisma generation: Prisma 8's emitted
`contract.json`, and Prisma 5–7 schemas through the project's own installed
Prisma. There is one Prisma extractor, not two kept in step. The bundled
built-in `prisma-schema` and its Rust library are deprecated, and removed once
the package ships and covers the built-in's remaining inputs and explore's
proposals. The package gives the built-in's IDs, so a project's history carries
over.

## Why

- **One extractor, not two kept in step.** Two readers of the same projects must
  give the same items, IDs and data, so every fix and every new Prisma feature
  lands twice, and whatever lands in only one is drift a project sees as changes
  it never made.
- **A Prisma team customizes in TypeScript.** A Prisma project already has Node,
  and its team writes TypeScript. Its conventions are named stages beside the
  package's (`before`, `after`, `replace` and `without`, drawing with `draw` and
  `connect`), as
  [`prisma-soft-delete`](../examples/extractors/prisma-soft-delete/README.md)
  shows ([0019](0019-extractors-are-stage-pipelines.md)). A Rust program isn't a
  path a Prisma team takes ([0017](0017-correctness-over-zero-setup.md),
  [0092](0092-built-ins-may-require-ecosystem-runtimes.md)). Running that
  extractor with `--trust` is expected, as for any custom extractor.
- **The project's own Prisma is the source of truth.** For Prisma 5–7 the
  package asks the schema engine the project's own `prisma` ships, the one
  `prisma validate` runs, instead of a parser of ours, so it accepts and refuses
  what that Prisma version does, with Prisma's own messages. It already gives
  the built-in's items exactly, with the same IDs, data and evidence lines: on
  each fixture `prisma-schema`'s tests pin that the Prisma version accepts (13
  of 15 with Prisma 5.22, all 15 with 6.19 and 7.10), and on cal.com's schema
  with Prisma 6.16 (4,614 items)
  ([#1312](https://github.com/githubnext/projections/pull/1312)).
- **Prisma 8 either way.** The package reads the committed `contract.json`, and
  with `emit` and `--trust` has the project's own Prisma emit it, which covers a
  project whose schema is `contract.ts` and commits no JSON.

## Implications

- `prisma-schema` keeps working, deprecated, until the package ships (as a
  release tarball, [#2048](https://github.com/githubnext/projections/pull/2048),
  later on npm) and covers what the built-in still does alone: its `snapshot`
  input, explore proposing a Prisma project, which then proposes the package,
  and the built-in's IDs for every contract it reads, a PostgreSQL contract's
  late-bound namespace (`unbound`) included. Until then, a project whose
  contract uses that namespace gets other IDs from the package. Its Rust library
  is removed with it. The deprecation has a tracking issue for the removal
  ([#2053](https://github.com/githubnext/projections/issues/2053),
  [0048](0048-deprecation-optional-before-1-0.md)).
- A project that moves its definition from the built-in to the package, or from
  Prisma 7 to Prisma 8, keeps its items' IDs. The package identifies a Prisma 8
  contract's items as 0062 did: the late-bound namespace (`unbound`) is the
  database's default schema, and an index Prisma 8 named is identified by its
  content ([#1794](https://github.com/githubnext/projections/pull/1794)). A
  contract can't tell a model's explicit `@@schema("public")` from the default,
  so a project moving from such a Prisma 7 schema sets the package's
  `namespaces` input to `"all"`.
- IDs carry over, but not every datum: the package records a Prisma 8 column's
  storage type (`int4`), as its contract does, where the built-in gives the
  Prisma scalar the same model has in Prisma 7 (`Int`). A comparison across that
  move shows those columns' types changed, under the same IDs.
- The Prisma 5–7 reader drives Prisma's schema engine through an interface
  Prisma doesn't document. It fails clearly, naming the Prisma version, on an
  engine it doesn't know, and a Prisma release that changes the interface needs
  a release of the package.
- Comparing Prisma 5–7 revisions needs each revision's own Prisma installed. The
  runner installs a commit's own packages, with `--trust` and `--remote`, when
  its JavaScript lockfile differs from the working tree's. With `--trust` alone
  that extraction fails, unless `--hold-extractor` lends it the working tree's
  ([first extractor](../docs/guides/first-extractor.md#6-declare-its-environment-when-it-needs-dependencies)).
- A Prisma 8 contract records no documentation comments and no source positions:
  Prisma keeps provenance for diagnostics only
  ([Data Contract](https://github.com/prisma/orm/blob/main/docs/architecture%20docs/subsystems/1.%20Data%20Contract.md)).
  So evidence names the contract, or the Prisma config the package emitted it
  with, without a line, and a convention written in a `///` comment can't be
  read from it ([0117](0117-conventions-are-code.md)).

## Rejected alternatives

- Keeping `prisma-schema` in Rust beside the package, as
  [0062](0062-prisma-8-contract-in-prisma-schema.md) did, so that reading a
  committed contract needs no Node and no `--trust`: two readers kept in step
  drift, and a Prisma team customizes in TypeScript, not Rust.
- Splitting by version, Rust for Prisma 8's contract and TypeScript for Prisma
  5–7: still two extractors kept in step, and a project moving from Prisma 7 to
  Prisma 8 would change extractors.
- Parsing Prisma 5–7 schemas with a parser of our own: it would drift from what
  the project's own Prisma accepts.
