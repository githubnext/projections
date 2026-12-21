---
id: '0046'
title: A built-in renderer's layout comes from the extraction's meaning, never from placement
status: accepted
date: 2026-12-20
kind: decision
supersedes: []
superseded_by: []
keywords:
  - layout
  - auto layout
  - automatic layout
  - deterministic layout
  - positions
  - position
  - positioning
  - pin
  - pinned
  - pinning
  - pinned positions
  - coordinates
  - x y
  - manual layout
  - hand-arranged
  - hand arranged
  - drag
  - drag to arrange
  - saved layout
  - stored positions
  - placement
  - place
  - arrange
  - arrangement
  - custom layers
  - layers
  - ERD
  - entity relationship diagram
  - database diagram
  - tables
  - cards
  - groups
  - grouping
  - group by
  - boundaries
  - containment
  - contains
  - namespaces
  - namespace
  - database schema
  - modules
  - renderer options
  - before/after animation
  - comparison animation
  - diff animation
paths:
  - "packages/renderers/**"
  - packages/schemas/src/typebox/definition.ts
  - packages/schemas/src/typebox/renderer.ts
  - docs/builtins/renderers/database.md
  - docs/builtins/renderers/graph.md
  - docs/builtins/renderers/dependency-injection.md
links:
  - docs/builtins/renderers/database.md#limitations
  - docs/builtins/renderers/graph.md#limitations
  - docs/builtins/renderers/dependency-injection.md
  - "https://github.com/githubnext/projections/issues/1529"
---

# A built-in renderer's layout comes from the extraction's meaning, never from placement

## Decision

A built-in renderer lays items out as a deterministic function of the extraction
(its items, their relationships and their data, such as containment, kinds and
namespaces) and the renderer's declared options. Definitions don't carry
coordinates, pinned positions or per-item placement, and built-in renderers
don't read them. To arrange items differently, a team expresses it as meaning in
the extraction (for example, a group that `contains` items, or a table's
`data.namespace`, added by an extractor stage) or writes its own renderer.

## Why

- Stored positions go stale as the code changes, and every new item needs a rule
  anyway.
- A comparison lays out both revisions by the same rules, so the before/after
  animation can move items between two layouts it understands. Placement that
  holds in one revision and not the other would fight it.
- Meaning in the extraction serves every renderer, host and agent, while a
  position serves one drawing.

## Implications

- The "can't pin cards or tables" limitations in the
  [graph](../docs/builtins/renderers/graph.md#limitations) and
  [database](../docs/builtins/renderers/database.md#limitations) docs become
  this rule and link to it.
- Grouping arrives as data: the graph renderer's containment boundaries today,
  and database namespaces next
  ([#1529](https://github.com/githubnext/projections/issues/1529)).
- Renderer options may change what's drawn, and so the layout (hiding
  relationships, for example), but never place an item.
- Custom renderers aren't bound by this; it covers the built-ins.
