---
id: '0007'
title: Nothing depends on a design system
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - design system
  - component library
  - UI library
  - UI kit
  - styling
  - styles
  - theme
  - theming
  - tokens
  - CSS
  - components
  - look and feel
  - renderers
  - host
  - kit
  - "check:boundaries"
paths:
  - "packages/renderers/**"
  - "packages/host/**"
  - tools/scripts/check-boundaries.mjs
links:
  - "CONTRIBUTING.md#invariants"
  - docs/guides/renderer-kit.md
---

# Nothing depends on a design system

## Decision

No workspace depends on a third-party design system. Renderers and the host
style themselves with the kit's own components and tokens, and each host themes
them through those tokens. `npm run check:boundaries` enforces it.

## Why

Projections draws inside other products (an editor, a canvas, a web page), each
with its own look. A design system would impose one product's look on every
surface, and its dependencies on every host.

## Implications

- A component a renderer needs goes in the kit, styled with its tokens.
- A host matches its product's look by setting the tokens, not by swapping
  components.

## Rejected alternatives

- Building renderers on a design system's components: it ties every surface to
  that system's look and forces its dependencies on every host.
