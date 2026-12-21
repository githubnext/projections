---
id: '0047'
title: Extractors write a signature's pieces; the renderer never parses it
status: proposed
date: 2026-12-20
kind: decision
supersedes: []
superseded_by: []
keywords:
  - signature pieces
  - signaturePieces
  - signature parts
  - signature segments
  - parameter spans
  - parameter diff
  - parse signature
  - parsing signatures
  - signature parser
  - display string
  - api renderer
  - api/v0
  - separators
  - commas
  - receiver
  - self
  - markers
  - overloads
paths:
  - packages/schemas/src/api-contract.ts
  - packages/schemas/src/domains.ts
  - packages/engine/src/data_rules/api.rs
  - packages/engine/src/volatility/assess.rs
  - "packages/renderers/api/src/**"
  - "packages/extractors/*-public-api/**"
  - "packages/extractors/*-api/**"
  - docs/design/signature-pieces.md
links:
  - docs/design/signature-pieces.md
  - "https://github.com/githubnext/projections/pull/1360"
---

# Extractors write a signature's pieces; the renderer never parses it

## Decision

An `api/v0` extractor that knows where each parameter is written says so: it
writes `data.signaturePieces`, the signature as ordered pieces (code, parameters
linked to `contract.signatures`, receivers, markers, separators) whose texts
join to exactly `data.signature`. Renderers read the pieces and never split
`data.signature` into parameters; without pieces they diff it as text.

## Why

The extractor wrote each parameter's text and knows which contract parameter it
is. Recovering that from the joined string means re-implementing every
language's syntax (brackets, strings, lifetimes, receivers, markers, defaults
that hold commas) in the renderer, where each gap silently degrades the diff.
Syntax stays in the extractors ([0043](0043-public-api-fidelity.md)).

## Implications

- `signaturePieces` is optional and additive ([0012](0012-additive-schemas.md)),
  in `data`, not in `contract`: it is presentation, not a compatibility fact.
- The Engine ignores it when deciding whether a declaration changed, on one side
  or both; any real change shows in `signature` or `contract`. Readers are
  released before any built-in writes it.
- The Engine rejects pieces that don't join to `signature`, link to a parameter
  that doesn't exist, or leave one out.
- Each SDK an API extractor uses has a builder that writes the pieces and the
  signature together; each extractor fills them in its own library, as a public
  part a team can replace ([0021](0021-built-ins-from-public-parts.md)).
- The design note lists which extractors can fill it and in what order.

## Rejected alternatives

- The renderer locating parameters in the text with per-language rules: it
  duplicates syntax the extractor owns, and each language it misses falls back
  silently.
- The renderer rebuilding the signature from the contract's normalized
  parameters: it would show our model instead of the declaration as written.
- Pieces inside `contract.signatures`: a formatting change would become a
  contract change, classified `unknown`, and older Engines reject unknown
  contract fields.
- Character offsets into `data.signature` instead of pieces: they break silently
  whenever the text and the offsets drift apart, and still need the roles that
  pieces carry.
