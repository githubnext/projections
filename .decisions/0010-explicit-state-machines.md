---
id: '0010'
title: Lifecycles are explicit state machines
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - state machine
  - state machines
  - machine
  - lifecycle
  - lifecycles
  - states
  - timer
  - timers
  - poll
  - polling
  - useEffect
  - boolean refs
  - flags
  - async result
  - explore test
  - "check:machines"
  - implicit state
paths:
  - "packages/machine/**"
  - "packages/host/**"
  - "packages/integrations/**"
  - tools/scripts/check-machines.mjs
links:
  - "CONTRIBUTING.md#invariants"
  - docs/guides/state-machines.md
---

# Lifecycles are explicit state machines

## Decision

Lifecycles in the hosts and integrations (anything with more than two states, a
timer, a poll or a result that comes back later) are explicit state machines
built with `packages/machine`, each backed by an `explore` test.

## Why

Boolean refs, effect timers and setters called from callbacks hide impossible
states and races that an explicit machine and its exploration find.

## Implications

- `npm run check:machines` stops implicit lifecycles from growing past their
  recorded baseline.
- Every machine gets an `explore` test.
