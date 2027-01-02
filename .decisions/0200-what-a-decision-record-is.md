---
id: '0200'
title: What a decision record is
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - decision record
  - ADR
  - architecture decision record
  - what is a decision
  - supersede
  - principle
  - invariant
  - rule
  - design document
  - record
paths:
  - '.decisions/**'
links:
  - '.decisions/README.md'
---

# What a decision record is

## Decision

A decision record states, in one or two sentences, a choice about the project
that contributors could reasonably make differently and that shapes how they
design a change. It isn't a design, a plan or a procedure (those live in the
docs and pull requests), and it's superseded only when the project's thinking
changes, not when its mechanics do.

## Why

Records settle, before a pull request, the questions contributors would
otherwise argue over. A record that holds a design or a procedure goes stale
with the mechanics, and sets a precedent for more of the same.

## Implications

- Designs go in [docs/design](../docs/design/), how-tos in the guides and
  one-time moves in the pull request.
- `tools check` holds every record to two sentences of Decision and about 200
  words in all.
