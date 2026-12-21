---
id: '0047'
title: A signature's normalized items carry their own rendered text
status: proposed
date: 2026-12-20
kind: decision
supersedes: []
superseded_by: []
keywords:
  - rendered
  - rendered text
  - rendered signature
  - idiomatic text
  - native text
  - signature pieces
  - signature parts
  - parameter spans
  - parameter diff
  - parse signature
  - parsing signatures
  - signature parser
  - display string
  - presentation
  - api renderer
  - api/v0
  - contract.signatures
  - separators
  - commas
  - receiver
  - self
  - markers
  - overloads
paths:
  - packages/schemas/src/api-contract.ts
  - packages/engine/src/data_rules/api.rs
  - packages/engine/src/volatility/assess.rs
  - "packages/comparators/api-compatibility/**"
  - "packages/renderers/api/src/**"
  - "packages/extractors/*-public-api/**"
  - "packages/extractors/*-api/**"
  - docs/design/signature-pieces.md
links:
  - docs/design/signature-pieces.md
  - "https://github.com/githubnext/projections/pull/1360"
---

# A signature's normalized items carry their own rendered text

## Decision

Each `api/v0` signature and parameter in `contract.signatures` may carry
`rendered`, its idiomatic text beside its normalized facts: a parameter's
written text and the separator before it, a signature's text before and after
its parameters and its receiver. Joined in written order, they are exactly
`data.signature`. Renderers read them and never split `data.signature` into
parameters; without them they diff it as text. `rendered` is presentation:
change detection and compatibility rules ignore it.

## Why

The extractor wrote each parameter's text and knows which normalized parameter
it is. Recovering that from the joined string means re-implementing every
language's syntax in the renderer, where each gap silently degrades the diff.
Syntax stays in the extractors ([0043](0043-public-api-fidelity.md)), and
keeping the idiomatic text on the item it renders, rather than in a list of its
own, keeps one item's facts and text together.

## Implications

- `rendered` is optional and additive ([0012](0012-additive-schemas.md)), but
  `contract` is a closed record, so Engines released before it reject
  extractions that carry it: readers (schema, Engine, `api-compatibility`, the
  renderer) ship in a release before any built-in writes it.
- The Engine compares declarations with every `rendered` removed, on both sides,
  and `api-compatibility` reads contract facts without it, so a change only
  `rendered` shows is never a change.
- The Engine rejects a declaration whose `rendered` doesn't join to its
  `signature` or is on only some of its items.
- `rendered` is not `printed`: `printed` is the toolchain's text and a
  compatibility fact; `rendered` is the extractor's `signature`, split.
- Each SDK an API extractor uses has a builder that writes `signature` and
  `rendered` together; each extractor fills them in its own library
  ([0021](0021-built-ins-from-public-parts.md)).

## Rejected alternatives

- The renderer locating parameters in the text with per-language rules: it
  duplicates syntax the extractor owns, and each language it misses falls back
  silently.
- The renderer rebuilding the signature from the normalized facts: it would show
  our model instead of the declaration as written.
- A separate list of signature pieces in `data`: it splits one item's facts from
  its text and links them by index.
- One rendered string per signature with each parameter's text inside it: the
  renderer would have to find each parameter again.
- Character offsets into `data.signature`: they drift silently from the text.
- Receivers and markers as entries of `parameters`: those entries are the facts
  compatibility rules count and position.
