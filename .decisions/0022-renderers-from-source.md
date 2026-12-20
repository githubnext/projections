---
id: '0022'
title: Renderers come from the team's own build, with no embedded bundler
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - renderer source
  - renderers from source
  - bundler
  - bundling
  - embedded bundler
  - esbuild
  - Vite
  - vite plugin
  - build
  - build command
  - output
  - built output
  - compile
  - custom renderer
  - renderer package
paths:
  - "packages/renderers/sdk/**"
  - "packages/cli/**"
  - docs/design/renderers-from-source.md
links:
  - "https://github.com/githubnext/projections/pull/1330"
  - "https://github.com/githubnext/projections/pull/1332"
  - docs/design/renderers-from-source.md
---

# Renderers come from the team's own build, with no embedded bundler

## Decision

Projections embeds no bundler. A renderer names its built `output`, or a `build`
with a `command` and its `output`, and the renderer SDK's Vite plugin builds it
with the team's own toolchain.

## Why

A renderer's build belongs to the team's toolchain, like the rest of its code.
An embedded bundler would be a second build system to keep in step with theirs,
and in CI the renderer is just another built output
([0002](0002-runs-last-in-ci.md)).

## Implications

- The CLI runs a renderer's `build.command` only with trust, and never installs
  anything for it.
- Renderer packages ship built output.

## Rejected alternatives

- Bundling a renderer's source inside the CLI: it makes the CLI a second build
  system that has to track every team's toolchain and configuration.
