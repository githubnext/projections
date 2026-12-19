---
id: '0025'
title: Containers never take a change color
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - change colors
  - change colours
  - change hues
  - accent
  - nested accent
  - no nested accents
  - stacking
  - green
  - red
  - amber
  - violet
  - added
  - removed
  - modified
  - status badge
  - badge
  - container
  - group
  - border
  - fill
  - tint
  - renderer design
  - pk-holds-changes
paths:
  - "packages/renderers/**"
  - packages/cli/templates/SKILL.md
  - docs/agents/create-projection.md
links:
  - "docs/agents/create-projection.md#visual-craft"
---

# Containers never take a change color

## Decision

A container (a border, fill or group around changed items) never takes a change
color because of what it holds. An item's own status badge (Added, Removed,
Modified) keeps its change color even when the item holds changed values. A
group gets a status only when it is itself an entity that changed.

## Why

Change hues drawn on one another stop reading as change and start reading as
noise. The rule is about containment: a badge sits beside the changed values,
not around them.

## Implications

- Change hues never stack: red and green inside a modified item sit on its
  neutral body, never on an amber fill.
- The kit does this when changed parts carry `data-change`; mark anything drawn
  over an item with `pk-holds-changes`.
