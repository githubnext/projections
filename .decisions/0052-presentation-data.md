---
id: '0052'
title: Presentation data is never a change; the schema or the extraction that owns a field declares it
status: accepted
date: 2026-12-21
kind: decision
supersedes: []
superseded_by: []
keywords:
  - presentation
  - presentation data
  - display data
  - written
  - formatting
  - cosmetic
  - never a change
  - change detection
  - volatile
  - generated
  - basis
  - data rules
  - one-sided
  - printed
paths:
  - packages/schemas/src/domains.ts
  - packages/schemas/src/typebox/extraction.ts
  - packages/engine/src/volatility/**
  - packages/engine/src/data_rules.rs
  - packages/engine/src/comparison/integrity.rs
  - packages/renderers/sdk/src/**
  - docs/design/presentation-data.md
links:
  - docs/design/presentation-data.md
  - "https://github.com/githubnext/projections/pull/1360"
---

# Presentation data is never a change; the schema or the extraction that owns a field declares it

## Decision

A top-level `data` field is presentation when it only shows facts the item holds
elsewhere.

- A schema declares presentation for the fields it defines, with
  `presentation: true` on the data rule's field.
- An extraction declares it for whole fields it owns, in a top-level
  `presentation` list of `{field, kinds?, collection?}`.
- A field is presentation for a matched pair when it is for both versions, each
  marked by the schema or declared by its own extraction.

A difference in a presentation field on a matched item is never a change,
whether both sides have the value or only one does. It isn't listed in `varied`,
and it can't hide or make a change. An added or removed item is still a change.
Presentation is still validated, and it stays in the canonical form and digest.
Two runs at one revision must still agree on it.

## Why

Whether a field is presentation is part of what the field means, so whoever
defines the field says so, in the open, where schemas, extractors and renderers
can all read it.

- A list in Engine code can't be read and needs an Engine change for every new
  field.
- A declaration only in the extraction would make every extractor restate a
  schema fact. An extractor that forgot would turn reformatting into a change.

## Implications

- `api/v0`'s `written` (0049) is presentation through its data rule, with no
  list in Engine code.
- An extraction can't declare a field any rule of its schema defines, in any
  vocabulary. A declared field can't overlap a `volatile` path, a generated
  value's basis or a tolerance input, and neither can a field the schema marks.
  Because a pair's field must be presentation for both versions, these per-side
  checks keep every volatile rule off it.
- The rerun check never skips presentation.
- All five SDKs gain a `Presentation` type and the extraction's `presentation`
  field (0035 sign-off). The renderer SDK gains `presentationFields`, and the
  kit's generic data rows skip presentation.
- `contract.printed`'s one-sided skip is not presentation. A printed change on
  both sides stays an API change (0043).
- The new extraction field is read before any bundled extractor writes it, so
  older Engines never see it (0012).

## Rejected alternatives

- Extraction-only declarations, with SDK builders such as `Written` adding them:
  they restate schema facts, fail silently when an extractor omits them, and
  would make #1360 wait a release.
- A list in Engine code: no one else can read or extend it.
- Schema-only flags: extractors couldn't mark their own open data.
- Extraction pointers with `*` segments, combined from either side like
  `volatile`: one side, or one wildcard, could silence real changes.
- Treating presentation as volatile without tolerance: volatile values count as
  expected variation in `varied` and are excused in reruns, while presentation
  is reproducible and never reported.
