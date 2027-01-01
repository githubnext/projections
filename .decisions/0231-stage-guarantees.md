---
id: '0231'
title: Stages state what they require and promise as guarantees
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - guarantee
  - guarantees
  - needs
  - gives
  - requires
  - provides
  - precondition
  - postcondition
  - ordering
  - order
  - stage
  - pipeline
  - compose
  - composition
  - replace
  - before
  - after
  - wrapper
paths:
  - 'packages/sdk/**'
  - 'packages/extractors/sdk*/**'
  - 'packages/extractors/starlark/**'
links:
  - docs/design/extractor-stages.md
---

# Stages state what they require and promise as guarantees

## Decision

Stages express what they require of earlier stages, and what they promise later
ones, as guarantees that a pipeline enforces, rather than relying on stage order
or names.

## Why

Built-ins and teams' conventions are both stages
([0209](0209-built-ins-from-public-parts.md),
[0210](0210-conventions-are-code.md)), sharing one context. By order and names
alone, what one assumes of another is invisible, so a wrapper or a replacement
can silently drop work a later stage relies on, and names break under refactors.

## Implications

- A guarantee is a public, namespaced constant, documented with what is true
  once given, without parameters or versions. Each names a resulting state,
  grouped beside its extractor's stage names; its value, such as
  `typescript-public-api/guarantee/internal-stripped`, never equals a stage
  name.
- A pipeline fails before it extracts when a stage needs a guarantee no earlier
  stage gives, or a replacement drops one the replaced stage gave, and fails
  after a stage that didn't give what it declared. A stage declaring none is
  checked for none.
- Every SDK and Starlark declare them alike, with a conformance case each,
  replacing ad hoc ordering checks.

## Rejected alternatives

- The word "fact": it names .NET's Facts and what a comparison judges
  ([0211](0211-only-structured-facts-are-compared.md)).
