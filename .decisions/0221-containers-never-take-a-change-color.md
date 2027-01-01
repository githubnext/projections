---
id: '0221'
title: A container never takes a change color
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - change color
  - change hue
  - hue
  - container
  - group
  - border
  - fill
  - nest
  - stack
  - badge
  - green
  - red
  - amber
paths:
  - 'packages/renderers/**'
links: []
---

# A container never takes a change color

## Decision

A container never takes a change color because of what it holds; only something
that itself changed shows a change.

## Why

Change hues drawn on one another stop reading as change and start reading as
noise.

## Implications

- An item's own status badge keeps its hue even when it holds changed values.
