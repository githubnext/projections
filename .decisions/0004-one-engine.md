---
id: '0004'
title: One Rust Engine serves native and Wasm hosts
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - engine
  - Rust
  - Wasm
  - WebAssembly
  - wasm-bindgen
  - native
  - semantics
  - semantic
  - validation
  - matching
  - hashing
  - fallback
  - JavaScript fallback
  - JS fallback
  - TypeScript reimplementation
  - port
  - duplicate logic
  - single implementation
paths:
  - "packages/engine/**"
links:
  - "CONTRIBUTING.md#invariants"
---

# One Rust Engine serves native and Wasm hosts

## Decision

One Rust semantic implementation, the Engine, serves both native and Wasm hosts.
Never add a JavaScript semantic fallback.

## Why

Two implementations of the same semantics drift, and a comparison that differs
between the CLI and a browser host is wrong in one of them.

## Implications

- Validation, matching and hashing live in the Engine. Hosts call it through the
  native binary or the Wasm build.
- A host that can't load the Engine fails rather than approximating it in
  JavaScript.
