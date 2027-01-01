---
id: '0202'
title: 'Projections runs last, on the team''s own setup'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - runs last
  - CI step
  - toolchain
  - install
  - runtime
  - dependencies
  - bundler
  - build
  - Vite
  - renderer build
  - PATH
  - setup
paths:
  - action.yml
  - 'packages/integrations/**'
  - 'docs/setup/**'
links:
  - docs/design/renderers-from-source.md
---

# Projections runs last, on the team's own setup

## Decision

Projections runs after the team's own steps have installed its toolchains and
built and tested the project, and works with what they produced. It never
installs packages, toolchains or runtimes, and embeds no build system of its
own: a renderer is built by the team's toolchain.

## Why

The job that built and tested a commit is where everything an extractor needs is
present and right for that commit. Installing toolchains, or building renderers
ourselves, would duplicate the team's build and drift from it.
