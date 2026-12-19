---
id: '0012'
title: JSON Schemas evolve strictly additively within a major version
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - schema
  - schemas
  - JSON Schema
  - versioning
  - semver
  - breaking change
  - backwards compatible
  - backward compatibility
  - compatibility
  - additive
  - major version
  - migration
  - TypeBox
paths:
  - "packages/schemas/**"
links:
  - "CONTRIBUTING.md#invariants"
  - docs/maintainers/schema-publishing.md
---

# JSON Schemas evolve strictly additively within a major version

## Decision

JSON Schemas evolve strictly additively within a major version.

## Why

Artifacts written by one version are read by another: by hosts, by comparisons
against an older commit's artifact, and by other people's tools.

## Implications

- Add optional fields; never remove, rename or narrow one within a major
  version.
- A breaking change is a new major version of the schema.
