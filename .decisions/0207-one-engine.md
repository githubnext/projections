---
id: '0207'
title: One Engine holds the semantics
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - Engine
  - Rust
  - Wasm
  - WebAssembly
  - native
  - JavaScript fallback
  - semantics
  - validation
  - matching
  - hashing
  - comparison
paths:
  - 'packages/engine/**'
links: []
---

# One Engine holds the semantics

## Decision

One Rust implementation, the Engine, holds Projections' semantics for every
host, native and Wasm; there is never a second one, such as a JavaScript
fallback.

## Why

Two implementations of the same semantics drift, and a comparison that differs
between the CLI and a browser host is wrong in one of them.
