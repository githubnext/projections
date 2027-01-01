---
id: '0206'
title: 'Unsure is unknown, never a guess'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - unknown
  - guess
  - fail
  - no change
  - silent
  - fidelity
  - public API
  - editions
  - unrecorded
  - 'tool''s reading'
  - reimplement
  - parser
paths: []
links:
  - docs/design/public-api-fidelity.md
  - docs/contracts/facts.md
---

# Unsure is unknown, never a guess

## Decision

When Projections can't be sure of something, it reports `unknown` or fails; it
never gives an answer, or "no change", that it can't vouch for.

## Why

A confident wrong answer reads as a change the project never made, or hides one
it did. Reproducing a tool's logic, or modeling a language's surface by hand,
always leaves gaps, so extractors ask the tool and say when they can't tell.

## Implications

- An extractor takes a tool's reading of its own files from that tool, at the
  version the project uses.
- A fact only one side recorded is compared only where both know it
  ([facts](../docs/contracts/facts.md)).
