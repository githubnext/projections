---
id: '0113'
title: Our extractor libraries never download when the network is off
status: accepted
date: 2026-12-28
kind: decision
supersedes: []
superseded_by: []
keywords:
  - network
  - offline
  - capabilities.network
  - execution.network
  - download
  - package resolution
  - restore
  - fetch
  - dependency resolution
  - offline mode
  - cache
  - SwiftPM
  - disable-automatic-resolution
  - NuGet
  - Maven
  - Mix
  - Composer
  - Bundler
  - pip
  - no surprise network use
paths:
  - 'packages/extractors/**'
  - 'packages/sdk/src/extractor.ts'
  - 'packages/sdk/src/extractor/**'
  - 'packages/sdk/src/extractors/**'
links:
  - 'https://github.com/githubnext/projections/issues/1787'
  - '.decisions/0040-no-surprise-network-use.md'
  - docs/contracts/extractors.md
  - docs/runner/network.md
---

# Our extractor libraries never download when the network is off

## Decision

Before any step that would download, such as resolving or restoring packages,
every extractor SDK library and built-in reads the request's
`capabilities.network`. When it is false, the step runs in its tool's offline
mode where one exists, so dependencies already cached still work. When a
download is truly needed, the step fails, saying it needs the network and this
projection has it turned off. This keeps
[0040](0040-no-surprise-network-use.md)'s promise inside the extractor: our
libraries never reach the network behind a team's back. It isn't
operating-system sandboxing: a team's own code, and the tools that code starts
itself, aren't held to it.

## Why

- **The runner already decides.** `capabilities.network` is false unless the
  definition or a built-in asks for the network and the run isn't offline
  ([the extractor contract](../docs/contracts/extractors.md)). A library that
  downloads anyway makes that answer meaningless.
- **Cached dependencies still work.** Most package tools have an offline mode
  that uses what is already installed, which is what a CI job that ran its own
  restore step has.
- **A plain failure over a silent download.** A team that turned the network off
  learns why the step stopped and what to change.

## Implications

- Each SDK library and built-in that resolves, restores or fetches anything
  checks `capabilities.network` first, and its tests cover the offline path.
- What counts as a tool's offline mode, and the step that needs the network, is
  each library's own detail, written where its tool is run.

## Rejected alternatives

- Operating-system sandboxing of every extractor: not available on every
  platform the runner supports, and it would also hold a team's own code, which
  0040 leaves to the team.
- Downloading and printing a warning: the promise is that nothing is fetched
  without the projection allowing it, not that it is reported afterward.
