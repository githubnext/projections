---
id: '0211'
title: Only structured facts are compared
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - presentation
  - propagated
  - volatile
  - generated
  - special values
  - structured facts
  - comparison
  - change
  - written
  - signature
  - idiom
paths: []
links:
  - docs/concepts/special-values.md
---

# Only structured facts are compared

## Decision

A comparison judges an item's structured facts. Values that differ for other
reasons (presentation in an ecosystem's idiom, propagated, volatile or
generated) are declared as such, stay visible and never count as a change on
their own.

## Why

Modeling every ecosystem's idiom as data would be exhausting, and counting a
checksum or a reprinted signature as a change buries the real one. Declaring
each special value keeps it visible without letting it hide or fake a change.
