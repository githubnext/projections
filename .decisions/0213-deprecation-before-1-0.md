---
id: '0213'
title: 'Before 1.0, deprecation is optional and always scheduled'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - deprecation
  - deprecated
  - '1.0'
  - breaking change
  - removal
  - schedule
  - deprecations.yaml
  - alias
  - release
paths:
  - '.deprecations.yaml'
links:
  - docs/maintainers/scheduled-removals.md
---

# Before 1.0, deprecation is optional and always scheduled

## Decision

Before 1.0 a public API may change at once, with no deprecation owed. When
something is deprecated instead, its removal is scheduled in
`.deprecations.yaml`, and a release can't ship while a removal is due.

## Why

Breaking at once keeps pre-1.0 work moving, and no release owes anyone a window.
A removal that lives only in an issue outlives its schedule; one the release
command reads can't.
