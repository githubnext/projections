---
id: '0014'
title: A failing check is evidence to investigate
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - flaky
  - flake
  - flaky test
  - failing test
  - failing check
  - timeout
  - deadline
  - retry
  - skip
  - assertion
  - fixture
  - loosen
  - weaken
  - disable test
  - red CI
  - test failure
paths: []
links:
  - "CONTRIBUTING.md#invariants"
  - docs/maintainers/flaky-tests.md
---

# A failing check is evidence to investigate

## Decision

A failing check is evidence to investigate, not a reason to loosen a deadline,
drop an assertion or substitute a fixture.

## Why

A check weakened to pass stops catching the bug it found, and the next one like
it.

## Implications

- Find the cause first. If the check itself is wrong, fix it and say why in the
  change.
- See [flaky tests](../docs/maintainers/flaky-tests.md) for tests that fail
  intermittently.
