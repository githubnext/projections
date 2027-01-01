---
id: '0222'
title: Words are chosen at the edge
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - i18n
  - internationalization
  - translation
  - localization
  - l10n
  - locale
  - catalog
  - message
  - MessageFormat
  - message ID
  - English
  - words
paths: []
links:
  - docs/guides/renderer-kit-words.md
  - docs/reference/renderer-messages.md
---

# Words are chosen at the edge

## Decision

Every producer of text a viewer reads emits structured messages with stable IDs,
and typed catalogs word them in the viewer's language only at the presentation
edge, falling back to English. Data is never translated, and no sentence is
assembled from fragments.

## Why

One view mixes words from the kit, a renderer, the definition, the Engine and an
SDK, some written by customers. Stable IDs let each owner's words be translated
or reworded without touching the others.
