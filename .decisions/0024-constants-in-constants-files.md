---
id: '0024'
title: Constants live in constants files
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - constants
  - constants.ts
  - magic numbers
  - bare numbers
  - no-bare-numbers
  - numeric literals
  - thresholds
  - timeouts
  - timings
  - sizes
  - limits
  - configuration values
  - lint
  - eslint
paths:
  - "**/*.ts"
  - "**/*.tsx"
  - eslint.config.js
  - tools/scripts/constants-rule.mjs
links:
  - "docs/maintainers/linting.md#rules-of-our-own"
---

# Constants live in constants files

## Decision

Put sizes, thresholds, limits and timings in the package's `constants.ts`, each
with a comment, never inline in render or logic code.

## Why

A bare number hides what it means and where else it has to change. One file per
package collects them, so related values are tuned together.

## Implications

- Lint enforces it with `constants/no-bare-numbers`.
- Each constant's comment says what it measures and its unit.

## Rejected alternatives

- Named constants at the top of each module: the same value ends up defined in
  several modules, and none says what else depends on it.
- Inline numbers with a comment: the comment drifts from the value, and nothing
  finds the value's other uses.
