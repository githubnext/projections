---
id: '0013'
title: Packages install only through the committed registry, by deliberate choice
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - npm
  - registry
  - .npmrc
  - npmrc
  - nuget.config
  - PyPI
  - pip
  - NuGet
  - package feed
  - feed
  - proxy
  - mirror
  - install
  - npm install
  - npm ci
  - lockfile
  - package-lock
  - public registry
  - registry.npmjs.org
  - nuget.org
  - latest version
  - lag
  - not published yet
  - missing version
  - security fix
  - advisory
  - Dependabot
  - workaround
  - vendoring
  - vendor
  - second registry
  - fallback registry
paths:
  - .npmrc
  - nuget.config
  - package-lock.json
  - tools/scripts/lockfile-registry.mjs
links:
  - "CONTRIBUTING.md#package-sources"
---

# Packages install only through the committed registry, by deliberate choice

## Decision

We chose deliberately to install packages only through the registry the
committed configuration names (`.npmrc`, and `nuget.config` for NuGet), never
directly from the public registries. Use the latest version it offers. When a
fix hasn't reached it yet, wait for it: don't work around the registry.

## Why

The registry mirrors the public ones, satisfies the network policy of the
machines CI runs on, and keeps every local install identical to CI. A lockfile
that pins a version the registry can't serve yet breaks `npm ci` for everyone,
so a gap in the registry is for its maintainers to close, not for each change to
route around.

## Implications

- `tools doctor` checks the configured registry, and `npm run check:lockfile`
  checks the lockfile's URLs.
- Lockfiles keep canonical registry URLs; npm maps them to the configured
  registry when it fetches.
- A security fix that the registry doesn't serve yet waits for it, like any
  other version.

## Rejected alternatives

- Installing from the public registry directly when the configured one lags: it
  breaks the network policy, and pins a version that `npm ci` through the
  configured registry can't fetch.
- A second registry, or a fallback in the configuration: installs would differ
  between machines, and nothing shows which source served a version.
- Vendoring a package, or a patched copy of one, into the repository: it skips
  the registry's copy and leaves a fork to keep in step with upstream.
