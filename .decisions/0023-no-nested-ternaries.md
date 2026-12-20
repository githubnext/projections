---
id: '0023'
title: No nested ternaries
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - code style
  - style
  - lint
  - eslint
  - ternary
  - ternaries
  - nested ternary
  - no-nested-ternary
  - conditional expression
  - conditional operator
  - decisions in code
  - lookup table
  - early return
  - readability
paths:
  - "**/*.ts"
  - "**/*.tsx"
  - eslint.config.js
links:
  - "docs/maintainers/linting.md#rules-of-our-own"
---

# No nested ternaries

## Decision

Write a decision in code as a named, documented rule (a helper, a lookup table
or a function that returns early), never as nested ternaries.

## Why

A nested ternary hides the decision it encodes: it has no name, no place for a
comment and no obvious way to add a case.

## Implications

- Lint enforces it with `no-nested-ternary`.
- Each new strict lint rule of this kind gets a record of its own.

## Rejected alternatives

- Allowing short nested ternaries: "short" doesn't survive the next added case,
  and the decision still has no name.
