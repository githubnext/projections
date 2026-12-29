---
id: '0114'
title: A moving card passes over others on top
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - overlap
  - overlaps
  - overlapping
  - cards overlap
  - on top
  - drawn over
  - drawn under
  - passes over
  - passes under
  - stacking
  - stacking order
  - paint order
  - z-order
  - raised
  - moving card
  - in transit
  - travel
  - travels
  - glide
  - slide
  - move
  - namespace move
  - at rest
  - held state
  - animation
  - comparison
  - scope switch
  - Changes
  - All
  - view change
  - measureFrame
  - scrubSuite
  - stackingFailures
  - fade in
  - fade out
paths:
  - 'packages/renderers/**'
  - packages/cli/templates/SKILL.md
  - docs/agents/create-projection.md
links:
  - .decisions/0097-marks-keep-clear.md
  - packages/renderers/kit/browser/invariants/frame.ts
  - packages/renderers/kit/browser/invariants/scrub.ts
  - packages/renderers/kit/browser/suite.ts
  - packages/renderers/kit/src/react/graph-canvas/laid-out-graph.tsx
---

# A moving card passes over others on top

## Decision

While an animation moves a card, in a comparison or a scope switch, the card may
pass over other cards if the card and its links are drawn above the cards it
crosses. Its links stay attached, and the stacking order stays fixed for the
whole move. At rest, cards never overlap: not at either end of a comparison, not
in any scope's layout, and not in any held state. A card that enters or leaves
still fades in where it lands or out where it is. Only a card present at both
ends travels.

## Why

Watching a card glide shows where it went. A table moving from one namespace to
another, or an unchanged card coming back when the view switches to All, reads
as one thing moving. Fading it out and back in reads as a removal and an
addition. If a moving card is drawn under the cards it crosses, it vanishes
partway, and its links look as if they belong to the cards on top. Drawn on top,
it reads as one card in transit.

## Implications

- The kit's per-frame check no longer fails on any two overlapping visible
  cards. It fails when cards overlap at rest, or when the card on top isn't the
  one moving.
- Scope switches are animations under this rule, and the same check runs on
  them.
- [0097](0097-marks-keep-clear.md) still governs marks at rest. This record
  covers cards in transit, which 0097 makes no claim about.
- Rows inside a card aren't cards. A row that changes order within its card
  still fades out and back in at its new place.

## Rejected alternatives

- Never overlapping in any motion, and fading anything that would cross: the
  move no longer reads as travel, so a namespace move looks like a removal plus
  an addition.
- Allowing overlap only on scope switches: that means two rules for one kind of
  motion.
- Leaving the moving card under the others: it disappears partway through the
  move, and its links seem to belong to other cards.
