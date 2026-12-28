---
id: '0082'
title: 'SVG text is measured with the bundled fonts'' own glyph advances, never a character count'
status: accepted
date: 2026-12-27
kind: decision
supersedes: []
superseded_by: []
keywords:
  - text width
  - text measurement
  - measure text
  - measureText
  - glyph advance
  - advance width
  - advances
  - kerning
  - character count
  - cardTextWidth
  - cutText
  - labelRoom
  - monoAdvance
  - proseAdvance
  - labelAdvance
  - Projector Sans
  - Projector Mono
  - fontkit
  - compact card
  - expander gap
paths:
  - packages/renderers/kit/src/card-text.ts
  - packages/renderers/kit/src/label-runs.ts
  - packages/renderers/kit/src/constants.ts
  - packages/renderers/sdk/vendor/fonts/**
links:
  - docs/design/proposals/text-kinds.md
  - https://github.com/githubnext/projections/pull/1756
---

# SVG text is measured with the bundled fonts' own glyph advances, never a character count

## Decision

The kit measures SVG text with each glyph's advance and the kerning between
pairs, read from Projector Sans and Projector Mono at build time into a
generated table, at every weight the tokens define (400, 500, 600 and 700) and
with the OpenType features the kit's SVG text is drawn with (the fonts'
defaults, and tabular figures where its CSS sets `tabular-nums`). A width is the
same on every machine, in the browser, a worker and Node, before any font loads.
A theme that sets another font family keeps the table's widths; measuring its
own font is an opt-in.

## Why

Counted in characters, a width is the text's length times one advance per font
(6.6 units for sans), rounded up from an average. Sans glyphs differ in width,
so a label of narrow letters (`illicit little lists`) gets 60 px it doesn't use,
and one of wide letters (`MMMM WWWW`) runs 28 px into the expander after it
([#1756](https://github.com/githubnext/projections/pull/1756)'s compact cards).
Measuring in the browser (canvas `measureText`) would be exact for the font
drawn, but it depends on fonts having loaded, isn't available in Node tests or
every worker, and would make a picture's layout depend on when it was taken.

## Implications

- `cardTextWidth`, `labelRoom`, `cutText`, `proseLines`, `runAdvance` and their
  callers count width, not characters; the design lists every caller.
- A script generates the table from the vendored fonts, `tools fix` regenerates
  it and a check fails when it is out of date. `fontkit` is a build-time
  dependency only, never shipped (0006).
- The generator shapes with the same features the browser applies (`kern`,
  `liga`, `calt` and the rest the fonts keep, and `tnum`). A substitution that
  changes a width (Projector Sans's `fi`, `tt` and other ligatures) is in the
  table as a sequence with its ligature glyph's advance, which the measure
  applies before summing. A test compares the table's widths with full shaping
  over a corpus of labels, failing past half a pixel. SVG text the kit draws
  with a feature the table lacks fails a check.
- Kerning makes the sans table about 18 KB gzipped per weight. Mono needs no
  pairs.
- The renderer checks measure the text the browser drew, not the table, so a
  mismatch between the two (a theme font, a feature the table missed) is caught.
  HTML's measures don't reach SVG labels, so a check of drawn SVG text fails a
  label whose ink runs past its card or into a control on it (an expander, a
  badge).

## Rejected alternatives

- Canvas `measureText` at run time: exact for the drawn font, but not
  deterministic across font loading, and unavailable in Node.
- A better average per font: no single advance fits both `i` and `W`.
