---
id: '0126'
title: Scheduled removals live in .deprecations.yaml, and a release can't ship one that's due
status: accepted
date: 2026-12-31
kind: decision
supersedes: []
superseded_by: []
keywords:
  - deprecation
  - deprecations
  - deprecated
  - deprecate
  - removal
  - removals
  - scheduled removal
  - scheduled removals
  - remove by
  - due
  - overdue
  - deprecations.yaml
  - .deprecations.yaml
  - "#[deprecated]"
  - "@deprecated"
  - Obsolete
  - tracking issue
  - removal issue
  - release gate
  - tools version
  - version check
  - alias for one release
paths:
  - .deprecations.yaml
  - tools/cli/src/lib/deprecations.ts
  - tools/cli/src/lib/deprecation-markers.ts
  - docs/maintainers/scheduled-removals.md
links:
  - "https://github.com/githubnext/projections/pull/2104"
  - "https://github.com/githubnext/projections/issues/2057"
  - .decisions/0048-deprecation-optional-before-1-0.md
  - docs/maintainers/scheduled-removals.md
---

# Scheduled removals live in .deprecations.yaml, and a release can't ship one that's due

## Decision

`.deprecations.yaml` is the single source of truth for scheduled removals.
Everything deprecated that still ships has an entry there: what it is, what
replaces it, the release that deprecated it, the release it must be gone by, and
where it lives. Deprecating something adds its entry, and removing it deletes
the entry, each in the same pull request. An entry may link a tracking issue,
but it needs none.

A release can't be cut while an entry is due by it: `tools version` refuses the
bump, and the version check fails a release that has one. Every deprecation
marker in shipped code names its entry, `(deprecations: <id>)`.

## Why

Removal issues live outside the repository, and nothing makes anyone check them
at release time. So deprecations outlived their schedule: the flat layout was
deprecated in 0.5.0, and `--ci` outlived its one minor release. A file that the
release command reads is checked at every release. Markers that name entries
mean code can't gain a deprecation without a schedule.

## Implications

- This replaces only one requirement of
  [0048](0048-deprecation-optional-before-1-0.md): that every shipped
  deprecation has an open removal issue, which the deprecating pull request
  opens and the removal closes. An issue may still discuss a removal, but the
  entry is its schedule. The rest of 0048 stands: the CLI's bundled extractors,
  and before 1.0, deprecation stays optional.
- Postponing a removal is a reviewed change to its entry's `remove`, with a note
  that says why.
- An entry can describe any public surface: an API, a flag, a setting, an
  emitted value, a schema field or value, a protocol message, a file layout or a
  built-in.
- `tools check` fails an entry whose locations no longer match, so an entry
  doesn't outlive its removal either.
- Fields a v0 schema marks deprecated also stay in `removed-in-v1.json`, which
  gates the major release
  ([0093](0093-schema-field-replaced-in-three-steps.md)).
- A flip that deprecates built-in names
  ([0102](0102-built-ins-bundled-until-their-package-publishes.md)) adds entries
  here rather than keeping a ledger of its own.

## Rejected alternatives

- Tracking issues alone (0048 as it stood): nothing checks them at release time,
  and they were forgotten.
- A warning at release instead of a failure: a warning is as easy to miss as an
  issue, while a failure forces the removal or an explicit, reviewed reschedule.
- A ledger per area (one for built-in names, one for SDK APIs): that leaves
  several places to look; `removed-in-v1.json` stays only for schema pointers
  due at a major, because they need v1 upgrade steps.
- Inferring the schedule from markers, such as `since` plus one minor: flags,
  settings, emitted values and layouts have no code marker, and the removal
  release is a decision, not a formula.
