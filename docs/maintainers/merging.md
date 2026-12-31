# Merging

Pull requests merge into `main` directly, without a merge queue. This page
records that decision
([0124](../../.decisions/0124-releases-cut-on-a-branch-and-merged-back.md)), why
it was made, and when to revisit it.

## The decision

- A pull request is squash-merged once its own required checks pass (`ci-ok`
  from the Projections workflow and `fragment` from the Changelog workflow) and
  its review threads are resolved. The one exception is a release branch
  (`release/<version>`) merging back, which uses a merge commit; CI fails any
  other merge commit on `main`.
- `main` may be red between releases. A failure on `main` is fixed forward by a
  following pull request, and `main` is never frozen. The
  [miss detector](../../CONTRIBUTING.md#what-ci-runs) reports a failure that the
  pull request's plan skipped.
  [The `last-known-good` branch](last-known-good.md) points at the newest `main`
  commit known to be good on every platform, and says what happens when a full
  run fails.
- A release is cut on a release branch from a `main` commit whose own full CI
  run passed on its first attempt, and tagged on its version commit once that
  commit's release set passed. See
  [Cutting a release](releasing.md#cutting-a-release).
- Pull requests keep merging while a release is prepared: the release branch
  holds only what was on `main` at its cut. The `release-fragments` gate keeps
  the release's notes complete: CI fails a version commit that leaves a fragment
  in `changelog.d/`, and a merge back that leaves one at a path it folded.
  Fragments merged after the cut stay for the next release.

## Merge-back conflicts

A release branch merging back conflicts only where `main` changed the same lines
after the cut. Merge `main` into the release branch
(`git switch release/0.2.0 && git merge origin/main`), resolve, and push; the
push runs CI in full, since it's more than the bump, but the tag still goes on
the version commit, whose release set already passed. In the merge, "ours" is
the release branch and "theirs" is `main`:

- **Version fields** (the manifests `tools version` sets): keep the release's
  version and `main`'s other changes. `npm run tools -- version` (no version)
  checks that every manifest agrees.
- **Lockfiles** (`package-lock.json`, `Cargo.lock`): take `main`'s
  (`git checkout --theirs package-lock.json Cargo.lock`), then
  `npm install --package-lock-only` and `cargo update --workspace` to set the
  release version in them again, and `npm run tools -- version` to check.
- **`CHANGELOG.md`**: keep the release's new section exactly as the version
  commit has it, and anything `main` changed elsewhere in the file. The tag goes
  on the version commit, so an edit made here wouldn't reach the release's
  notes.
- **Fragments**: keep every fragment `main` added after the cut: it's for the
  next release. A fragment the version commit folded that `main` edited after
  the cut shows as modified on one side and deleted on the other: delete it
  (`git rm`). If its edit has to be in this release's notes, cut again from a
  newer good commit instead: a new version commit, approved again, with its own
  full run.

Don't run `npm run tools -- version <version>` again on the merged branch: it
would fold the fragments merged after the cut into this release.

## History

The repository used GitHub's merge queue from about 2 December to 12
December 2026. It was turned off, and its triggers, job and rules removed
(#1063), because:

- It ran CI a second time for every pull request. The queue's run and its wait
  added 30 to 60 minutes to each merge, which held merges to about two or three
  an hour.
- Pull requests were dropped from the queue over flaky tests, infrastructure
  failures and conflicts, and had to be queued again.
- To keep the queue moving, its run was a fast subset (#406): five Linux jobs,
  whose only browser suite was the CLI's in Chromium. It left out the renderer
  harness, the other browser suites, WebKit, macOS and Windows. A graph renderer
  change whose browser tests failed merged that way and broke `main` (#482).

## When to revisit

Reconsider a merge queue if any of these happens:

- A red `main` starts delaying releases.
- Other contributors start merging regularly.
- GitHub's merge queue gains a way to run the full suite without running CI
  twice for every pull request.
