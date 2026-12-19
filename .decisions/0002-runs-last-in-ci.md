---
id: '0002'
title: Projections runs last in CI, after the team's own setup
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - runs last
  - run last
  - last step
  - end of the pipeline
  - after the build
  - after tests
  - CI
  - continuous integration
  - GitHub Actions
  - workflow
  - job
  - pipeline order
  - toolchain
  - toolchains
  - tool chain
  - install
  - installs
  - installation
  - dependencies
  - deps
  - npm install
  - npm ci
  - runtime
  - runtimes
  - SDK
  - node_modules
  - missing dependency
  - preinstalled
  - optional toolchains
  - setup
  - build output
  - test output
paths:
  - ".github/workflows/**"
  - action.yml
  - "packages/integrations/github-action/**"
  - "packages/cli/**"
  - "packages/extractors/**"
  - docs/guides/contribute-a-built-in-extractor.md
links:
  - "docs/guides/contribute-a-built-in-extractor.md#projections-runs-last"
  - docs/guides/security.md
---

# Projections runs last in CI, after the team's own setup

## Decision

Projections runs at the end of a CI job, after the team's own steps have
installed its toolchains and dependencies, built the project and run its tests.
Projections never installs packages, toolchains or runtimes.

## Why

The job that built and tested a commit is where everything an extractor needs is
known to be present and right for that commit. Installing toolchains or
dependencies ourselves would duplicate, and drift from, what the team's build
already does.

## Implications

- Extractor toolchains are optional: an extractor whose toolchain is missing
  fails, naming what's missing and saying to run the projection after the step
  that provides it.
- Extractors may use the job's build, lint and test output and its environment,
  and should when they give the more definitive answer.
- Projections never downloads a toolchain or a package silently.

## Rejected alternatives

- Installing a toolchain or the project's dependencies on demand: it duplicates
  the build, runs unreviewed setup and still can't match the team's environment.
- Running Projections in a job of its own, before or beside the build: it would
  set up the project again, possibly differently from the build it describes.
