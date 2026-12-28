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
  - content
  - pill
  - edge label
  - label over a line
  - at rest
  - animation
  - in transit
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
  - packages/renderers/kit/src/react/graph-canvas/edge-labels.tsx
  - packages/renderers/kit/src/react/halo-text.tsx
  - .decisions/0050-junction-takes-majority-hue.md
  - docs/guides/renderer-kit-components.md
  - https://github.com/githubnext/projections/pull/1920
---

# Marks never overlap other marks

## Decision

A renderer never draws one mark over another. A mark is something drawn that
carries content: text, an icon, a dot, a badge, or a line (an edge, a ring or
outline, a rule). The one crossing allowed is a label over a line, and only when
the line is parted under it, by a halo or a pill in the ground's color, so the
line visibly stops and resumes and the label reads whole: an edge's label on its
edge, a folder's name along its outline, a boundary's heading over the arrows it
crosses. Nothing else crosses: text, icons, dots and badges never overlap one
another, and an icon or dot never crosses a line. A mark that doesn't fit where
it goes shrinks, moves or is left out, and what it would have said stays in its
item's accessible name and tooltip.

This governs a drawing at rest: each endpoint of a comparison and any held
state. It makes no claim about the frames in transit during an animation.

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
- A halo or pill that parts a line under a label is a style, not a mark: it
  carries no content of its own, only stops the line so the label reads whole.
  The kit's `HaloText` draws such a halo, and its edge labels sit on pills
  (`graph-canvas/edge-labels.tsx`). Edge labels on their edges, file packing's
  folder names along their outlines, and the kit's boundary headings over the
  arrows they cross conform. A halo or pill excuses nothing else: an icon or dot
  across a line, or any mark across text, an icon, a dot or a badge, still
  overlaps.
- Change hues never stack (0025) still holds; this rule is about any two marks,
  whatever their colors.

## Rejected alternatives

- A halo or knockout wherever marks meet, beyond a label over a line: over an
  icon, a dot or other text it hides content rather than a stretch of line, and
  crowds the two together; it patches an overlap rather than fitting the mark.
- Shrinking a mark without a floor: below a legible size it says less than
  leaving it out and keeping its words in the accessible name.
- Leaving overlaps to each renderer's judgment: a rule each renderer keeps by
  itself drifts, as change status did before the kit held it to one icon and one
  string (0076).
