---
id: '0021'
title: Built-ins are made from public parts
status: accepted
date: 2026-12-18
kind: principle
supersedes: []
superseded_by: []
keywords:
  - built-ins
  - built-in
  - builtin
  - builtins
  - public parts
  - public utilities
  - stages
  - pipeline
  - composition
  - compose
  - decomposable
  - decompose
  - decomposition
  - utilities
  - library
  - house conventions
  - customization
  - fork
  - forking
  - patch
  - helpers
  - declarative
  - configuration
  - pending
  - .built-ins
paths:
  - "packages/extractors/**"
  - "packages/renderers/**"
  - ".built-ins/**"
  - docs/design/built-ins-from-public-parts.md
links:
  - docs/design/built-ins-from-public-parts.md
---

# Built-ins are made from public parts

## Decision

Every built-in extractor and renderer is a thin composition of public, typed
utilities, so a team adds its house conventions with a stage of its own, never
by forking, patching or swapping a helper. A declarative input is only sugar
over a stage.

## Why

No static configuration can anticipate every team's conventions. A built-in made
of public parts that a team can recompose stays useful when it doesn't fit
exactly.

## Implications

- For an extractor, the public parts are its named stages and its default
  pipeline ([0019](0019-extractors-are-stage-pipelines.md)).
- Declare a new built-in in `.built-ins/`, never under `pending`, which only
  shrinks. `npm run check:built-ins` enforces it.
- See
  [built-ins made from public parts](../docs/design/built-ins-from-public-parts.md).

## Rejected alternatives

- Closed built-ins configured only by options: no static configuration
  anticipates every team's conventions, so a team that doesn't fit has to fork.
