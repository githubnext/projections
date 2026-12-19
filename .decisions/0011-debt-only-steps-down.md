---
id: '0011'
title: Recorded debt only steps down
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - debt
  - technical debt
  - ceiling
  - ceilings
  - baseline
  - suppressions
  - eslint-suppressions
  - ratchet
  - allowlist
  - exceptions
  - lint debt
  - recorded debt
paths:
  - .considered.yaml
  - eslint-suppressions.json
  - .silent-failures.yaml
  - .portability.yaml
  - ".built-ins/**"
links:
  - "CONTRIBUTING.md#invariants"
  - "docs/maintainers/linting.md#recorded-debt"
---

# Recorded debt only steps down

## Decision

Recorded debt only steps down: a ceiling above what the code has fails.

## Why

A ceiling that can rise silently stops measuring anything. Lowering it as debt
is paid keeps the record honest.

## Implications

- Paying debt down means lowering its recorded ceiling in the same change.
- Never raise a ceiling to make a check pass.
