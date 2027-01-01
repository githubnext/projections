---
id: '0204'
title: Projections runs projections like a test runner
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - test runner
  - trust
  - '--trust'
  - run code
  - runs code
  - host
  - ecosystem runtime
  - program
  - toolchain
  - security
  - execution
paths: []
links:
  - docs/guides/security.md
---

# Projections runs projections like a test runner

## Decision

Projections runs a repository's projections as a test runner runs its tests;
whether to run them at all is the host's choice.

## Why

The most definitive answers come from the project's own tools and code, as a
test's do, and designs bent to avoid running code are weaker and harder to
customize. Where running code is acceptable depends on where it runs, so the
host decides.
