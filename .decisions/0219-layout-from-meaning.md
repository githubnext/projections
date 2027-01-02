---
id: '0219'
title: Layout comes from meaning
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - layout
  - position
  - coordinates
  - placement
  - pin
  - arrange
  - deterministic
  - group
  - contains
  - renderer
paths:
  - 'packages/renderers/**'
links: []
---

# Layout comes from meaning

## Decision

A built-in renderer lays items out as a deterministic function of the extraction
and its options, never from stored coordinates or per-item placement; to arrange
items differently, a team adds meaning to the extraction or writes its own
renderer.

## Why

Stored positions go stale as the code changes, and fight a comparison that lays
out both revisions by the same rules. Meaning in the extraction serves every
renderer, host and agent.
