# Merging

Pull requests merge into `main` directly, without a merge queue. This page
records that decision, why it was made, and when to revisit it.

## The decision

- A pull request is squash-merged once its own required checks pass (`ci-ok`
  from the Projections workflow and `fragment` from the Changelog workflow) and
  its review threads are resolved.
- `main` may be red between releases. A failure on `main` is fixed forward by a
  following pull request, and `main` is never frozen. The
  [miss detector](../../CONTRIBUTING.md#what-ci-runs) reports a failure that the
  pull request's plan skipped.
  [The `last-known-good` branch and the keeper](last-known-good.md) says who
  attributes a red full run and gets its fix started, and which commit is the
  newest candidate for a release.
- A release is tagged only from a `main` commit whose own full CI run passed:
  every job, after the commit landed. See
  [Cutting a release](releasing.md#cutting-a-release).
- Pull requests keep merging while a release is prepared. The
  `release-fragments` gate keeps the release's notes complete without a queue:
  CI fails a version change that leaves a fragment in `changelog.d/`, on the
  release pull request and again on `main`'s push. See
  [Cutting a release](releasing.md#cutting-a-release).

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
