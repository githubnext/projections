---
id: '0019'
title: Extractors are built from named stages, composed into a pipeline
status: accepted
date: 2026-12-18
kind: decision
supersedes: []
superseded_by: []
keywords:
  - stages
  - stage
  - named stages
  - stage names
  - pipeline
  - pipelines
  - context
  - typed context
  - Stage
  - Pipeline
  - Context
  - State
  - before
  - after
  - replace
  - without
  - compose
  - composition
  - hooks
  - hook points
  - options
  - configuration
  - factory
  - namespaced
  - namespace
  - function identity
  - exports
  - steps
  - step names
  - passes
  - pass
  - decomposition
  - insert a stage
  - replace a stage
  - drop a stage
paths:
  - "packages/extractors/**"
  - "packages/sdk/**"
  - docs/design/extractor-passes.md
  - docs/design/proposals/extractor-sdks.md
links:
  - "https://github.com/githubnext/projections/pull/1309"
  - docs/design/extractor-passes.md
---

# Extractors are built from named stages, composed into a pipeline

## Decision

An extractor exports small, typed, public stages, and its default extractor is a
short pipeline of them in order, sharing a typed context. Stages are named by
stable, exported, namespaced strings, not by function identity, and options
reach a stage when it's created. The words are Stage, Pipeline and Context in
every language, except that Rust calls the shared data's type family `State`.

## Why

A team's own extractor can then insert, replace or drop a stage anywhere
(`before`, `after`, `replace`, `without`) with no fixed hook points. A name
works across languages where function identity doesn't, and survives refactoring
and bundling.

## Implications

- Stage names and signatures are covered by the extractor's semantic version.
- The context has public types, and carries only the data being processed, never
  settings: a stage's options are captured by the factory that creates it, such
  as `applyNaming(options.naming)`.
- In Rust, each library's shared data is its own struct, which usually borrows
  the crate's extractor `Context`, so the trait for that family is `State`.
  Naming it `Context` too would give a crate two `Context`s, one inside the
  other.
- The default pipeline stays short enough to read and copy.
- A pipeline fails before any stage runs on an unknown or duplicate stage name.

## Rejected alternatives

- Fixed hook points, or a single slot for a team's own facts: a team's
  convention often belongs between two stages that no hook point anticipated.
- Passing options to stages while they run, through the context: the context
  would mix settings with data, and a stage's options would no longer be fixed
  and typed when the pipeline is built.
