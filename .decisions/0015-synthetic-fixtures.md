---
id: '0015'
title: Fixtures stay synthetic and reproducible
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - fixture
  - fixtures
  - test data
  - golden
  - goldens
  - snapshot
  - snapshots
  - synthetic
  - reproducible
  - credentials
  - secrets
  - tokens
  - private source
  - machine state
  - home directory
paths:
  - "**/fixtures/**"
links:
  - "CONTRIBUTING.md#invariants"
---

# Fixtures stay synthetic and reproducible

## Decision

Fixtures stay synthetic and reproducible, with no credentials, private source or
machine state.

## Why

This repository is public and must build and test from a fresh clone, on any
machine.

## Implications

- Generate or hand-write fixtures; never copy them from a real private
  repository or a developer's machine.
- `npm run check:boundaries` rejects machine-specific paths.
