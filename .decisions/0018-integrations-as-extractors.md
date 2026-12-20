---
id: '0018'
title: Integrations are separately versioned extractors in their ecosystem's language
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - integrations
  - integrations as extractors
  - extractors
  - extractor
  - extensions
  - extension
  - plugins
  - plugin
  - ecosystem
  - ecosystem language
  - versioning
  - semver
  - separately versioned
  - own version
  - package manager
  - development dependency
  - lockfile
  - pinned
  - pinning
  - extractor protocol
  - protocol
  - seam
  - Rust extractors
  - bundled
  - language-neutral
  - facts layer
  - core facts
  - facts seam
  - facts document
  - helper
  - Prisma
  - Drizzle
  - .NET
  - Kubernetes
  - OpenAPI
  - Terraform
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - docs/design/proposals/extractor-sdks.md
links:
  - "https://github.com/githubnext/projections/pull/1309"
  - docs/design/proposals/extractor-sdks.md
---

# Integrations are separately versioned extractors in their ecosystem's language

## Decision

An integration with a code ecosystem is an extractor, with a version of its own,
written in that ecosystem's language and installed and pinned by its package
manager. Extractors for language-neutral formats are written in Rust and bundled
with the CLI. Core has one seam, the versioned extractor protocol, and no facts
layer.

## Why

An ecosystem's breaking change then never bumps core's major version, and a team
customizes an extractor in a language it already writes. Projections runs last
in CI ([0002](0002-runs-last-in-ci.md)), so the ecosystem's runtime is already
there, and the lockfile pins the extractor's version.

## Implications

- An extractor takes the repository and its options and returns an extraction.
  Core versions the protocol and the extraction format, which rarely break.
- Comparisons extract each side with the extractor version pinned at that
  commit.
- How an extractor reads its source, and any helper it runs, are its own: a .NET
  extractor's helper output is private to it, not a contract core carries.
- Extractors combine only within one extractor, by composing stages
  ([0045](0045-extractions-combine-within-one-extractor.md)). What ships bundled
  is [0030](0030-bundled-extractors.md).

## Rejected alternatives

- A facts layer in core that every integration feeds: a second contract to
  version for every ecosystem, with one integration split across two languages.
- Installing an extractor on demand: it would download and run code the team
  never added to its lockfile, at a version the team didn't pin.
