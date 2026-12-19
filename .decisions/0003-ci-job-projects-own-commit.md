---
id: '0003'
title: A CI job projects only the commit it checked out
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - own commit
  - one commit
  - single commit
  - same commit
  - checkout
  - depth 1
  - shallow clone
  - merge base
  - base side
  - base commit
  - base revision
  - producer
  - consumer
  - consumers
  - artifact
  - artifacts
  - compare
  - comparison
  - pull request
  - PR
  - extract another commit
  - CI
  - workflow
  - job
paths:
  - ".github/workflows/**"
  - action.yml
  - "packages/integrations/github-action/**"
  - "compare/**"
  - "comment/**"
  - docs/design/local-execution.md
links:
  - "AGENTS.md#invariants"
  - "docs/design/local-execution.md#ci-and-the-base-side"
---

# A CI job projects only the commit it checked out

## Decision

The job that built and tested a commit projects that commit, in place, and
publishes the extractions as an artifact. Comparing commits and integrating with
pull requests is the job of a separate consumer, which combines published
artifacts and never checks out or extracts another commit.

## Why

A job that didn't build or set up a commit, such as a pull request's merge base,
could extract it wrongly, or fail for reasons unrelated to the pull request.

## Implications

- A pull request's job never extracts the base side. If a feature needs another
  commit's projection, it reads that commit's artifact.
- Consumers render and compare artifacts as data and never run repository
  extractors ([0001](0001-extraction-on-owners-compute.md)).
- [`own-commit.test.mjs`](../packages/integrations/github-action/test/own-commit.test.mjs)
  guards the Action, and its end-to-end test runs it on a depth-1 checkout of a
  single commit.

## Rejected alternatives

- Extracting the merge base in the pull request's job: the job didn't build or
  set up that commit, so its extraction could be wrong, or fail for reasons
  unrelated to the pull request.
- Checking out and building the base again in a second job: it doubles the work
  and can still differ from the run that built that commit on its own branch.
