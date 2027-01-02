---
id: '0223'
title: No third-party design system
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - design system
  - Primer
  - component library
  - styling
  - tokens
  - theme
  - kit
  - CSS framework
paths: []
links: []
---

# No third-party design system

## Decision

No package depends on a third-party design system: renderers and hosts style
themselves with the kit's own components and tokens, which each host themes.

## Why

Projections draws inside other products, each with its own look. A design system
would impose one product's look on every surface, and its dependencies on every
host.

## Implications

- `npm run check:boundaries` enforces it.
