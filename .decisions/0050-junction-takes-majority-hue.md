---
id: '0050'
title: Where three lines meet, the hue two of them share takes the junction
status: accepted
date: 2026-12-21
kind: decision
supersedes: []
superseded_by: []
keywords:
  - junction
  - junction pixel
  - corner pixel
  - intersection
  - T junction
  - three lines
  - border
  - borders
  - edge
  - edges
  - line
  - lines
  - change run
  - pk-region-run
  - data-run-under
  - four-way
  - crossing
  - text diff
  - change colors
  - change colours
  - renderer design
paths:
  - "packages/renderers/**"
  - packages/cli/templates/SKILL.md
  - docs/agents/create-projection.md
links:
  - "docs/agents/create-projection.md#visual-craft"
  - "docs/guides/renderer-kit-components.md#one-line-per-boundary"
---

# Where three lines meet, the hue two of them share takes the junction

## Decision

Where three lines meet and two of them share a hue, that hue paints the junction
(corner) pixel, and the third line stops short of it. Where two changed rows of
different hues meet, the row that draws the line between them owns two of the
three lines (that line and its own side), so its hue takes both ends of the
line.

## Why

A junction painted in the odd line's hue reads as that line running on past the
corner, into a boundary that isn't its own: a green side poking up through an
amber line says the green row reaches into the amber one.

## Implications

- The kit's change runs (`pk-region-run`) do this. A later run's top edge paints
  over the earlier run's side. A run under another run's bottom edge (where
  every changed row draws its own bottom edge, as the database renderer's rows
  do) is marked `data-run-under`, so its sides start under that line rather than
  through it.
- Where a change hue meets a neutral line, the change hue owns the line already
  (one line per boundary), so it takes the junction too.
- Where four lines meet, the same holds: a hue that two of them share takes the
  crossing when no other hue has two. Text diff's changed After line owns the
  line between its columns, so its top and bottom edges cross that line, over
  the Before column's side (`--pk-layer-change-crossing`).
- When every line at a junction differs, or two pairs tie at a crossing, nothing
  decides: the line drawn last takes it.
