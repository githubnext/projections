---
id: '0236'
title: Text is measured in the font that draws it
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - 'text width'
  - 'measure text'
  - 'measureText'
  - 'font'
  - 'fonts'
  - 'glyph advance'
  - 'advance width'
  - 'kerning'
  - 'character count'
  - 'cardTextWidth'
  - 'cutText'
  - 'Projector Sans'
  - 'Projector Mono'
  - 'system fonts'
  - 'fallback font'
  - 'font loading'
  - 'relayout'
  - 'lay out again'
paths:
  - 'packages/renderers/kit/src/card-text.ts'
  - 'packages/renderers/kit/src/label-runs.ts'
  - 'packages/renderers/kit/src/constants.ts'
links:
  - 'docs/design/proposals/text-kinds.md'
  - 'https://github.com/githubnext/projections/pull/1868'
---

# Text is measured in the font that draws it

## Decision

Text is measured in the font that draws it, once that font is available; until
then it takes the bundled faces' widths, and the picture is laid out again when
the real font arrives.

## Why

Counting characters times one average width leaves narrow labels slack and runs
wide ones into what follows them. And the bundled faces aren't always what draws
the text: a pull request page draws in the viewer's system fonts (0233), and
characters the faces lack fall back to another font.

## Implications

The bundled faces' widths come from a table generated from the fonts, so an
export, which draws in them, lays out the same on every machine for the
characters those faces hold.
