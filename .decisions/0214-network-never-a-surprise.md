---
id: '0214'
title: Network use is never a surprise
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - network
  - offline
  - '--offline'
  - '--remote'
  - download
  - online
  - fetch
  - HTTP
  - flag
  - setting
  - restore
paths: []
links:
  - docs/design/network-inventory.md
---

# Network use is never a surprise

## Decision

Projections uses the network only in an obviously remote command or behind a
named flag or setting, says so when it does, and one `--offline` switch turns
every access off, inside our extractor libraries too.

## Why

Projections needs the network for some of what it does, but drawing a picture of
a repository doesn't sound like something that downloads anything. The goal
isn't less network; it's that nobody is surprised by it.
