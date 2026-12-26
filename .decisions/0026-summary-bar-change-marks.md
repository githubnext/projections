---
id: '0026'
title: Summary-bar change marks are pixel-snapped glyphs
status: superseded
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: ['0044']
keywords:
  - summary bar
  - change marks
  - glyphs
  - plus
  - minus
  - tilde
  - + − ~
  - pixel snapping
  - pixel-snapped
  - crisp
  - blurry
  - antialiasing
  - symmetric tilde
  - icons
paths:
  - packages/renderers/sdk/icons.css
  - packages/renderers/sdk/src/change-mark.ts
  - packages/host/core/src/ui/summary-bar.tsx
  - packages/host/vscode-ui/src/summary-bar.tsx
links:
  - "https://github.com/githubnext/projections/pull/1331"
---

# Summary-bar change marks are pixel-snapped glyphs

## Decision

The summary bar's change marks (+, − and ~) are drawn as glyphs snapped to whole
pixels, with a symmetric tilde.

## Why

Marks on fractional pixels blur at small sizes, and an uneven tilde looks like a
rendering fault.

## Implications

- New change marks follow the same drawing: whole pixels and symmetric shapes.
