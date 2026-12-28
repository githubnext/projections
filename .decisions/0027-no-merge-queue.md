---
id: '0027'
title: "No merge queue: pull requests merge on their own checks"
status: superseded
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: ['0099']
keywords:
  - merge queue
  - merge_group
  - merging
  - merge
  - squash
  - squash merge
  - ci-ok
  - fragment
  - required checks
  - red main
  - broken main
  - main is red
  - release
  - releases
  - tagging
  - green main
paths:
  - ".github/workflows/**"
  - .github/ci-rules.json
  - docs/maintainers/merging.md
links:
  - docs/maintainers/merging.md
  - "https://github.com/githubnext/projections/pull/1063"
---

# No merge queue: pull requests merge on their own checks

## Decision

Pull requests squash-merge into `main` once their own `ci-ok` and `fragment`
checks pass, without a merge queue. `main` may be red between releases, and a
release is tagged only from a `main` commit whose own full CI run passed.

## Why

The merge queue ran CI twice for every pull request, held merges to two or three
an hour and dropped pull requests over flaky tests. Its fast subset still let a
breaking change merge.

## Implications

- Fix a red `main` forward with a following pull request; don't freeze `main`.
- See [merging](../docs/maintainers/merging.md) for when to revisit this.
