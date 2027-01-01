---
id: '0210'
title: Conventions are code
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - conventions
  - customize
  - customization
  - options
  - inputs
  - stage
  - Starlark
  - script
  - CEL
  - expression
  - hook
  - predicate
paths: []
links:
  - docs/guides/starlark-scripts.md
---

# Conventions are code

## Decision

A team customizes a built-in with options for its settings and with code for its
conventions: a stage in its ecosystem's language, or a Starlark script where
there's none, never an expression hook. CEL holds only a single predicate or
value.

## Why

Most teams end up writing code for some convention, and a second model beside it
(data conventions, expression hooks) means learning both and rewriting when one
is outgrown. CEL stays checked and bounded only while it holds one expression.
