---
id: '0124'
title: 'Releases are cut on a release branch and merge back with a merge commit'
status: accepted
date: 2026-12-31
kind: decision
supersedes: ['0027']
superseded_by: []
keywords:
  - merge queue
  - merge_group
  - merging
  - merge
  - squash
  - squash merge
  - merge commit
  - ci-ok
  - fragment
  - required checks
  - red main
  - broken main
  - main is red
  - release
  - releases
  - release branch
  - tagging
  - green main
  - cut
  - merge pause
  - freeze
paths:
  - ".github/workflows/**"
  - .github/actions/release-fragments/**
  - .github/ci-rules.json
  - docs/maintainers/merging.md
  - docs/maintainers/releasing.md
  - tools/cli/src/commands/version.ts
  - tools/cli/src/lib/release-fragments.ts
links:
  - .decisions/0051-ci-scope-linux-chromium-on-pull-requests.md
  - docs/maintainers/merging.md
  - docs/maintainers/releasing.md
  - docs/design/proposals/last-known-good.md
  - "https://github.com/githubnext/projections/pull/1063"
---

# Releases are cut on a release branch and merge back with a merge commit

## Decision

Pull requests squash-merge into `main` once their own `ci-ok` and `fragment`
checks pass, without a merge queue, and `main` may be red between releases. The
one exception is a release:

- A release is cut on a `release/<version>` branch from a `main` commit whose
  own full CI run passed on its first attempt, with no run of it failed
  (`tools version <version> --at <commit>`). Its version commit folds exactly
  the fragments that commit holds.
- The version commit runs the release set, not everything: the checks that could
  catch what the bump changes (every language's build with the new manifests,
  the lockfiles, the documentation, the packages and the release plan). No code
  changed since the cut, whose full run covered it. Any other change on a
  release branch runs everything.
- The release is tagged on that version commit once its release set passed (a
  re-run of a flaky job counts), on the release branch, before or after it
  reaches `main`.
- The release branch merges back into `main` with a merge commit, so the version
  commit and its tag stay on `main`'s history. Fragments merged to `main` after
  the cut stay in `changelog.d/` for the next release. Only a release branch
  merges with a merge commit.

Nobody pauses merging while a release is prepared.

## Why

This supersedes [0027](0027-no-merge-queue.md), which kept every merge a squash
and tagged a release only on a `main` commit after it landed. The merge queue it
rejected ran CI twice for every pull request, held merges to two or three an
hour and dropped pull requests over flaky tests. But cutting from `main`'s head
meant a release shipped whatever had merged when its version commit landed, and
every fragment merged in between failed the version pull request, so merges
paused while a release was open: a freeze in all but name. And a full run of the
version commit, about 90 minutes on every platform, repeated whenever a flaky
test failed, retested code the cut's own full run had already passed.

## Implications

- Fix a red `main` forward with a following pull request; don't freeze `main`.
- The `release-fragments` gate fails a release for a fragment left behind, and,
  on a merge back, only for one at a path the release branch folded.
- On a push to `main`, a merge commit that isn't a release branch's fails CI:
  GitHub can't limit a merge method to some pull requests.
- This replaces only one requirement of
  [0051](0051-ci-scope-linux-chromium-on-pull-requests.md): that a release is
  tagged only on a commit whose own full run passed. A version commit is tagged
  once its release set passed, on a cut whose own full run passed on its first
  attempt; the release approval checks both, and still accepts a passing full
  run of the tagged commit. The rest of 0051 stands.
- The release set is `release` in `.github/ci-rules.json`.
- See [releasing](../docs/maintainers/releasing.md#cutting-a-release) and
  [merging](../docs/maintainers/merging.md).
