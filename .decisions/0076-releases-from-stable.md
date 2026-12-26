---
id: '0076'
title: 'Releases are tagged on commits the `stable` branch holds; `main` may still be red'
status: proposed
date: 2026-12-26
kind: decision
supersedes: []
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
  - develop branch
  - release branch
  - merge queue
paths:
  - .github/workflows/ci.yml
  - .github/workflows/release-approval.yml
  - docs/maintainers/releasing.md
  - docs/maintainers/merging.md
links:
  - docs/design/proposals/stable-branch.md
  - docs/maintainers/releasing.md
  - docs/maintainers/merging.md
---

# Releases are tagged on commits the `stable` branch holds; `main` may still be red

## Decision

A long-lived `stable` branch only fast-forwards, and only to a `main` commit
whose full CI run passed on its first attempt. A release is tagged only on a
commit that `stable` holds and whose own full run passed. `main` stays the
default branch that every pull request targets, and it may still be red between
full runs.

A keeper runs the full CI on `main` every few hours and advances `stable` when a
run passes. When a run fails, it attributes the failure to a merge, gets a fix
started and brings open pull requests up to date once the fix lands. The keeper
never pushes to `main`, merges, tags or approves a release.

Status: proposed. When accepted, this record supersedes
[0027](0027-no-merge-queue.md) and restates its rule that pull requests merge on
their own `ci-ok` and `fragment` checks without a merge queue. The release rule
of [0051](0051-ci-scope-linux-chromium-on-pull-requests.md)'s implications then
points here. Until then, 0027 governs.

## Why

Pull requests run partial CI on purpose (0051), so a break that only macOS,
Windows or WebKit shows is found after merging. On December 26, 2026, three
merges broke Windows unseen, and the nightly run had failed six days in a row.
Releasing on a red `main` needs a freeze until it's fully green, so a release
stops development and merging decides when the next release can happen. `stable`
lets a release wait only for its own commit, and the keeper finds a break within
hours rather than a day.

## Implications

- The tag sits on the version commit, which is on `main`. `stable` reaches it
  before the tag is pushed, so the tag is reachable from both branches. Later
  merges to `main` don't affect the release.
- The release approval also checks that `stable` contains the tagged commit.
- Nothing pushes to `stable` but the keeper's GitHub App, and moving it starts
  no CI.
- The keeper never re-runs a failure until it passes
  ([0014](0014-failing-check-is-evidence.md)). Only a run's first attempt can
  advance `stable`.
- A break merged before the version commit still delays that release. The keeper
  shortens it; it doesn't remove it.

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

- The cadence (four hours proposed), the revert threshold and the branch's name.

## Rejected alternatives

- `main` always green, with a `develop` working branch: logically the same, but
  GitHub's default branch decides pull request targets and the front page, and
  the open pull requests, CI triggers, rulesets, docs and a pinning repository
  all key on `main`. Renaming costs far more and gains nothing.
- A release branch per version: every fix a release needs lands twice, and the
  release notes split between branches.
- A merge queue: rejected in [0027](0027-no-merge-queue.md) for its cost. Full
  runs batched every few hours cost a fraction of it.
- A version commit built on `stable`, off `main`: the tag would sit on neither
  long-lived branch, and the version bump and release notes would split.
- Freezing `main` before each release: it holds every contributor for the
  slowest platform's fix, which is what this removes.
