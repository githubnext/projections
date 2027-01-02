---
id: '0230'
title: 'The core knows Git, not any forge'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - forge
  - GitHub
  - GitLab
  - pull request
  - CI artifacts
  - API
  - gh
  - gh extension
  - adapter
  - host
  - core
  - CLI
  - Git
paths:
  - 'packages/cli/**'
  - 'packages/integrations/**'
links: []
---

# The core knows Git, not any forge

## Decision

The core knows Git, not any forge: pull requests, CI artifacts and forge APIs
live in hosts and adapters (the Action, the GitHub integration, a `gh`
extension), never in the CLI.

## Why

A repository's history is Git wherever it's hosted, while each forge's pull
requests, artifacts and APIs differ and change on their own schedule. Keeping
them in adapters keeps the CLI the same for every forge, and lets each adapter
follow its forge.
