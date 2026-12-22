---
id: '0047'
title: A route's small sideways shift is a brief S, not two quarter turns
status: accepted
date: 2026-12-20
kind: decision
supersedes: []
superseded_by: []
keywords:
  - brief S
  - briefSpline
  - briefShape
  - small shift
  - sideways shift
  - jog
  - slant
  - diagonal
  - S-bend
  - quarter turns
  - square runs
  - standard turns
  - straight lines
  - orthogonal routes
  - orthogonalSpline
  - routeRadius
  - link-shape
  - edge routing
  - arrows
paths:
  - packages/renderers/kit/src/routes/**
  - packages/renderers/testing/src/checks/catalog.ts
  - packages/renderers/testing/src/checks/frame/route-shapes.ts
  - packages/renderers/testing/src/measure/route-shape.ts
  - packages/renderers/testing/src/measure/route-shape/**
  - docs/guides/renderer-kit-graphs.md
links:
  - https://github.com/githubnext/projections/pull/1421
  - docs/guides/renderer-kit-graphs.md
---

# A route's small sideways shift is a brief S, not two quarter turns

## Decision

Routes are straight runs and standard turns: horizontal and vertical runs joined
by quarter turns of `routeRadius`. The one named exception is a sideways shift
under two full turns (`2 × routeRadius`): it is drawn as a brief S
(`briefSpline`), two matching bends of one radius joined by a short slant of at
most 10 units, no longer than two turns along the route. Don't "fix" it into two
quarter turns.

## Why

The owner chose the brief S when reviewing square runs (#1421). Two quarter
turns can't make a shift smaller than two radii at the standard radius: they
would have to shrink into a tight, pinched step of non-standard turns. The brief
S keeps its bends smooth and its length set by the shift alone, so it stays
brief in a tall gap instead of swooping across it.

## Implications

- `orthogonalSpline` draws a shift under two radii with `briefSpline`;
  `isBriefShift` decides which. So does `squareSpline`, which draws every frame
  of a moving route: a jog widens and narrows as one brief S, matching the route
  at rest at both ends of the move.
- `link-shape` passes a brief S and fails a diagonal run, a swoop (a small shift
  stretched longer) and a turn of any other radius. Its rule text names the
  brief S as the exception.
- A slant in a route is a defect unless it is a brief S's.

## Rejected alternatives

- Two quarter turns for every shift, however small: below two radii the turns
  shrink under `routeRadius`, which reads as a pinched step rather than a turn.
