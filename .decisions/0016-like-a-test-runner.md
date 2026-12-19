---
id: '0016'
title: Projections runs code, like a test runner
status: accepted
date: 2026-12-18
kind: principle
supersedes: []
superseded_by: []
keywords:
  - test runner
  - jest
  - running code
  - run code
  - code execution
  - execute
  - trust
  - "--trust"
  - security
  - sandbox
  - unreviewed
  - dependencies
  - arbitrary code
  - untrusted code
  - avoid running code
paths:
  - "packages/cli/**"
  - "packages/extractors/**"
  - docs/guides/security.md
links:
  - docs/guides/security.md
  - "https://github.com/githubnext/projections/pull/1309"
---

# Projections runs code, like a test runner

## Decision

Think of Projections as a test runner: running the repository's code, its
dependencies included, is expected. Keep the conservative `--trust` model, but
don't add machinery or give up design quality just to avoid running code.

## Why

The most definitive answers come from the project's own tools and code, as a
test runner's do. Designs bent to avoid running code are weaker and harder to
customize, while the explicit trust boundary already protects people who haven't
opted in.

## Implications

- Repository code still runs only with explicit trust, as
  [security](../docs/guides/security.md) describes.
- An extractor running in the team's own language and runtime is acceptable, and
  preferred when it's more correct.

## Rejected alternatives

- Static-only extraction, sandboxes or interpreters adopted mainly to avoid
  executing code: they give weaker answers and are harder to customize, while
  the `--trust` boundary already protects people who haven't opted in.
