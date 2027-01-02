---
id: '0208'
title: 'Integrations are extractors in their ecosystem''s language'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - integration
  - ecosystem
  - extractor SDK
  - SDK
  - language
  - idioms
  - bundled
  - language-neutral
  - protocol
  - seam
  - parser
  - Rust
  - Python
  - Java
  - '.NET'
  - Go
  - TypeScript
paths:
  - 'packages/extractors/**'
links:
  - docs/design/proposals/extractor-sdks.md
---

# Integrations are extractors in their ecosystem's language

## Decision

An integration with a code ecosystem is a separately versioned extractor written
in that ecosystem's language, on an SDK that depends on the language alone and
follows its idioms; language-neutral formats are read in Rust inside the CLI.
Core's only seam with extractors is the versioned extractor protocol: no facts
layer and no parsing service.

## Why

An ecosystem's breaking change then never bumps core, a team customizes an
extractor in a language it already writes, and its package manager pins the
extractor. An SDK that depends on nothing else never clashes with a team's own
dependencies.

## Implications

- A built-in ships inside the CLI until its library publishes
  ([interim bundling](../docs/builtins/README.md#interim-bundling)).
