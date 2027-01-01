---
id: '0224'
title: Lifecycles are explicit state machines
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - state machine
  - lifecycle
  - machine
  - timer
  - poll
  - async
  - boolean flags
  - race
  - explore
paths:
  - 'packages/machine/**'
links:
  - docs/guides/state-machines.md
---

# Lifecycles are explicit state machines

## Decision

A lifecycle with more than two states, a timer, a poll or a result that comes
back later is an explicit state machine built with
`@githubnext/projections-machine`, never boolean flags and timers.

## Why

Boolean refs, effect timers and setters called from callbacks hide impossible
states and races that an explicit machine, and its `explore` test, find.

## Implications

- `npm run check:machines` stops implicit lifecycles from growing.
