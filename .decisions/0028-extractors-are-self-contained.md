---
id: '0028'
title: Extractors are self-contained
status: superseded
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by:
  - '0045'
keywords:
  - self-contained
  - independent extractors
  - cross-extractor
  - cross extractor
  - references between extractors
  - reference another extractor
  - joins
  - join
  - link
  - linking
  - combine
  - combining extractions
  - merge
  - merging
  - union
  - dependency between extractors
  - dependencies between extractors
  - extractor dependencies
  - shared IDs
  - shared identifiers
  - foreign keys
  - upstream
  - extractor.upstream
  - composition
  - compose
  - downstream
  - facts
  - extensions
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - "docs/design/proposals/**"
  - docs/design/extractor-composition.md
  - docs/contracts/extractors.md
links:
  - docs/design/extractor-composition.md
  - docs/contracts/extractors.md
  - "https://github.com/githubnext/projections/pull/1309"
---

# Extractors are self-contained

## Decision

One extractor's output never refers to another extractor's output implicitly.
Extractions are combined only by an explicit downstream extractor that declares
the others under `extractor.upstream` and owns the merge.

## Why

An extraction that silently depends on another can't be cached, compared or
trusted on its own, and the runner can't know what to re-extract when either
changes. Making the dependency explicit keeps each extraction deterministic and
puts the merge rule, which depends on the domain, with the code that knows the
domain. [Extractor composition](../docs/design/extractor-composition.md) is
adopted and specifies how.

## Implications

- An extractor never assumes another ran, and its items never refer to items in
  another extraction.
- To combine or link extractions (joins, shared IDs, a union), write a
  downstream extractor with `extractor.upstream`. It chooses the ID convention
  and the rule for overlapping items.
- Composing stages, utilities and primitives from several published extractors
  within one extractor isn't a dependency between extractors, and is allowed
  ([0037](0037-compose-parts-of-any-extractors.md)).
- Every extractor follows the same rule, however it's packaged or named. "How do
  extractors reference each other?" isn't an open question; reopening it needs a
  record that supersedes this one.

## Rejected alternatives

- Implicit references or joins between extractions, resolved by the runner, a
  renderer or a shared facts layer: an extraction would silently depend on
  another, so it couldn't be cached, compared or trusted on its own.
- A built-in `union` extractor: it could merge extractions of one schema but not
  attach new facts, the main reason for composition, and a downstream extractor
  does the same merge in a few lines (see
  [extractor composition](../docs/design/extractor-composition.md#what-we-built)).
