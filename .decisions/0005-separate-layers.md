---
id: '0005'
title: Collection, acquisition, semantic processing and presentation stay separate
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - layers
  - stages
  - pipeline
  - separation of concerns
  - collection
  - acquisition
  - extraction
  - semantic processing
  - presentation
  - rendering
  - renderer
  - extractor
  - host
  - coupling
  - architecture
paths:
  - "packages/**"
links:
  - "CONTRIBUTING.md#invariants"
---

# Collection, acquisition, semantic processing and presentation stay separate

## Decision

Collection, acquisition, semantic processing (validation, matching, hashing) and
presentation remain separate.

## Why

Each stage can then be replaced, tested and run in a different place, such as
extraction in CI and rendering in a browser, without dragging the others along.

## Implications

- Renderers draw data they are given; they don't extract, fetch or validate it.
- Extractors produce data; they don't decide how it's drawn.
