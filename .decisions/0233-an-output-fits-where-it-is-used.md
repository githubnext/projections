---
id: '0233'
title: An output fits where it is used
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - context
  - fit in
  - reproducible
  - reproduce
  - identical
  - deterministic
  - fonts
  - font
  - typeface
  - typography
  - Projector Sans
  - Projector Mono
  - embedded fonts
  - bundled fonts
  - woff2
  - system fonts
  - OS fonts
  - font stack
  - pull request artifact
  - PR artifact
  - PR page
  - embedded_html
  - export
  - snapshot
  - asset
  - page size
paths:
  - 'packages/cli/src/html_export.rs'
  - 'packages/cli/src/html_export/**'
  - 'packages/host/inspector/src/fonts.ts'
  - 'packages/host/inspector/src/export/**'
links:
  - 'https://github.com/githubnext/projections/pull/2255'
---

# An output fits where it is used

## Decision

An output made to be viewed in one context is optimized to fit that context,
even where that makes it differ from one machine to the next. An output made to
be reproduced or reused elsewhere is optimized to be identical on every machine.

## Why

What makes an output good depends on where it ends up. A view read inside
another product should feel like part of that product. An asset that feeds
documentation or other artifacts must not change because a machine or runner
changed.

## Implications

A pull request artifact is read on GitHub and goes nowhere else, so it draws its
text in the viewer's system fonts and doesn't carry our embedded fonts. Exported
images, documents, snapshots and anything CI produces as an asset keep our
embedded fonts. Layout in a context-fitted output must still hold in the fonts
that context provides.
