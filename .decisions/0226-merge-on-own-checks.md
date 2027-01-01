---
id: '0226'
title: Pull requests merge on their own checks
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - merge queue
  - merge
  - ci-ok
  - main
  - red
  - release
  - CI
  - checks
  - squash
paths: []
links:
  - docs/maintainers/merging.md
  - docs/maintainers/ci-rules.md
---

# Pull requests merge on their own checks

## Decision

Pull requests merge on their own checks, without a merge queue, so `main` may be
red between releases; a release is cut only from a commit known to be good.

## Why

A merge queue ran CI twice for every pull request, held merges to a few an hour
and dropped them over flaky tests. Users run releases, not `main`.
