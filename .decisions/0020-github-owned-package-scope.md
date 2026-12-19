---
id: '0020'
title: Packages use a GitHub-owned scope
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - package names
  - package name
  - naming
  - npm scope
  - scope
  - "@githubnext"
  - "@githubnext/projections"
  - namespace
  - crates.io
  - PyPI
  - NuGet
  - Go module
  - registry
  - publishing
  - extension names
  - generic scope
paths:
  - "packages/**/package.json"
  - docs/maintainers/npm-publishing.md
links:
  - "https://github.com/githubnext/projections/pull/1309"
  - docs/maintainers/npm-publishing.md
---

# Packages use a GitHub-owned scope

## Decision

Every Projections package, separately published extractors included, is named
under a GitHub-owned namespace: `@githubnext/projections-*` on npm, and the
equivalent on each other registry. Never a generic scope such as
`@projections/*`.

## Why

We can't assume generic names are available to us, and a GitHub-owned namespace
tells people who publishes the package.

## Implications

- A separately published extractor is, for example,
  `@githubnext/projections-prisma`.
- Other registries use the equivalent GitHub-owned names:
  `GitHubNext.Projections.*` (NuGet), `com.githubnext.projections:<artifact>`
  (Maven), `githubnext-projections` (PyPI, RubyGems) and
  `githubnext_projections` (Hex).
