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
[0210](0210-conventions-are-code.md)) sharing one context. By order and names
alone, wrappers and replacements can drop work later stages rely on, and names
break under refactors.

## Implications

- A guarantee is a public, namespaced constant named for a state and documented
  with what holds once given, unparameterized and unversioned. Its value
  (`<extractor>/guarantee/<name>`) never equals a stage name.
- It may carry a check over the pipeline's state, in its extractor's language,
  where cheap and meaningful.
- A pipeline fails before it extracts when a stage needs a guarantee no earlier
  stage gives, or a replacement drops one the replaced stage gave. After a stage
  that gives one, it fails, naming that stage, if the check fails or, without
  one, the stage didn't declare it.
- Every SDK and Starlark declare them alike, with a conformance case each,
  replacing ad hoc ordering checks.

## Rejected alternatives

- A `needs` that inserts a stage giving it: it hides ordering, and two givers
  conflict.
