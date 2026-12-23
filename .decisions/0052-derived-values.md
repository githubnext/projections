---
id: '0052'
title: Derived differences remain visible without counting as changes
status: proposed
date: 2026-12-22
kind: decision
supersedes: []
superseded_by: []
keywords:
  - derived
  - derived values
  - deterministic
  - checksum
  - Helm
  - chart stamp
  - comparison noise
  - volatile
  - generated
paths:
  - docs/contracts/extractions.md
  - docs/contracts/comparisons.md
  - docs/design/derived-values.md
  - "packages/engine/**"
  - "packages/schemas/**"
  - "packages/extractors/kubernetes/**"
  - "packages/renderers/**"
links:
  - docs/design/derived-values.md
---

# Derived differences remain visible without counting as changes

## Decision

Propose an extraction-level `derived` class for values fully and
deterministically computed from other facts: their differences remain visible,
but do not by themselves make an item modified or count as changes.

## Why

A derived difference carries no information of its own. It is not run-to-run
variation, generated wording that needs a basis, or a meaningful version a
definition asks a sweep to rank separately. A chart stamp, for example, can
change on every resource when the chart version moves, obscuring an actual
resource change. Keeping the stamp visible preserves context without counting it
as an independent change.

## Implications

- An extraction declares scoped paths, like `volatile`, with neither tolerance
  nor basis. Identity, endpoints, and anything used for matching cannot be
  derived. The [design](../docs/design/derived-values.md) proposes validation,
  comparison output, overlap rules, and canonical-byte treatment.
- The engine judges and validates the difference; renderers and hosts show it
  quietly and may fold repeated differences. A changed source is judged where it
  appears, without tracing dependencies between items.
- A derived difference whose source is not extracted still does not count. This
  is an accepted limitation, including for a checksum of an unseen Secret.
- The first proposed user is `kubernetes-resources` with Helm input:
  `helm.sh/chart` labels and `checksum/*` pod annotations are derived.
  `app.kubernetes.io/version` remains a real change.
- Other built-ins, including lockfile integrity hashes and signatures that
  restate a constant, are candidates for later investigation, not declarations
  made by this proposal.

## Rejected alternatives

- Treating the chart stamp as `presentation.versionAttributes`: that is a sweep
  ranking hint and changes neither comparison status nor the picture.
- Rendering both revisions with a fixed chart version: it hides the version
  difference and can change what templates actually render.
- Giving derived values a basis: deterministic values can be compared directly
  and do not need cached wording reuse; a basis adds a second source of
  judgment.
