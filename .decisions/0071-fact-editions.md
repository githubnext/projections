---
id: '0071'
title: A fact missing on one side is never ambiguous
status: proposed
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - fact editions
  - edition
  - editions
  - unrecorded
  - one-sided
  - one side
  - ONE_SIDED
  - missing fact
  - absent fact
  - default value
  - defaults
  - mixed-version comparison
  - mixed versions
  - older release
  - older extractor
  - upgrade test
  - contract.native
  - native facts
  - api/v0
  - api-compatibility
  - vocabulary
  - fieldRefKind
  - refLike
  - placed
  - printed
  - scoped
  - since
  - signature fallback
  - not recorded
  - database/v0
  - namespace
paths:
  - packages/engine/src/volatility/**
  - packages/engine/src/comparison/**
  - packages/engine/src/data_rules/**
  - packages/comparators/api-compatibility/**
  - packages/comparators/runtime/**
  - packages/schemas/schemas/**
  - "packages/extractors/*-public-api/**"
  - docs/design/public-api-fidelity.md
links:
  - docs/design/proposals/fact-editions.md
  - "https://github.com/githubnext/projections/pull/1848"
  - "https://github.com/githubnext/projections/pull/1821"
  - "https://github.com/githubnext/projections/pull/1828"
  - "https://github.com/githubnext/projections/pull/1830"
  - "https://github.com/githubnext/projections/pull/1929"
---

# A fact missing on one side is never ambiguous

## Decision

Each optional fact in a domain schema or vocabulary declares, on its schema
property, the edition that added it (`since`) and, when it has one, its
`default` (absent means that value); a fact without a `default` is absent when
not recorded. Each extraction declares the editions its extractor writes
(`editions`) and the facts this run didn't record (`unrecorded`). One rule in
the Engine compares every fact:

- known to both sides: compared, with absent read as its default;
- known to one side only: a default value is no change, and a non-default one
  makes the item `modified` with the fact reported as `unrecorded`, which
  `api-compatibility` classifies `unknown` for that declaration alone;
- a fact without a default is never a change when only one side has a value.

`api/v0` adopts it first, and its native facts move into one typed vocabulary
per ecosystem; `database/v0` follows.

## Why

A pull request's base is often extracted by an older release than its head
([0003](0003-ci-job-projects-own-commit.md)). Today an extraction can't say
whether a missing fact is its default or one its extractor didn't know. So each
new fact settles that by hand, in the Engine's `ONE_SIDED` allowlist, in the
comparator rules and in prose, and .NET's native facts got three different
mechanisms: an allowlist entry (#1821), a rule that ignores a one-sided fact and
per-fact readings of the signature (#1828, #1830, #1929). Defaults alone would
turn an old base into false breaks, an allowlist hides real changes, and
extractor versions don't reach third-party or command extractors. See the
[proposal](../docs/design/proposals/fact-editions.md).

## Implications

- Supersedes the "Only `printed`" implication of
  [0043](0043-public-api-fidelity.md): `printed` becomes a fact without a
  `default`, like any other, and `ONE_SIDED` goes away.
- `since` is a plain keyword on the property, with no `x-` prefix: JSON Schema
  ignores keywords it doesn't know. Whether a fact has a default is whether
  `default` is present; nothing else marks it.
- Additive within `v0` ([0012](0012-additive-schemas.md)): optional envelope
  fields and schema annotations. Readers ship a release before any writer.
- An extraction without editions reads as edition 1: the facts of the last
  release before this lands. It is never placed by its provenance release. It
  knows an edition 1 fact only where it writes it, since older releases lack
  some, so an absent one stays absent rather than taking its default, and the
  signature fallbacks for those facts read it first. They stay until such
  artifacts age out.
- The default comparator and the `api` renderer show an unrecorded fact as not
  recorded on that side, an honest unknown, distinct from an ordinary
  modification.
- The SDKs write editions from a generated constant, and a stage that writes a
  fact registers it, so dropping the stage marks the fact unrecorded
  ([0019](0019-extractors-are-stage-pipelines.md),
  [0021](0021-built-ins-from-public-parts.md)).
- `api-compatibility` adds an `unknown` finding for each unrecorded fact beside
  the findings for facts that changed, so a proven break stays `breaking` and
  the uncertainty outranks a compatible or additive change.
- The upgrade test (#1848) stays as the guardrail and becomes edition-aware: a
  fact that lands without a declaration fails its identity check, and a declared
  fact's `unrecorded` difference against an older release is the declared
  answer, not a failure, without adding to its known failures.

## Rejected alternatives

- The status quo allowlist and per-rule handling: every author must remember,
  and a skipped path hides a change the base's extractor couldn't see.
- Defaults without editions: an old extractor's missing non-default value reads
  as the default, so an unchanged API reports a break.
- The producer's version with a minimum extractor version per fact: raw
  extractor output and command extractors carry no version, extractors are
  versioned per ecosystem ([0018](0018-integrations-as-extractors.md)), and it
  can't express a dropped stage.
- The full list of recorded facts in each extraction: exact, but a list of paths
  in every extraction that can drift from what the extractor writes, where
  editions plus `unrecorded` say the same compactly because facts are only
  appended ([0012](0012-additive-schemas.md)).
- Placing an extraction without editions by its provenance release: raw output
  and command extractors carry none, so it would be a second path that covers
  only our built-ins.
