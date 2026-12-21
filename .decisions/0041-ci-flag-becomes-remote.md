---
id: '0041'
title: The --ci flag becomes --remote, with --ci an alias for one minor version
status: accepted
date: 2026-12-19
kind: decision
supersedes: []
superseded_by: []
keywords:
  - --ci
  - --remote
  - ci flag
  - remote flag
  - rename
  - renamed
  - alias
  - deprecated
  - deprecation
  - --ci-workflow
  - --artifact
  - projections.remote
  - CI extractions
  - CI artifacts
  - network
paths:
  - "packages/cli/**"
  - "packages/integrations/**"
  - docs/design/proposals/network.md
links:
  - "https://github.com/githubnext/projections/pull/1346"
  - docs/design/proposals/network.md#flags-and-settings
---

# The --ci flag becomes --remote, with --ci an alias for one minor version

## Decision

The CLI's `--ci` flag is renamed `--remote`. `--ci` stays as a hidden alias,
with a deprecation note, for one minor version, then goes.

## Why

What the person chooses is whether Projections may go online for what it can't
compute on this machine, not something about CI. Besides CI's extractions,
`--remote` covers the packages the runner installs for a revision
([0040](0040-no-surprise-network-use.md)), which have nothing to do with CI.

## Implications

- The changelog lists the rename under behavior changes.
- `--ci-workflow FILE` keeps its name: it names CI workflows, and has effect
  only with `--remote`.
- `--artifact DIR` stays: it reads a local directory, so it works offline. Its
  attestation check, which needs the network, runs only with `--remote`.
- Hosts use the matching setting, `projections.remote`.

## Rejected alternatives

- Keeping `--ci`: it would name one of the things the switch covers, and the
  runner's installs would need a second switch or go unnamed.
- Removing `--ci` at once: scripts and workflows that pass it would break in a
  minor release with no warning.
