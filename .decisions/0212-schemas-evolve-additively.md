---
id: '0212'
title: Schemas evolve additively
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - schema
  - JSON Schema
  - additive
  - breaking change
  - major version
  - compatibility
  - artifact
  - field
  - versioning
paths:
  - 'packages/schemas/**'
links:
  - docs/maintainers/schema-publishing.md
---

# Schemas evolve additively

## Decision

Published schemas evolve only additively within a major version, because one
release reads artifacts another wrote.

## Why

A pull request compares against an artifact an older release published, and
hosts and other people's tools read whatever they're given.
