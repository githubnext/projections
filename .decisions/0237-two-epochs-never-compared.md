---
id: '0237'
title: Two epochs of an extractor are never compared
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - epoch
  - epochs
  - incommensurate
  - not compared
  - extractor version
  - breaking extractor change
  - reextract
  - re-extract
  - extract again
  - reading change
  - producer
  - fluency
paths:
  - 'packages/engine/src/epochs.rs'
  - 'packages/engine/src/pairing.rs'
links:
  - https://github.com/githubnext/projections/pull/2099
  - https://github.com/githubnext/projections/pull/1822
---

# Two epochs of an extractor are never compared

## Decision

Each extraction records its extractor's epoch, an integer the extractor raises
when it starts reading code too differently for its old and new output to be
compared. Projections never compares two extractions from different epochs: it
reports them incommensurate and names the side to extract again.

## Why

A diff across such a change shows changes that aren't in the code and misses
ones that are: declaration-first `typescript-public-api` (#1822) compared 9 of
188 unchanged inputs as breaking and missed 7 real losses in 33 paired changes.
A notice can't say which changes to discount
([0206](0206-unknown-rather-than-a-guess.md)).

## Implications

- Raising an epoch is a breaking change, recorded in the changelog. A new fact
  never raises it: fluency covers that.
- Epochs only increase, so the side with the lower one is extracted again.

## Rejected alternatives

- Comparing with a notice: it shows a confident wrong diff.
- Package semver: a version describes a package's API, not how it reads code.
