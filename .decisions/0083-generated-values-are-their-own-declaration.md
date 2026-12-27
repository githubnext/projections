---
id: '0083'
title: Generated values are declared in their own list, as a peer of volatile values, never a kind of them
status: proposed
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - generated
  - generated value
  - generated values
  - generated declaration
  - basis
  - bases
  - because
  - regenerated
  - language model
  - LLM
  - model
  - summary
  - summaries
  - AI
  - semantic compute
  - volatile
  - volatility
  - tolerance
  - varied
  - special values
  - presentation
    - propagated

  - deprecation
  - extraction/v1
  - comparison/v1
paths:
  - packages/schemas/schemas/extraction/v0.json
  - packages/schemas/schemas/comparison/v0.json
  - packages/schemas/src/typebox/extraction.ts
  - packages/schemas/src/typebox/comparison.ts
  - packages/engine/src/volatility/**
  - packages/engine/src/parse/volatile.rs
  - packages/comparators/rules/src/library/generated.rs
  - packages/renderers/sdk/src/generated.ts
  - packages/renderers/kit/src/react/generated.tsx
  - docs/contracts/extractions.md
  - docs/design/generated-values.md
  - docs/design/proposals/generated-declarations.md
  - docs/concepts/special-values.md
  - packages/schemas/removed-in-v1.json
  - tools/scripts/check-removed-in-v1.mjs
  - tools/scripts/removed-in-v1.mjs
links:
  - docs/design/proposals/generated-declarations.md
  - docs/concepts/special-values.md
  - docs/design/generated-values.md
  - packages/schemas/removed-in-v1.json
---

# Generated values are declared in their own list, as a peer of volatile values, never a kind of them

## Decision

A generated value is a value that semantic compute outside the inspected system,
a language model, wrote about it. An extraction declares generated values in
their own top-level `generated` list of `{collection?, kinds?, path, basis}`,
beside `volatile`, not as `"generated": true` on a `volatile` declaration. A
comparison reports them in their own `generated` entries on a change, not in
`varied`. Volatile values keep tolerances only.

Volatile and generated are peers: neither is a subset of the other, and no value
is both. The Engine rejects an extraction whose `generated` list covers a value
a `volatile` declaration also covers. A deprecated `volatile[].generated`
declaration keeps today's precedence rules until `extraction/v1`, so saved
extractions stay valid.

The move happens in three steps, each additive within its schema's major version
([0012](0012-additive-schemas.md)):

1. **Read.** The next release's readers (the Engine, rules, renderer SDK, hosts
   and CLI) accept both forms. Writers still write only the old one, so no
   reader from an earlier release meets a field it can't read.
2. **Write.** The release after that, writers (the Engine's comparisons, the
   SDKs, the examples and fixtures) write only the new `generated` lists.
   Readers still accept the old form, which is deprecated, and the CLI warns
   when an extraction uses it.
3. **v1.** `extraction/v1` and `comparison/v1`, at or before 1.0, leave the old
   fields out of the schema entirely. v1 code reads a v0 artifact through one
   upgrade step at its edge, which moves each old-form declaration and entry to
   the new lists, narrowing a plain volatile declaration it overlapped to its
   other kinds, and fails naming both where kinds can't separate them. Nothing
   past that step knows the old form.

Status: proposed. It supersedes no record. When accepted, it reverses the
rejected alternative "A separate `generated` list beside `volatile`" in the
[generated values design](../docs/design/generated-values.md#alternatives-rejected),
which isn't a record.

## Why

Volatile is a statement about the inspected system: its own nature makes the
output differ between runs at one revision, as timings do, and people set a
tolerance for which differences count. Generated is a statement about where a
value came from: something outside the system, a language model, summarized it.
The two share a mechanism (a matched path whose difference the Engine judges
specially) but not a meaning. Declaring generated as a kind of volatile, and
defining it as anything "produced from an identifiable input", taught readers
that a model's summary is a measurement that fluctuates, and let a deterministic
value from an identifiable input pass as generated. A separate list makes the
meaning visible where it's declared, where it's compared and where it's drawn.

## Implications

- Every deprecated field is listed, with its v1 replacement and its upgrade, in
  the "removed in v1" ledger, `packages/schemas/removed-in-v1.json`, which
  starts with `volatile[].generated` and `basis` and `varied[].generated` and
  `because`. A check fails when a schema marks a field deprecated without an
  entry there, so nothing deprecated can outlive v0 unnoticed.
- The deprecation ships with an open removal issue
  ([0048](0048-deprecation-optional-before-1-0.md)), closed by step 3. The
  release notes list step 2 under behavior changes and for renderer authors.
- Normalization keeps each form as written, so existing extractions and CI
  artifacts keep their bytes and digests, and a pull request's base artifact
  from an older release still compares
  ([0003](0003-ci-job-projects-own-commit.md)).
- A basis is ordinary data that no declaration may cover: not volatile, not
  generated, not presentation (0074, proposed in
  [#1616](https://github.com/githubnext/projections/pull/1616)) and not
  propagated (0077, proposed in
  [#1660](https://github.com/githubnext/projections/pull/1660)). It's judged
  only through its value. A propagated value's `cause` follows the same rule.
- The generation store, its keys (declared path and basis digest), `basis()`,
  `generations()`, `provenance.generated`, `--regenerate` and the rules helpers
  `generated.because` and `generated.only` keep their names and meaning.
- All six extractor SDKs gain the `Generated` declaration and the extraction's
  `generated` field through `tools/sdkgen`; the renderer SDK reads both forms,
  so a renderer built on it draws old saved comparisons too.
- The canonical definitions of volatile, generated, presentation and propagated
  values, and the order to test a field against them, live on one page,
  [special values](../docs/concepts/special-values.md).

## Rejected alternatives

- Keeping `generated: true` on `volatile`, with better docs: the declaration
  itself would still say that a model's summary is a kind of run-to-run
  variation, and every reader of the schema, the comparison and the SDK types
  would relearn the confusion.
- Moving the fields at once in v0, accepting the old form for one minor version
  as `--ci` was ([0041](0041-ci-flag-becomes-remote.md)): removing a field
  within a major version breaks 0012, and a pull request's base artifact written
  by the previous release would stop comparing.
- Keeping the old form in v1, deprecated: v1 would carry every v0 mistake
  forward, and each reader would handle two forms for as long as v1 lasts. One
  upgrade step at the edge confines the old form to one place.
- Rewriting the old form into the new list during normalization: every existing
  extraction that uses it would change digest, and cached and CI artifacts would
  disagree with what they recorded.
- Letting a value be both volatile and generated, the generated judgment
  winning: it keeps the subset reading alive and leaves one of the two
  declarations meaningless.
- Requiring a basis part that names the model: the existing guidance leaves
  `model` out when an upgrade shouldn't regenerate, and the Engine can't verify
  what wrote a value anyway. The definition is the contract; the basis records
  only what should trigger regeneration.
