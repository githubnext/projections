# The `stable` branch and the keeper

This is how we keep track of which `main` commit is good on every platform, and
who deals with a red full run. It's a working procedure, not a decision record:
we change it as we learn. The parts still being designed, where the keeper runs
and how a release pins its code and notes, are in the
[stable branch proposal](../design/proposals/stable-branch.md).

Where this stands: the procedure applies now, run by hand. The `stable` branch
and an automated keeper aren't set up yet; the proposal's
[migration checklist](../design/proposals/stable-branch.md#migration) lists
what's left.

## Why

Pull requests run only part of CI
([decision 0051](../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md)):
Linux and Chromium, plus what their files reach. A break that only macOS,
Windows or WebKit shows is found after it merges, by the next full run. Until
someone fixes it, `main` is red, which
[decision 0027](../../.decisions/0027-no-merge-queue.md) allows.

Two things went wrong with that in December 2026. Three merges on December 26
broke Windows and were found by other pull requests whose jobs went red, not by
anyone assigned to them. And the nightly run failed six days in a row, so no
recent commit was known to be good everywhere, which a release needs.

## What `stable` is

`stable` is a long-lived branch that only ever fast-forwards, and only to a
`main` commit whose full CI run passed, and that no full run had failed on when
it moved. It's the newest candidate for a release, not a guarantee: a later run
can still fail on its commit, and `stable` can't move back. Before using its
commit, check by hand that no full run of it has failed since. The release
approval doesn't check that yet: it accepts any passing full run, and the
proposal's release-approval check adds it.

- `main` stays the default branch. Every pull request targets it, and everyone
  clones it. It may be red between full runs.
- Nobody pushes to `stable` by hand, and no pull request targets it. Moving it
  starts no CI.
- Squash merges keep `main` linear, so `stable` is always an ancestor of `main`
  (or equal to it). When the two are equal, `main` is good everywhere right now.
- A release is tagged only on a `main` commit whose own full run passed (0027).
  Every commit `stable` reaches is such a commit, so it's the place to look for
  one. If a later run fails on the commit `stable` points at, that commit isn't
  released until `stable` moves past it. To release sooner, look back through
  the commits `stable` held, newest first, and recheck each: use the first that
  still has no failed full run, since an earlier one may have failed since too.
- Neither a re-run nor a second run counts. A test that fails and then passes on
  the same commit, in the same run or another, is a flaky test
  ([0014](../../.decisions/0014-failing-check-is-evidence.md),
  [flaky tests](flaky-tests.md)), not a pass.

## The keeper's job

The keeper watches the full CI runs on `main`. Until it's automated, the
maintainer on duty does this by hand.

When a full run passes:

- Fast-forward `stable` to that run's commit, if it descends from `stable` and
  no other full run of the same commit failed.
- Close a "`main` is red" issue if that run's commit is newer than every commit
  the issue recorded as failing (it contains them and is none of them), and no
  full run of that commit failed. A second run passing on the same failing
  commit closes nothing. A flaky test's issue stays open until a fix lands.

When a full run fails its `ci-ok` (a report-only job, such as
`renderer-coverage`, doesn't count):

1. **Check it still matters.** Full runs can finish out of order. If `stable`
   has moved past the failed commit (it contains it and points at a newer one),
   a newer commit has passed since: record the failure as possible flaky-test
   evidence, and stop. If `stable` points at the failed commit itself, it
   matters: `stable` can't move back, but its commit is no longer known good.
   File the issue as below; no release is tagged on that commit, and `stable`
   moves again only to a newer commit that passes.
2. **Attribute it.** The candidates are the merges between a baseline and the
   failed commit. The baseline is `stable`, unless `stable` is the failed commit
   itself; then it's the newest earlier commit whose full run passed with no
   failed one, usually where `stable` stood before. Match each failed test to
   the files each merge changed; `ci-miss` already reports jobs a merged plan
   skipped. Name every candidate if it can't narrow to one. When there's no
   baseline, or the failed commit had passed before, the failure may be flaky or
   come from outside the code: say the attribution is unknown and give the
   evidence, rather than naming a merge.
3. **Get a fix started.** File a "`main` is red" issue, or update the open one
   for the same failure. It names the merge, the failing tests, the evidence and
   the first commit that showed the failure. Assign a fixer: the merge's author,
   a maintainer or an agent.
4. **Bring open pull requests up to date** once the fix lands. Update the branch
   of each open pull request whose latest run failed the same way, so its next
   run includes the fix.
5. **Escalate a long red.** If the issue is still open after a day, propose
   reverting the merge. The revert is an ordinary pull request.

The keeper never pushes to `main`, merges a pull request, tags or approves a
release, or re-runs a failure until it passes.

## Fix forward; don't freeze

A red `main` is fixed forward with a following pull request, or reverted. It
isn't frozen. Other maintainers keep merging while a fix is under way, and while
a release is prepared: a release needs one good commit, not a quiet `main`
([releasing](releasing.md#cutting-a-release)).

## How often full runs happen

This is open, and we'll change it as we learn.

**Now: the nightly run.** The keeper works from the full runs that already
happen: the nightly run, manual runs and a version bump's push. That costs
nothing extra. A break can sit on `main` for up to a day before anyone sees it.

**Next to try: rolling CI.** Start a new full run on `main`'s head whenever the
runners are free, rather than on a schedule.

- What it buys:
  - A break is found within one or two full runs of its merge (about 1 hour 45
    minutes each, so at most about 3½ hours) on a busy day, not the next
    morning: a merge that lands just after a run starts waits for the next one.
  - Each run covers fewer merges, so attribution narrows faster.
  - It uses capacity that would otherwise sit idle, and stops by itself when
    nothing merges.
- What it costs:
  - A full run is about 70 jobs and 1,200 job-minutes, of which about 270 are
    macOS and 170 Windows. On a public repository, standard GitHub-hosted
    runners cost no money
    ([Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)),
    but they share concurrency limits. A pull request's macOS and Windows jobs
    can queue behind a rolling run.
  - "Free" needs a rule. GitHub doesn't report idle runners, so the closest
    signal is that no job in the repository is queued and no full run is in
    progress. Starting a run then can still delay a pull request pushed a minute
    later.
  - More runs mean more chances to hit a flaky test, which holds `stable` back
    until it's fixed.
- How we'd try it: start a run only when `main`'s head has none, no full run is
  in progress and nothing is queued. Watch pull requests' queue times for a
  week, and compare how long breaks survive with the nightly-only weeks.

A fixed schedule, say every four hours, is the fallback if rolling runs crowd
out pull requests.

## Releasing

[Releasing](releasing.md#cutting-a-release) describes how a release is cut
today. `stable` changes one thing: the commit to cut from is the one `stable`
points at, once you've checked that no full run of it has failed since it moved.
How a release pins its code and its approved notes together, so later merges
can't change either, is designed in the proposal's
[pinning a release](../design/proposals/stable-branch.md#pinning-a-release).
