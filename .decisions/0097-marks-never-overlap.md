---
id: '0097'
title: Marks never overlap other marks
status: proposed
date: 2026-12-27
kind: decision
supersedes: []
superseded_by: []
keywords:
  - overlap
  - overlaps
  - overlapping
  - collision
  - collide
  - occlude
  - occlusion
  - cover
  - covered
  - drawn over
  - on top
  - crossing
  - crosses
  - clutter
  - legibility
  - legible
  - fit
  - shrink to fit
  - shrink
  - left out
  - omit
  - mark
  - marks
  - icon
  - glyph
  - lone icon
  - label
  - text
  - dot
  - ring
  - outline
  - badge
  - halo
  - knockout
  - knocked out
  - semantic content
  - style
  - shared boundary
  - junction
  - renderer design
paths:
  - "packages/renderers/**"
  - packages/cli/templates/SKILL.md
  - docs/agents/create-projection.md
links:
  - .decisions/0025-change-hues-never-nest.md
  - .decisions/0050-junction-takes-majority-hue.md
  - docs/guides/renderer-kit-components.md
  - https://github.com/githubnext/projections/pull/1920
---

# Marks never overlap other marks

## Decision

A renderer never draws one mark over another. A mark is something drawn that
carries semantic content: an icon, a word or line of text, a dot, a ring or
outline, a badge. What is functionally a style isn't a mark, however it is
implemented. A mark that doesn't fit where it goes shrinks, moves or is left
out; it is never drawn across another mark. The one exception is text drawn
across a line on a knockout (a halo of the ground's color, a style): the
knockout parts the line under the text, so both read. What a mark left out would
have said stays in its item's accessible name and tooltip.

## Why

A mark drawn over another hides part of both, so a reader can't tell what either
says, and its color is judged against whatever it happens to cross rather than
the surface it was designed for. Fitting each mark to the room it has, or
dropping it, keeps everything drawn whole and legible, and keeps contrast a
property of the renderer's design rather than of where an item lands.

## Implications

- What a mark sits on isn't a mark it overlaps: text on a card's surface, or an
  icon on a circle's fill, is placed on its ground. The same icon crossing the
  circle's ring, or a name running into a neighboring item, overlaps.
- A boundary two items share is one line, not two marks: the kit draws one line
  between adjacent rows, cards and panels, and a change region's edge over a
  neighbor's rule
  ([renderer kit components](../docs/guides/renderer-kit-components.md)), with
  the hue at a junction settled by 0050. That compositing draws one line where
  two would meet, so this rule doesn't forbid it.
- A mark sized to its room has a floor. For an icon it is the kit's smallest
  icon size; below it, the mark is left out rather than drawn smaller. File
  packing's icon alone shrinks to fit inside its change ring, down to that size,
  and is left out below it
  ([#1920](https://github.com/githubnext/projections/pull/1920)).
- A built-in measures where its marks fall in a browser test, at several widths,
  rather than trusting its layout arithmetic: a mark's drawn box, or its ink,
  against what it must stay clear of.
- A text knockout or halo (`HaloText`) is a style, not a mark: it carries no
  content of its own, only keeps the text legible where it is drawn. Text drawn
  with a knockout across a line is the exception the Decision allows, so file
  packing's folder names along their outlines, its folders' status at their
  ring's foot, and the kit's boundary headings over the relationships they cross
  conform. A knockout doesn't excuse any other collision: an icon across a ring,
  or text across other text, an icon or a dot, still overlaps.
- Change hues never stack (0025) still holds; this rule is about any two marks,
  whatever their colors.

## Rejected alternatives

- A halo or knockout wherever marks meet, beyond text across a line: over an
  icon, a dot or other text it hides content rather than a stretch of line, and
  crowds the two together; it patches an overlap rather than fitting the mark.
- Shrinking a mark without a floor: below a legible size it says less than
  leaving it out and keeping its words in the accessible name.
- Leaving overlaps to each renderer's judgment: a rule each renderer keeps by
  itself drifts, as change status did before the kit held it to one icon and one
  string (0076).
