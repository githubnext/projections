---
id: '0006'
title: Browser-safe packages never import Node execution
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - browser
  - browser-safe
  - Node
  - "node:fs"
  - child_process
  - execution
  - authentication
  - auth
  - extractors
  - imports
  - boundaries
  - "check:boundaries"
  - portability
  - renderers
  - host
  - host-vscode
  - schemas
  - webview
  - Wasm
paths:
  - "packages/schemas/**"
  - "packages/renderers/**"
  - "packages/host/**"
  - "packages/machine/**"
  - tools/scripts/check-boundaries.mjs
links:
  - "CONTRIBUTING.md#invariants"
---

# Browser-safe packages never import Node execution

## Decision

Browser-safe packages (schemas, renderers, the host and host-vscode) never
import Node execution, authentication, extractors or host-specific UI
dependencies. `npm run check:boundaries` enforces it.

## Why

The same renderers and host run in the CLI's viewer, VS Code, the Copilot canvas
and the browser. A Node or host-specific import ties them to one surface.

## Implications

- Code that needs Node goes in an execution package (the CLI, extractors) and
  reaches the browser as data.

## Rejected alternatives

- Importing Node modules behind a runtime check: the browser bundle still
  carries them, and every host has to stub them.
