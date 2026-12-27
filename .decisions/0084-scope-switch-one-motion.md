---
id: '0084'
title: A switch between All and Changes is one coherent motion
status: accepted
date: 2026-12-26
kind: principle
supersedes: []
superseded_by: []
keywords:
  - scope switch
  - scope change
  - Changes scope
  - All scope
  - changes only
  - view change
  - glide
  - scope glide
  - transition
  - animation
  - motion
  - choreography
  - choreographed
  - choreograph
  - sequence
  - sequenced
  - phases
  - two-phase
  - staged motion
  - staging
  - stagger
  - staggering
  - snap
  - snaps
  - jump
  - jumps
  - one-frame
  - resize
  - density
  - compact
  - reflow
paths:
  - "packages/renderers/**"
  - .agents/skills/design-projection-animation/**
  - docs/guides/renderer-kit.md
  - docs/guides/renderer-kit-graphs.md
links:
  - "https://github.com/githubnext/projections/pull/1624"
  - .agents/skills/design-projection-animation/SKILL.md
---

# A switch between All and Changes is one coherent motion

## Decision

When a view switches between the All and Changes scopes, what moves, resizes,
arrives and leaves does so as one choreographed motion that reads as a single
change. It is never several distinct motions played one after another, such as a
glide that finishes before a separate resize or reflow begins.

Staggering inside that one motion is fine where it helps the change read: for
example, waiting for room to open between graph nodes before additions fade in,
so arrivals don't overlap what is already there. Parts may start, end and ease
differently. What matters is that the whole switch feels like one motion, not a
series of them.

A switch also never moves or resizes anything by a visibly non-contiguous jump
in a single frame. Where a size would change in one frame, keep it the same in
both scopes or change it within the one motion.

## Why

- A switch is one change of view. Separate motions in sequence read as several
  changes, take longer, and often move an item one way and then back.
- One-frame jumps break the viewer's sense of which item is which, which is what
  the motion is for.

## Implications

- Prefer layouts whose sizes don't depend on the scope. The API list, for
  example, takes its density and column widths from the whole list, so a switch
  resizes no row ([#1624](https://github.com/githubnext/projections/pull/1624)).
- A renderer that must change a size across a switch does it on the switch's own
  clock, within the one motion, not as a phase after it.
- Review a switch's motion by recording it at real speed and looking for both
  failure kinds: a one-frame jump, and a second motion that starts after the
  first has settled.

## Rejected alternatives

- Glide first, then a separate density morph (a prototype for #1624): it had no
  one-frame jumps, but it played two motions in sequence, roughly doubled the
  switch's length, and moved rows down and then back up.
