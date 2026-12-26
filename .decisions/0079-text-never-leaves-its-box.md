---
id: '0079'
title: 'Text the kit draws never leaves its box, at any width'
status: proposed
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - containment
  - contained
  - overflow
  - overflows
  - overflowing
  - spill
  - spills
  - escape
  - escapes
  - text outside the card
  - min-width
  - min-width auto
  - overflow-wrap
  - overflow-wrap anywhere
  - break-word
  - narrow width
  - narrow card
  - last resort
paths:
  - packages/renderers/kit/styles/**
  - packages/renderers/kit/browser/**
links:
  - docs/design/proposals/text-kinds.md
  - https://github.com/githubnext/projections/pull/1741
---

# Text the kit draws never leaves its box, at any width

## Decision

No text the kit draws runs past the box that holds it (its card, chip, pill,
list or cell), at any width, in HTML or SVG. Where nothing else fits, a word
breaks anywhere inside, as the last resort of every text kind (0078): it is
never left to spill, and never clipped where clipping would hide part of a
changed value. A kit browser test sweeps widths from 60 to 400 pixels over every
part that draws text and fails on any text outside its part.

## Why

In [#1741](https://github.com/githubnext/projections/pull/1741)'s review,
`mobile` ran out of a 140 px card: a word shorter than the kit's cut length is
drawn whole, and a flex or grid item's automatic minimum width (its longest
word) can hold its box wider than the space it has. A layout that is right at
the widths we tried can still spill at the next one, and text outside its box
overlaps its neighbours and reads as broken. Only a guarantee tested across
widths holds.

## Implications

- Data text breaks anywhere as its last resort (`overflow-wrap: anywhere`, so a
  long word no longer sets a flex or grid item's minimum width), and so do a
  key-value list's labels.
- The kit's remaining escapes below 90 px (a `ValueChange` arrow's stem, a
  joined separator run such as `://`, `ProseDiff` text) are fixed in the same
  change as the test.
- An unchanged chip may still cut a word with an ellipsis (a density cut); a
  changed value is never cut.

## Rejected alternatives

- Clipping each box (`overflow: hidden`): contained, but it silently hides text,
  including what changed.
- Fixing each overflow as review finds it: each fix holds at the widths someone
  tried; the sweep is what makes it a guarantee.
