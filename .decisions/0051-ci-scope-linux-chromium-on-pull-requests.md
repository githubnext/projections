---
id: '0051'
title: 'CI scope: pull requests run on Linux and Chromium; macOS, Windows and WebKit nightly'
status: accepted
date: 2026-12-21
kind: decision
supersedes: []
superseded_by: []
keywords:
  - CI
  - continuous integration
  - CI cost
  - runner minutes
  - job minutes
  - macOS
  - Windows
  - WebKit
  - Safari
  - Chromium
  - platforms
  - ci:platforms
  - ci:full
  - platform-dependent
  - nightly
  - schedule
  - draft
  - draft pull request
  - ready for review
  - smoke
  - smoke set
  - push to main
  - full run
  - release commit
  - ci-ok
  - ci-rules
paths:
  - ".github/workflows/ci.yml"
  - .github/ci-rules.json
  - "tools/cli/src/lib/ci-*.ts"
  - .github/workflows/release-approval.yml
links:
  - "CONTRIBUTING.md#what-ci-runs"
  - docs/maintainers/ci-plan.md
  - docs/maintainers/releasing.md
---

# CI scope: pull requests run on Linux and Chromium; macOS, Windows and WebKit nightly

## Decision

CI runs less than everything except where everything is needed:

- **A draft pull request** runs its cheap checks alone: `tools check --fast` and
  the changelog check (no build), documentation's checks, the workflow lockfile,
  `dollarlint`, `release-fragments` and dependency review. Marking it ready for
  review runs its plan.
- **A pull request** runs the jobs its change reaches, on Linux, with the
  browser suites in Chromium.
- **macOS, Windows and WebKit** run on a pull request only for
  platform-dependent code (the `platform-dependent` condition in
  `.github/ci-rules.json`: the CLI's OS layer, the extractor SDK's processes,
  tools and paths, packaging, the GitHub Action, the VS Code extension, and any
  changed code file with OS-conditional code), with the `ci:platforms` label,
  and in every full run.
- **A full run**, everything on every platform: the nightly run, a manual run,
  the `ci:full` label, and a change to CI itself, a toolchain or a root
  manifest.
- **A push to `main`** runs a Linux smoke set: the checks and the Node and Rust
  suites, the workflow lockfile, and the CLI's and the minimal example's browser
  suites in Chromium (the advisory scan left it with
  [0123](0123-dependency-advisories-block-only-their-change.md)), for every file
  changed since the branch's commit before the push, however many commits it
  holds. A push that changes the root `Cargo.toml`, the release's version bump,
  runs everything instead, as does one with no earlier commit to compare (a new
  branch, a force-push).
- `ci-ok` stays the one required check: it passes when every planned job passed
  or was left out. A draft's `ci-ok` fails if the pull request was marked ready
  while it ran, so a draft's result never stands for a ready pull request.

We accept that a break only macOS, Windows or WebKit shows is caught by the
nightly run rather than before merging, and that `main` may be red until it's
fixed, as it may between releases ([0027](0027-no-merge-queue.md)).

## Why

CI cost about ten times what its value justified (December 2026: about 790,000
job-minutes in two days, two thirds of the cost on macOS). Pull requests were
77% of it, at about seven runs each, and most ran nearly everything: broad file
rules marked any tooling change as a full run, any Rust file ran macOS, and any
non-browser code ran three Windows jobs. Pushes to `main` were another 22%, a
full run for every merge. Platform-specific breaks are rare and their fix is the
same whether found before merging or the next morning.

## Implications

- A release is still tagged only from a commit whose own full run passed
  ([0027](0027-no-merge-queue.md)): the version bump's push runs everything, and
  the release approval (`release-approval.yml`) fails unless the tagged commit
  has a full Projections run whose `ci-ok` passed. Without one, run the workflow
  on the release's tag.
- A change whose risk is on one platform should carry `ci:platforms`, or extend
  the `platform-dependent` condition, rather than wait for the nightly run.
- When the nightly run fails on one platform, fix it forward like any red
  `main`; `ci-miss` still reports a push's failures the merged plan skipped.
- Rules that mark too much as affected are worth tightening: replay recent pull
  requests with `npm run tools -- ci replay` before and after.

## Rejected alternatives

- Keeping every platform on every pull request and cutting shards instead: the
  macOS minutes cost the most and shards don't change how many tests run.
- Running platforms only nightly, with no label or condition: a change to the
  CLI's process supervision or the GitHub Action would merge untested on the
  platforms it's most likely to break.
- A merge queue running the platforms before merging: rejected for its own
  reasons in [0027](0027-no-merge-queue.md).
