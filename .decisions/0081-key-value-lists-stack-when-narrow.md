---
id: '0081'
title: 'A key-value list stacks each value under its key where it is narrow, whatever the values are'
status: proposed
date: 2026-12-26
kind: decision
supersedes: []
superseded_by: []
keywords:
  - key-value
  - key value
  - key/value
  - Facts
  - Fact
  - Fields
  - Field
  - stack
  - stacked
  - stacking
  - side by side
  - two columns
  - narrow
  - narrow card
  - label column
  - value column
paths:
  - packages/renderers/kit/src/react/facts.tsx
  - packages/renderers/kit/src/react/fields.tsx
  - packages/renderers/kit/styles/facts.css
  - packages/renderers/kit/styles/layout.css
links:
  - docs/design/proposals/text-kinds.md
  - https://github.com/githubnext/projections/pull/1741
---

# A key-value list stacks each value under its key where it is narrow, whatever the values are

## Decision

Every key-value list the kit draws (`Facts` as well as `Fields`) sets keys and
values side by side only while its longest key fits on one line in half the
list's width and leaves its values a column at least 12 characters wide.
Otherwise the whole list stacks: each key on its own line, its value under it.
The rule reads the list's width, its keys and its values' font, never a value,
so a list doesn't change layout between the two sides of a comparison.

## Why

`Fields` already stacks this way. `Facts` never did, so in
[#1741](https://github.com/githubnext/projections/pull/1741)'s 140 px card a
regular expression wrapped character by character in a sliver beside `pattern`.
A value that wraps beside its key in a narrow column is hard to read whatever it
is, so the rule belongs to the list, not to one kind of value.

## Implications

- `Facts` measures as `Fields` does (one shared hook), and its stacked values
  start under their keys; `Fields` keeps indenting its values under code names.
- No renderer change is needed: every `Facts` gets it.

## Rejected alternatives

- A fixed breakpoint (a container query at one width): a list of short keys
  stacks too early and one of long keys too late.
- Stacking a row only when its own value wraps: rows of one list would differ,
  and the layout would change as a value changes over a comparison.
