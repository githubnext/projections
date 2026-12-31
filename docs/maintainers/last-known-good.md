# The `last-known-good` branch

`last-known-good` points at the newest `main` commit known to be good on every
platform. This page says what that means and how to use it. How the branch is
moved, and how a release could be cut from it, are designed in the
[`last-known-good` proposal](../design/proposals/last-known-good.md).

Where this stands: the branch isn't set up yet; the proposal's
[migration checklist](../design/proposals/last-known-good.md#migration) lists
what's left. Until it exists, find the last known good commit by hand: the
newest `main` commit with a full run that passed and no run, full or not, that
failed (the Projections workflow's runs of it). Don't create or move the branch
by hand.

## Why

Pull requests run only part of CI
([decision 0051](../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md)):
Linux and Chromium, plus what their files reach. A break that only macOS,
Windows or WebKit shows is found after it merges, by the next full run. Until
someone fixes it, `main` is red, which
[decision 0027](../../.decisions/0027-no-merge-queue.md) allows.

In December 2026 the nightly run failed six days in a row, each time on
something different, so no recent commit was known to be good everywhere, which
a release needs. `last-known-good` keeps that commit in one place.

## What "known good" means

A commit is known good when a full CI run of it passed, every job on every
platform on the run's first attempt, and no run of it, full or not, failed in
any attempt. Two jobs don't count: `renderer-coverage`, which only reports, and
`advisories`, which checks the whole lockfile against advisories published since
and so says nothing about the commit's own code (`ci-ok` includes it, but a
commit doesn't stop being good because an advisory appeared later). The runs of
a commit are the Projections workflow's push, nightly and manual runs of it; a
pull request's runs test its merge with `main`, not the commit itself, so they
don't count. Full runs are the nightly run, manual runs and a version bump's
push
([0051](../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md)).

- **Only a first pass counts.** Neither a re-run nor a second run does. A test
  that fails and then passes on the same commit, in the same run or another, is
  a flaky test ([0014](../../.decisions/0014-failing-check-is-evidence.md),
  [flaky tests](flaky-tests.md)), not a pass, and a commit that any run failed
  on, a smoke run included, never becomes known good.
- **It's not a guarantee.** A later run can still fail on the commit the branch
  points at, and the branch can't move back. Before relying on its commit, check
  that no run of it has failed since.

## How the branch behaves

- **It's updated automatically** after a full run on `main` passes. Nobody
  pushes to it by hand, no pull request targets it, and moving it starts no CI.
- **It only fast-forwards.** Squash merges keep `main` linear, so
  `last-known-good` is always an ancestor of `main`, or equal to it.
- **It can lag `main`.** Commits merged since the last full run that passed
  aren't known to be good or bad yet. With nightly full runs, that's usually up
  to a day of merges; while `main` is red, it's everything since the last pass.
- `main` stays the default branch. Every pull request targets it, and everyone
  clones it.

## Using it

- **Is `main` good everywhere right now?** It is when the two branches are equal
  (`git fetch origin main last-known-good`, then compare `origin/main` and
  `origin/last-known-good`) and no run of that commit has failed since the
  branch moved to it.
- **Building or testing on a known good commit:** check out
  `origin/last-known-good`, after checking that no run of it has failed since it
  moved.
- **Before a release:** see [releasing](#releasing) below.

## When a full run fails

A red `main` is fixed forward with a following pull request, or reverted. It
isn't frozen. Other maintainers keep merging while a fix is under way, and while
a release is prepared: a release needs one good commit, not a quiet `main`
([releasing](releasing.md#cutting-a-release)).

The failure is attributed to the merge that caused it and a fix is started. Once
the fix lands, open pull requests whose runs failed the same way are updated, so
their next run includes it. If `main` stays red for two full runs with no fix in
flight, a revert of the merge is proposed. The revert is an ordinary pull
request that merges like any other, never automatically.

## Releasing

A release is cut from a known good commit:
`npm run tools -- version <version> --at <commit>` reads the commit's runs of
the Projections workflow with `gh` and refuses it unless it's known good by the
rule above. Then it creates the `release/<version>` branch there and bumps on
it, so the release folds exactly the fragments the commit holds. It needs a
clean working tree, can't run with `--offline`, and when the bump stops before
changing anything, it puts the checkout back. Use the last known good commit,
after checking that no run of it has failed since it moved; until the branch
exists, fetch `main` and pass the commit ID of one found by hand, as above.
[Releasing](releasing.md#cutting-a-release) has the steps.
