---
id: '0099'
title: 'Releases are tagged on commits the `stable` branch holds; `main` may still be red'
status: accepted
date: 2026-12-27
kind: decision
supersedes: ['0027']
superseded_by: []
keywords:
  - stable
  - stable branch
  - green branch
  - releasable
  - keeper
  - CI keeper
  - main is red
  - red main
  - broken main
  - green main
  - fast-forward
  - release
  - releases
  - releasing
  - tag
  - tagging
  - release tag
  - freeze
  - merge freeze
  - code freeze
  - full run
  - nightly
  - cadence
  - frequency
  - develop branch
  - release branch
  - merge queue
  - merge_group
  - merging
  - merge
  - squash
  - squash merge
  - ci-ok
  - fragment
  - required checks
paths:
  - ".github/workflows/**"
  - .github/ci-rules.json
  - docs/maintainers/releasing.md
  - docs/maintainers/merging.md
links:
  - docs/design/proposals/stable-branch.md
  - docs/maintainers/releasing.md
  - docs/maintainers/merging.md
  - "https://github.com/githubnext/projections/pull/1864"
  - "https://github.com/githubnext/projections/pull/1063"
---

# Releases are tagged on commits the `stable` branch holds; `main` may still be red

## Decision

A long-lived `stable` branch only fast-forwards, and only to a `main` commit
whose full CI run passed on its first attempt. A release is tagged only on a
commit that `stable` holds and whose own full run passed. `main` stays the
default branch that every pull request targets, and it may still be red between
full runs.

A keeper watches the full CI runs on `main` (the nightly run at least) and
advances `stable` when one passes. When one fails, it attributes the failure to
a merge, gets a fix started and brings open pull requests up to date once the
fix lands. The keeper never pushes to `main`, merges, tags or approves a
release. This decision fixes no frequency: more full runs may be added later if
breaks keep surviving a day.

This record supersedes [0027](0027-no-merge-queue.md) and keeps its merge rule:
pull requests squash-merge into `main` once their own `ci-ok` and `fragment`
checks pass, without a merge queue.

## Why

Pull requests run partial CI on purpose
([0051](0051-ci-scope-linux-chromium-on-pull-requests.md)), so a break that only
macOS, Windows or WebKit shows is found after merging. On December 26, 2026,
three merges broke Windows unseen, and the nightly run had failed six days in a
row. Nothing requires a freeze to release, but the version commit carries every
break merged before it. Nobody owns getting `main` green, so in practice the
maintainer drives the fixes and holds merges to release. The keeper gives every
red full run an owner, so `main` gets green without a release driving it.
`stable` names the newest commit known good everywhere, where a release can be
tagged.

0027's reasons against a merge queue still hold: it ran CI twice for every pull
request, held merges to two or three an hour and dropped pull requests over
flaky tests, and its fast subset still let a breaking change merge.

## Implications

- Fix a red `main` forward with a following pull request; don't freeze `main`.
- The tag sits on the version commit, which is on `main`. `stable` reaches it
  before the tag is pushed, so the tag is reachable from both branches. Later
  merges to `main` don't affect the release.
- The release approval also checks that `stable` contains the tagged commit.
- Nothing pushes to `stable` but the keeper's GitHub App, and moving it starts
  no CI.
- The keeper never re-runs a failure until it passes
  ([0014](0014-failing-check-is-evidence.md)). Only a run's first attempt can
  advance `stable`.
- A break merged before the version commit still delays that release. Finding
  breaks sooner shortens that wait, and is the reason to add full runs on
  `main`; this decision doesn't require them.
- Until `stable` and the keeper exist, a release is tagged on a `main` commit
  whose own full run passed, as [releasing](../docs/maintainers/releasing.md)
  describes.
- See [merging](../docs/maintainers/merging.md) for when to revisit the merge
  queue.

## Open questions

- Where the keeper's agent runs. The proposal compares the options:
  - a maintainer's local coordinator;
  - an event-driven agentic workflow (gh-aw);
  - Copilot coding agent;
  - cloud sessions started by a coordinator;
  - Copilot automations, which the docs don't offer for public repositories.

  It recommends the agentic workflow, acting as a bot, to attribute failures,
  file the "`main` is red" issue and open clear fixes or reverts. A plain
  workflow step, with a GitHub App's token, updates open pull requests'
  branches. The maintainer's coordinator watches the issue as escalation, not as
  the keeper.

- The revert threshold and the branch's name.

## Rejected alternatives

- `main` always green, with a `develop` working branch: logically the same, but
  GitHub's default branch decides pull request targets and the front page, and
  the open pull requests, CI triggers, rulesets, docs and a pinning repository
  all key on `main`. Renaming costs far more and gains nothing.
- A release branch per version: every fix a release needs lands twice, and the
  release notes split between branches.
- A merge queue: it ran CI twice for every pull request and held merges to two
  or three an hour ([0027](0027-no-merge-queue.md)). Full runs on `main`,
  batched, cost a fraction of it.
- A version commit built on `stable`, off `main`: the tag would sit on neither
  long-lived branch, and the version bump and release notes would split.
- An informal freeze before each release: it holds every contributor for the
  slowest platform's fix, which is what this removes the need for.
