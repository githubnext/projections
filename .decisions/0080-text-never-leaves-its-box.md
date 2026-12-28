---
id: '0080'
title: 'Text the kit draws never leaves its box, at any width'
status: accepted
date: 2026-12-27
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
list or cell), at any width, in HTML or SVG. Where nothing else fits, text
either breaks anywhere inside, as the last resort of every text kind (0078), or,
where its kind or its place cuts it instead, is cut to fit with its whole text
in its title: a hash (which never breaks), an SVG title past its line limit and
a density cut. Nothing is left to spill, and a cut never hides what changed: a
changed hash, cut, keeps where its two sides differ (`cutChange`), so the two
never read the same. A kit browser test sweeps widths from 60 to 400 pixels over
every part that draws text and fails on any text outside its part.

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
- An unchanged chip may still cut a word with an ellipsis (a density cut). A
  changed value is never cut in HTML, except a hash, which keeps where its sides
  differ.
- The renderer checks' `text-breaks` measure reads each text's kind (0078): a
  break the kind allows passes (between any two graphemes of a pattern, at a
  hump inside a name's long segment), and a break the kind forbids passes only
  as the last resort, where the word is wider than its whole line, so an
  avoidable split still fails.

## Rejected alternatives

- Clipping each box (`overflow: hidden`): contained, but it silently hides text,
  including what changed.
- Fixing each overflow as review finds it: each fix holds at the widths someone
  tried; the sweep is what makes it a guarantee.
