---
id: '0209'
title: Built-ins are made of public parts
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - built-in
  - public parts
  - stage
  - pipeline
  - compose
  - composition
  - fork
  - public SDK
  - first-party
  - library
  - upstream
  - combine extractions
paths:
  - 'packages/extractors/**'
  - 'packages/renderers/**'
  - '.built-ins/**'
links:
  - docs/design/built-ins-from-public-parts.md
  - docs/design/extractor-stages.md
---

# Built-ins are made of public parts

## Decision

Every extractor and renderer, built-ins included, is a composition of public,
typed parts from the same SDKs anyone uses, so a team adapts a built-in by
adding or replacing a stage, never by forking it. Extractions combine only
within one extractor, by composing stages; no extractor reads another's output.

## Why

If built-ins needed private access, so would everyone else's, and the SDKs would
stay too weak to build real ones. An extraction that depended on another's
output couldn't be cached, compared or trusted on its own.

## Implications

- A built-in that needs a function its SDK lacks adds it to that SDK's public
  API.
