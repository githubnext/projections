# The `last-known-good` branch and the keeper

This is how we keep track of which `main` commit is good on every platform, and
who deals with a red full run. It's a working procedure, not a decision record:
we change it as we learn. How the keeper will run, and how a release pins its
code and notes, are designed in the
[`last-known-good` proposal](../design/proposals/last-known-good.md).

Where this stands: the keeper's job applies now, run by hand. The
`last-known-good` branch and the automated keeper aren't set up yet; the
proposal's
[migration checklist](../design/proposals/last-known-good.md#migration) lists
what's left. Until the branch exists, nothing points at the last known good
commit: wherever this page uses the branch, find that commit by hand instead, as
the newest `main` commit with a full run that passed and none that failed (the
full runs are in the Projections workflow's runs on `main`). Don't create or
move the branch by hand.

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

## What `last-known-good` is

`last-known-good` is a long-lived branch that only ever fast-forwards, and only
to a `main` commit whose full CI run passed, and that no full run had failed on
when it moved. It's the newest commit known to be good everywhere, not a
guarantee: a later run can still fail on its commit, and `last-known-good` can't
move back. Before relying on its commit, check by hand that no full run of it
has failed since.

- `main` stays the default branch. Every pull request targets it, and everyone
  clones it. It may be red between full runs.
- Nobody pushes to `last-known-good` by hand, and no pull request targets it.
  Moving it starts no CI.
- Squash merges keep `main` linear, so `last-known-good` is always an ancestor
  of `main` (or equal to it). When the two are equal, `main` is good everywhere
  right now.
- A release is tagged only on a `main` commit whose own full run passed (0027).
  Today that's the version bump's own commit ([releasing](#releasing)), so
  `last-known-good` doesn't pick the release's commit; it shows whether `main`
  is in a state worth releasing. Cutting a release from it is
  [proposed](../design/proposals/last-known-good.md#pinning-a-release), not
  available yet.
- Neither a re-run nor a second run counts. A test that fails and then passes on
  the same commit, in the same run or another, is a flaky test
  ([0014](../../.decisions/0014-failing-check-is-evidence.md),
  [flaky tests](flaky-tests.md)), not a pass.

## The keeper's job

The keeper watches the full CI runs on `main`. Until it's set up, the maintainer
on duty does this by hand. Once it is, the keeper is a local child session of
the maintainers' coordinator session (a Copilot app session on the owner's Mac),
woken by the coordinator's hourly check, and it reports to the coordinator. It
acts only while that Mac and the app are running, so a run that fails overnight
is picked up at the next check. Moving `last-known-good` doesn't wait for it: a
small plain workflow fast-forwards the branch when a full run on `main` passes
([where the keeper runs](../design/proposals/last-known-good.md#where-the-keeper-runs)).

When a full run passes:

- Fast-forward `last-known-good` to that run's commit, if it descends from
  `last-known-good` and no other full run of the same commit failed.
- Report a failure as fixed to the coordinator if that run's commit is newer
  than every commit the failure was seen on (it contains them and is none of
  them), and no full run of that commit failed. A second run passing on the same
  failing commit fixes nothing. A flaky test's failure stays open until a fix
  lands.

When a full run fails its `ci-ok` (a report-only job, such as
`renderer-coverage`, doesn't count):

1. **Check it still matters.** Full runs can finish out of order. If
   `last-known-good` has moved past the failed commit (it contains it and points
   at a newer one), a newer commit has passed since: record the failure as
   possible flaky-test evidence, and stop. If `last-known-good` points at the
   failed commit itself, it matters: `last-known-good` can't move back, but its
   commit is no longer known good. Report it as below; no release is tagged on
   that commit, and `last-known-good` moves again only to a newer commit that
   passes.
2. **Attribute it.** The candidates are the merges between a baseline and the
   failed commit. The baseline is `last-known-good`, unless `last-known-good` is
   the failed commit itself; then it's the newest earlier commit whose full run
   passed with no failed one, usually where `last-known-good` stood before.
   Match each failed test to the files each merge changed; `ci-miss` already
   reports jobs a merged plan skipped. Name every candidate if it can't narrow
   to one. When there's no baseline, or the failed commit had passed before, the
   failure may be flaky or come from outside the code: say the attribution is
   unknown and give the evidence, rather than naming a merge.
3. **Report it and get a fix started.** Report the attributed failure to the
   coordinator: the merge, the failing tests, the evidence and the first commit
   that showed the failure. The coordinator tracks it: it adds the failure to an
   existing tracking issue, or files a new one only with text the owner
   approved. The keeper never files, edits or closes issues itself. Then assign
   a fixer: the merge's author, a maintainer, or a local session the keeper
   starts to write the fix. A fix merges like any other pull request, through
   the maintainers' clearing; when the coordinator tracks the failure in an
   issue, the fix pull request's own "Fixes" line closes it on merge.
4. **Bring open pull requests up to date** once the fix lands. Update the branch
   of each open pull request whose latest run failed the same way, so its next
   run includes the fix.
5. **Escalate a long red.** Once `main` has been red for two full runs with no
   fix in flight, propose reverting the merge to the coordinator. The revert is
   an ordinary pull request that goes through the same clearing, never
   automatically.

The keeper never pushes to `main`, merges a pull request, tags or approves a
release, files, edits or closes issues, or re-runs a failure until it passes.

## Fix forward; don't freeze

A red `main` is fixed forward with a following pull request, or reverted. It
isn't frozen. Other maintainers keep merging while a fix is under way, and while
a release is prepared: a release needs one good commit, not a quiet `main`
([releasing](releasing.md#cutting-a-release)).

## How often full runs happen

Full runs stay nightly for now. Rolling CI can come later, and we'll change this
as we learn.

**Now: the nightly run.** The keeper works from the full runs that already
happen: the nightly run, manual runs and a version bump's push. That costs
nothing extra. A break can sit on `main` for up to a day before anyone sees it.

**Later: rolling CI.** Start a new full run on `main`'s head whenever the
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
  - More runs mean more chances to hit a flaky test, which holds
    `last-known-good` back until it's fixed.
- How we'd try it: start a run only when `main`'s head has none, no full run is
  in progress and nothing is queued. Watch pull requests' queue times for a
  week, and compare how long breaks survive with the nightly-only weeks.

A fixed schedule, say every four hours, is the fallback if rolling runs crowd
out pull requests.

## Releasing

[Releasing](releasing.md#cutting-a-release) describes how a release is cut
today, and `last-known-good` doesn't change it: the version bump merges into
`main`, and the tag goes on the bump's own commit once that commit's full run
passes. Use the last known good commit (the branch, or the commit you found by
hand until it exists) as a check before opening the version pull request: if
`main` has failed full runs since it, fix those first, or the bump's own full
run is likely to fail too.

Cutting the release from the last known good commit instead, so that its code
and its approved notes are pinned together and later merges can't change either,
is proposed in
[pinning a release](../design/proposals/last-known-good.md#pinning-a-release).
It needs changes to `tools version`, the `release-fragments` gate and the
release approval that haven't been made, so don't release that way yet.
