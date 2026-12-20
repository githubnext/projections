---
id: '0045'
title: Extractions combine only within one extractor
status: accepted
date: 2026-12-20
kind: invariant
supersedes:
  - '0028'
superseded_by: []
keywords:
  - self-contained
  - independent extractors
  - cross-extractor
  - cross extractor
  - references between extractors
  - reference another extractor
  - joins
  - join
  - link
  - linking
  - combine
  - combining extractions
  - merge
  - merging
  - union
  - dependency between extractors
  - dependencies between extractors
  - extractor dependencies
  - extractors depend on each other
  - chaining extractors
  - chain
  - shared IDs
  - shared identifiers
  - foreign keys
  - upstream
  - extractor.upstream
  - request.upstream
  - upstream extractions
  - downstream
  - downstream extractor
  - composition
  - compose
  - composing stages
  - stages
  - pipeline
  - enrich
  - enrichment
  - facts
  - extensions
  - cross-language
  - cross language
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - "packages/cli/src/runtime/**"
  - "packages/schemas/src/typebox/**"
  - "docs/design/proposals/**"
  - docs/design/extractor-composition.md
  - docs/contracts/extractors.md
links:
  - docs/design/extractor-composition.md
  - docs/guides/write-an-extractor.md#7-add-your-own-stages-on-top
  - docs/contracts/extractors.md
  - "https://github.com/githubnext/projections/issues/1494"
---

# Extractions combine only within one extractor

## Decision

One extractor's output never refers to another extractor's output. Extractions
combine only within one extractor, by composing stages from one or more
libraries. No extractor runs downstream of another, receives another's
extraction or reads another's output.

## Why

Since extractors became pipelines of public stages
([0019](0019-extractors-are-stage-pipelines.md)) and built-ins became
compositions of public parts ([0021](0021-built-ins-from-public-parts.md)), a
team builds on a built-in by composing its stages, before its items are drawn.
That covers what `extractor.upstream` was for, adding facts to a built-in's
items and joining extractions, and more: a stage can change what the built-in
reaches, not only decorate what it found. Keeping `extractor.upstream` as well
would have left two ways to do one thing, and its runner machinery (nested runs,
their freshness, prepare steps and cache keys, and a request limit over a
hundred times larger in every SDK) for a feature nothing used. However many
libraries its stages come from, the result is one extractor producing one
extraction, which can be cached, compared and trusted on its own.
[Extractor composition](../docs/design/extractor-composition.md) records the
removed feature and why.

## Implications

- An extractor never assumes another ran, and its items never refer to items in
  another extraction.
- To add facts to a built-in's items, write an extractor that takes the built-in
  library's default pipeline and puts stages of its own before, after or in
  place of its stages.
- To combine or link extractions (joins, shared IDs, a union), compose the
  libraries' stages in one extractor. It chooses the ID convention and the rule
  for overlapping items.
- A definition that still declares `extractor.upstream` fails to load, saying
  what replaced it. Removing it from the v0 schemas is a pre-1.0 breaking change
  with no deprecation window ([0030](0030-bundled-extractors.md)).
- Stages compose only within one language, so this rule doesn't yet let a team
  combine libraries written in different languages, and some built-ins don't
  follow the stage rules yet
  ([#1494](https://github.com/githubnext/projections/issues/1494)). Bringing
  back a way to combine across languages, `extractor.upstream` or something like
  it, needs a record that supersedes this one.

## Rejected alternatives

- Keeping `extractor.upstream` beside stage composition: two ways to build on a
  built-in, one of which can only decorate finished items, and runner machinery
  in every SDK and the CLI that nothing used.
- Implicit references or joins between extractions, resolved by the runner, a
  renderer or a shared facts layer: an extraction would silently depend on
  another, so it couldn't be cached, compared or trusted on its own.
