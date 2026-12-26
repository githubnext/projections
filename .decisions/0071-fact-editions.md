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
---

# A fact missing on one side is never ambiguous

## Decision

Each optional fact in a domain schema or vocabulary declares, in the schema,
either its default (absent means that value) or that it has none (absent means
not recorded), and the edition that added it. Each extraction declares the
editions its extractor writes and the facts this run didn't record. One rule in
the Engine compares every fact:

- known to both sides: compared, with absent read as its default;
- known to one side only: a default value is no change, and a non-default one
  makes the item `modified` with the fact reported as `unrecorded`, which
  `api-compatibility` classifies `unknown` for that declaration alone;
- a fact without a default is never a change when only one side has a value.

`api/v0` adopts it first, and its native facts move into one typed vocabulary
per ecosystem.

## Why

A pull request's base is often extracted by an older release than its head
([0003](0003-ci-job-projects-own-commit.md)). Today an extraction can't say
whether a missing fact is its default or one its extractor didn't know. So each
new fact settles that by hand, in the Engine's `ONE_SIDED` allowlist, in the
comparator rules and in prose. In one week three pull requests got it three
different ways (#1821, #1828, #1830). Defaults alone would turn an old base into
false breaks, an allowlist hides real changes, and extractor versions don't
reach third-party or command extractors. See the
[proposal](../docs/design/proposals/fact-editions.md).

## Implications

- Supersedes the "Only `printed`" implication of
  [0043](0043-public-api-fidelity.md): `printed` becomes a no-default fact, like
  any other that declares itself so, and `ONE_SIDED` goes away.
- Additive within `v0` ([0012](0012-additive-schemas.md)): optional envelope
  fields and schema annotations. Readers ship a release before any writer.
- An extraction without editions reads as edition 1: the facts of the last
  release before this lands.
- The SDKs write editions from a generated constant, and a stage that writes a
  fact registers it, so dropping the stage marks the fact unrecorded
  ([0019](0019-extractors-are-stage-pipelines.md),
  [0021](0021-built-ins-from-public-parts.md)).
- The upgrade test (#1848) stays as the guardrail: a fact that lands without a
  declaration fails its identity check.

## Rejected alternatives

- The status quo allowlist and per-rule handling: every author must remember,
  and a skipped path hides a change the base's extractor couldn't see.
- Defaults without editions: an old extractor's missing non-default value reads
  as the default, so an unchanged API reports a break.
- The producer's version with a per-fact `since`: raw extractor output and
  command extractors carry no version, extractors are versioned per ecosystem
  ([0018](0018-integrations-as-extractors.md)), and it can't express a dropped
  stage.
