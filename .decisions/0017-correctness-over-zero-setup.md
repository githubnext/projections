---
id: '0017'
title: Correctness and ergonomic customization come before zero setup
status: accepted
date: 2026-12-18
kind: principle
supersedes: []
superseded_by: []
keywords:
  - priorities
  - principles
  - correctness
  - accurate
  - accuracy
  - customization
  - customisation
  - customize
  - configurability
  - ergonomics
  - ergonomic
  - zero setup
  - zero-setup
  - no setup
  - low setup
  - works out of the box
  - out-of-the-box
  - onboarding
  - language the team uses
paths: []
links:
  - "https://github.com/githubnext/projections/pull/1309"
---

# Correctness and ergonomic customization come before zero setup

## Decision

Correctness, then ergonomic customization in a language the team already uses,
rank far above working with no setup. Zero setup isn't a goal.

## Why

A reviewer trusts what a projection shows, so a subtly wrong one is worse than
none. Teams adopt Projections to see their own conventions, which needs
customization in code they can already write.

## Implications

- Prefer the design that is more correct and more customizable, even when it
  needs a dependency installed or a setting configured.
- Don't trade accuracy for an extractor that works without the project's
  toolchain.
