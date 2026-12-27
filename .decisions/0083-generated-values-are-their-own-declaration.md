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
  - derived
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
links:
  - docs/design/proposals/generated-declarations.md
  - docs/concepts/special-values.md
  - docs/design/generated-values.md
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

- The schemas stay additive ([0012](0012-additive-schemas.md)). `extraction/v0`
  gains the optional `generated` list and `comparison/v0` an optional
  `generated` list on a change, read by one release before anything writes them.
  `volatile[].generated` and `volatile[].basis`, and `varied[].generated` and
  `varied[].because`, stay valid in v0, marked deprecated, and the Engine judges
  them exactly as today. They go in `extraction/v1` and `comparison/v1`.
- The deprecation ships with an open removal issue
  ([0048](0048-deprecation-optional-before-1-0.md)): the CLI warns when an
  extraction uses the old form and names the new one, and the release notes list
  the move under behavior changes and for renderer authors.
- Normalization keeps each form as written, so existing extractions and CI
  artifacts keep their bytes and digests, and a pull request's base artifact
  from an older release still compares
  ([0003](0003-ci-job-projects-own-commit.md)).
- A basis is ordinary data that no declaration may cover: not volatile, not
  generated, not presentation (0074, proposed in
  [#1616](https://github.com/githubnext/projections/pull/1616)) and not derived
  (0077, proposed in
  [#1660](https://github.com/githubnext/projections/pull/1660)). It's judged
  only through its value.
- The generation store, its keys (declared path and basis digest), `basis()`,
  `generations()`, `provenance.generated`, `--regenerate` and the rules helpers
  `generated.because` and `generated.only` keep their names and meaning.
- All six extractor SDKs gain the `Generated` declaration and the extraction's
  `generated` field through `tools/sdkgen`; the renderer SDK reads both forms,
  so a renderer built on it draws old saved comparisons too.
- The canonical definitions of volatile, generated, presentation and derived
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
