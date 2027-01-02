---
id: '0225'
title: check runs nothing; test runs code
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - check
  - test
  - validate
  - verify
  - CLI verbs
  - run code
  - '--trust'
  - cargo check
paths: []
links:
  - docs/reference/cli.md
---

# check runs nothing; test runs code

## Decision

`projections check` validates and never runs code; `projections test` runs every
test and anything that runs code.

## Why

A verb should say what it costs and whether it runs code: `check` is safe on
every save and on a fork's pull request, as `cargo check` is beside
`cargo test`.
