---
id: '0203'
title: A CI job projects only its own commit
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - own commit
  - one commit
  - checkout
  - depth 1
  - shallow clone
  - merge base
  - base side
  - producer
  - consumer
  - artifact
  - compare
  - pull request
  - CI
  - workflow
  - job
paths:
  - '.github/workflows/**'
  - action.yml
  - 'packages/integrations/github-action/**'
  - docs/design/local-execution.md
links:
  - 'docs/design/local-execution.md#ci-and-the-base-side'
---

# A CI job projects only its own commit

## Decision

A CI job projects only the commit it checked out and built, and publishes the
result as an artifact. Comparing commits is a separate consumer's job: it
combines published artifacts and never checks out or extracts another commit.

## Why

A job that didn't build or set up a commit, such as a pull request's merge base,
could extract it wrongly, or fail for reasons unrelated to the pull request.

## Implications

- If a feature needs another commit's projection, it reads that commit's
  artifact.
- [`own-commit.test.mjs`](../packages/integrations/github-action/test/own-commit.test.mjs)
  guards the Action.
