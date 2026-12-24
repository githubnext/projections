---
id: '0054'
title: An arrow whose two layouts pass a card on opposite sides fades rather than crossing it
status: proposed
date: 2026-12-21
kind: decision
supersedes: []
superseded_by: []
keywords:
  - fade
  - redraw
  - continuous motion
  - morph
  - opposite sides
  - crossing a card
  - known fades
  - known-fades.json
  - droppedEdges
  - passesRoundCard
  - graph transition
  - comparison animation
  - edge routing
  - arrows
paths:
  - packages/renderers/kit/src/graph-transition/**
  - packages/renderers/kit/browser/invariants/scrub.ts
  - packages/renderers/kit/browser/invariants/edges.ts
  - packages/renderers/kit/browser/invariants/known-fades.json
  - packages/renderers/harness/browser/fades.spec.ts
links:
  - https://github.com/githubnext/projections/pull/1421
---

# An arrow whose two layouts pass a card on opposite sides fades rather than crossing it

## Decision

A relationship drawn at both ends of an animation stays drawn in every frame
between, moving continuously from one route to the other. The one named
exception: where its two layouts route it past a card that both layouts draw,
but on opposite sides of that card, it fades out on its old route and in on its
new one. It never crosses the card.

The fades check (`droppedEdges`, run by the harness's `fades.spec.ts` and the
kit's `scrubSuite`) recognizes this case itself, from the routes and cards it
measures at progress 0 and 1 (`passesRoundCard`). Such an arrow is never listed
in `known-fades.json`, and an entry that the rule covers must come off the list.

## Why

The owner chose it (option D) when reviewing square runs (#1421), after seeing
the alternatives drawn for graph/module-graph-layered and the kit's wide fan-out
pair:

- A morph can't go round the card. With both ends outside it, any continuous
  path from one side to the other crosses it, so the arrow would sweep through
  the card for most of the move.
- A crossfade between the two routes draws both at once and makes a dense graph
  busy.
- Forcing both layouts to use the same side adds a crossing at rest and still
  fades.

## Implications

- `passesRoundCard` needs both routes to run past the card from beyond one end
  of it to beyond the other, on opposite sides. A route that only nears the card
  is not covered, and its fade fails the check as before.
- `known-fades.json` still only shrinks.

## Rejected alternatives

- Morphing through the card (option C): the arrow sweeps across the card for
  most of the move.
- A crossfade redraw (option B): both routes are drawn at once, which makes a
  dense graph busy.
- Routing both layouts on one side (option A): it adds a crossing at rest and
  still fades.
