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
  - deprecated
  - deprecation
  - before 1.0
  - pre-1.0
  - replace a field
  - replacing a field
  - rename a field
  - upgrade step
  - removed in v1
  - ledger
paths:
  - "packages/schemas/**"
links:
  - "CONTRIBUTING.md#invariants"
  - docs/maintainers/schema-publishing.md
  - packages/schemas/removed-in-v1.json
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
- Before 1.0, breaking changes are allowed
  ([0048](0048-deprecation-optional-before-1-0.md)) in behavior and output: what
  the Engine judges, what a command prints, what a writer emits. They never
  reach a schema: a schema doesn't drop or narrow anything an older release
  wrote until that schema's next major version.
- A field is replaced in three steps. First, readers accept both the old and the
  new form, while writers keep writing the old one, so no reader from an earlier
  release meets a field it can't read. In a later release, writers write only
  the new form; readers still accept the old one, which the schema marks
  `deprecated` and the removal ledger lists with its replacement
  (`packages/schemas/removed-in-v1.json` for v0 schemas). The schema's next
  major version leaves the old form out, and code for that version reads older
  documents through one upgrade step at its edge, so nothing past that step
  knows the old form.
