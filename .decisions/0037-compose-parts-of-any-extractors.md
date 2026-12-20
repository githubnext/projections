---
id: '0037'
title: Within one extractor, a team may compose parts of any published extractors
status: accepted
date: 2026-12-19
kind: decision
supersedes: []
superseded_by: []
keywords:
  - compose
  - composing
  - composition
  - mix
  - mixing
  - mix and match
  - combine stages
  - combining stages
  - stages from several extractors
  - stages from other extractors
  - parts of other extractors
  - reuse
  - reusing stages
  - utilities
  - primitives
  - public parts
  - local extractor
  - custom extractor
  - depend on another extractor
  - dependency between extractors
  - extractors depend on each other
  - chaining extractors
  - chain
  - downstream
  - upstream
  - extractor.upstream
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - docs/design/proposals/extractor-sdks.md
  - docs/design/built-ins-from-public-parts.md
links:
  - "https://github.com/githubnext/projections/pull/1309"
  - docs/design/proposals/extractor-sdks.md
---

# Within one extractor, a team may compose parts of any published extractors

## Decision

Within one extractor, a team may compose any stages, utilities and primitives
from any published extractors, however it likes. Projections doesn't prevent it
and doesn't particularly encourage it. The rule that extractors don't depend on
each other ([0028](0028-extractors-are-self-contained.md)) is about one
extractor running another and feeding on its output, which this isn't.

## Why

An extractor's parts are public library code
([0019](0019-extractors-are-stage-pipelines.md),
[0021](0021-built-ins-from-public-parts.md)), and nothing could tell a mix of
them from code a team wrote itself, so a rule against mixing couldn't be
enforced. However many packages its parts come from, the result is one extractor
producing one extraction, which can be cached, compared and trusted on its own.
Whether a particular mix makes sense is the team's call.

## Implications

- Composing parts never needs `extractor.upstream`. That covers only extractions
  produced separately: the runner produces each upstream extraction, and a
  downstream extractor that declares them owns the merge
  ([0028](0028-extractors-are-self-contained.md)).
- An extractor never runs another extractor itself, or reads another extractor's
  output any other way.
- Each part is covered by its extractor's semantic version, and the team's
  lockfile pins every package a mix draws from
  ([0018](0018-integrations-as-extractors.md)).
- Guides and examples show a team customizing one extractor's pipeline; they
  needn't promote mixing.

## Rejected alternatives

- Composing stages from only one extractor: it couldn't be enforced, since the
  parts are ordinary library code, and it would block reusing a shared
  primitive.
- Treating a mix of parts as combining extractions, through
  `extractor.upstream`: a team would run whole extractors to reuse one stage,
  and the merge would happen after extraction rather than inside the pipeline.
