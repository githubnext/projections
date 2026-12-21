---
id: '0040'
title: Network use is never a surprise
status: accepted
date: 2026-12-19
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - network
  - network access
  - network use
  - surprise
  - no surprise network
  - online
  - offline
  - --offline
  - PROJECTIONS_OFFLINE
  - remote
  - --remote
  - projections.remote
  - projections.network
  - download
  - downloads
  - fetch
  - git fetch
  - gh
  - install
  - registry
  - package registry
  - CI extractions
  - CI artifacts
  - partial clone
  - network gate
  - gate
  - execution.network
  - capabilities.network
  - trust
  - --trust
  - live service
  - provenance
  - downloaded
paths:
  - "packages/cli/**"
  - "packages/extractors/**"
  - "packages/host/**"
  - "packages/integrations/**"
  - docs/design/proposals/network.md
links:
  - "https://github.com/githubnext/projections/pull/1346"
  - docs/design/proposals/network.md
---

# Network use is never a surprise

## Decision

Every network access the Projections CLI and hosts start is part of an obviously
remote command or sits behind a named flag or setting, through one lint-enforced
gate. `--trust` isn't network permission: built-ins declare `execution.network`.
The CLI prints a line before each access, and hosts label results that came from
the network. One `--offline` switch turns every gated access off.

## Why

Projections needs the network for some of what it does: reading what CI
published, reviewing a pull request, installing a revision's dependencies,
asking a cloud what a deployment would change. The goal isn't less network; it's
that nobody is surprised by it. Drawing a picture of a repository doesn't sound
like something that downloads anything, so when it does, the person should have
asked for it by name, been told as it happened, and been able to turn it off.

## Implications

- Named, or obviously remote: a remote command by name (`pr`, `prepare`, the
  Pull request… choice), or a named switch (`--remote`, `projections.remote`).
  The one exception is the fetches a partial clone makes anyway. Every gated
  access goes through one module in the CLI, which the process runner enforces
  and a lint checks, so the list can't grow by accident.
- The GitHub Action is outside the CLI's gate: it runs in CI, which is remote by
  name, and downloads and verifies the CLI before there is a CLI to gate
  anything. Its workflow file and log show its network use,
  `PROJECTIONS_OFFLINE` doesn't apply to its bootstrap, and the CLI it then runs
  honors `--offline` like any other.
- Trust isn't network: `--trust` lets repository code and ecosystem tools run. A
  built-in declares, for its inputs, whether it needs the network, and a mode
  that calls a live service requires `execution.network: true` in the
  definition. `explore`, `doctor` and the host's projection list show it.
- Said as it happens, shown afterwards: the CLI writes one stderr line before
  each gated access, which `--quiet` keeps, and a result that came from the
  network says so where it's shown ("Base: CI run 4242 of owner/repo, downloaded
  just now").
- One switch: `--offline` (with `PROJECTIONS_OFFLINE=1` and a host setting that
  passes it) refuses every gated access with an error that names the switch,
  runs ecosystem tools in their offline modes, and refuses tools that declare
  the network and have no offline mode.
- A new network access, in any change, follows these rules from now on. The
  gate, its lint, the offline switch and the CI offline job are tracked
  separately; until they land, a change states its network use in review.
- `--ci` becomes `--remote` ([0041](0041-ci-flag-becomes-remote.md)).

## Rejected alternatives

- Treating `--trust` as network permission: trust lets code run, which says
  nothing about whether it downloads packages or calls a live service, so the
  network would stay invisible.
- Turning network use off by default everywhere: CI's extractions, pull request
  review and a revision's installs need it, and refusing them would make the
  person enable it without knowing what for. Naming it and showing it does
  better.
- Fixing each surprise where it happens, with no gate: nothing would stop the
  next one.
