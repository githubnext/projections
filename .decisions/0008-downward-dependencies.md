---
id: '0008'
title: Workspaces depend strictly downward
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - layers
  - layering
  - dependency direction
  - dependencies
  - deps
  - imports
  - import
  - cycles
  - circular
  - workspace
  - workspaces
  - package.json
  - src path
  - deep import
  - reach into
  - layer table
  - workspace-dependencies
paths:
  - "packages/**/package.json"
  - ".github/projections/workspace-dependencies/**"
links:
  - "CONTRIBUTING.md#invariants"
  - .github/projections/workspace-dependencies/rules.yaml
---

# Workspaces depend strictly downward

## Decision

Workspaces depend strictly downward: schemas, Engine, renderer SDK, kit,
built-in renderers, hosts, Inspector, then the VS Code extension and CLI. A
workspace imports only first-party packages it declares, and never reaches into
another workspace's shipped `src/` by path.

## Why

A strict order keeps each layer usable on its own and stops cycles. Declared
imports keep what a package needs visible in its manifest.

## Implications

- Moving code up or down a layer is a design change; the layer table in
  `.github/projections/workspace-dependencies/rules.yaml` is its record.
- Import another workspace through its package name and public exports.
