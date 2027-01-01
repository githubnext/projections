---
id: '0201'
title: 'Extraction runs only on the owner''s compute'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - compute
  - hosted
  - service
  - website
  - commenter
  - artifact
  - CI
  - local
  - security
  - sandbox
  - arbitrary code
  - where extraction runs
paths:
  - 'packages/integrations/**'
  - docs/design/local-execution.md
links:
  - docs/design/local-execution.md
---

# Extraction runs only on the owner's compute

## Decision

Extraction runs only on compute where the repository's owner already runs its
code: their own machine or their own CI. Nothing Projections operates ever runs
an extractor; hosted views and services only read artifacts the owner published.

## Why

Extraction runs the repository's code and its dependencies. Where the owner
already runs them, it adds no new place for that code to run; a service that
extracted other people's repositories would have to run arbitrary code for
everyone.
