---
id: '0009'
title: First-party extractors, comparators and renderers use the public SDKs
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - first-party
  - first party
  - built-in
  - builtin
  - built-ins
  - SDK
  - public API
  - internal API
  - privileges
  - dogfooding
  - extractor
  - comparator
  - renderer
  - runner
  - CLI internals
paths:
  - "packages/extractors/**"
  - "packages/comparators/**"
  - "packages/renderers/**"
links:
  - "CONTRIBUTING.md#invariants"
  - docs/design/built-ins-from-public-parts.md
---

# First-party extractors, comparators and renderers use the public SDKs

## Decision

First-party extractors, comparators and renderers use the same public SDKs as
anyone, never the runner, CLI, host or runtime that runs them.

## Why

If built-ins need private access, so will everyone else's extractors and
renderers, and the SDKs stay too weak to build real ones. Using the public SDKs
proves they are enough.

## Implications

- A built-in that needs something the SDK lacks adds it to the SDK, publicly and
  typed. [0033](0033-sdk-functions-for-built-ins.md) says how: without sign-off,
  unless it is a new SDK concept.
- See [0021](0021-built-ins-from-public-parts.md): built-ins are also made from
  public parts.
