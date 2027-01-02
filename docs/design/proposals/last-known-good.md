# Proposal: moving `last-known-good`, and pinning a release

Status: **in progress**. Moving the branch and the release cut are implemented:
the nightly workflow that says when the branch can move and gives the command
that moves it, `tools version --at`, the release set on a version commit, the
release approval's acceptance of that set when its cut is known good, the
`release-fragments` rule for a merge back, the merge settings, and
[releasing](../../maintainers/releasing.md#cutting-a-release) and
[merging](../../maintainers/merging.md) to match. `tools version --from` and
`--tag`'s fragment check, and the rest of the release approval's check (the
tagged commit on `main`'s history, and no failed run of it) aren't yet.
[The `last-known-good` branch](../../maintainers/last-known-good.md) says what
the branch is and how to use it. This proposal designs two parts it leaves open:

1. [Moving the branch](#moving-the-branch): after each nightly full run on
   `main` whose commit is known good, a small plain workflow gives the command
   that fast-forwards it, and a maintainer or their automation runs it.
2. [Pinning a release](#pinning-a-release): once a release's notes are approved,
   what ships is exactly that code with exactly those notes, while other
   maintainers keep merging.

## Settled decisions this touches

- [0203](../../../.decisions/0203-ci-job-projects-own-commit.md), a CI job
  projects only the commit it checked out: unchanged. The workflow that moves
  the branch reads CI runs and artifacts. It never extracts or projects a
  commit. The release cut's own full run checks out that commit.
- [AGENTS.md](../../../AGENTS.md), a failing check is evidence: a commit that
  any run failed on, full or not, never moves `last-known-good`, whatever passes
  later, and a re-run that passes doesn't count.
- [0226](../../../.decisions/0226-merge-on-own-checks.md), no merge queue: the
  branch leaves it unchanged. Pull requests still merge on their own checks with
  no queue, `main` may be red, and a release is still cut only from a commit
  known to be good. The recommended release flow does make one exception to the
  squash merges of [merging](../../maintainers/merging.md): the version pull
  request merges with a merge commit, so its version commit, and the tag on it,
  stay on `main`'s history. And it changes which run a release is tagged on:
  today a release is tagged on a `main` commit whose full run passed after the
  commit landed, but here the cut's full run passed before the cut, and `V`, the
  bump alone, passes the release set on the release branch before it reaches
  `main`; the merge commit that lands it isn't tagged.
  [Releasing](../../maintainers/releasing.md#cutting-a-release) and
  [merging](../../maintainers/merging.md) hold both. CI's scope is unchanged:
  pull requests keep running Linux and Chromium plus what their files reach
  ([what CI runs](../../../CONTRIBUTING.md#what-ci-runs)).

## The problem

### Evidence from December 2026

Three merges on December 26 broke Windows:

| Merged                                                                | What broke on Windows                                                 | Fix                                                          |
| --------------------------------------------------------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------ |
| [#1845](https://github.com/githubnext/projections/pull/1845) at 11:07 | The Java SDK's `GitObjectsTest` couldn't delete Git's read-only files | [#1858](https://github.com/githubnext/projections/pull/1858) |
| [#1846](https://github.com/githubnext/projections/pull/1846) at 14:28 | `django-migrations`' pinned diagnostics differed in line endings      | [#1859](https://github.com/githubnext/projections/pull/1859) |
| [#1772](https://github.com/githubnext/projections/pull/1772) at 17:24 | `swift-public-api`'s symbol graph locations and a test on Windows     | [#1860](https://github.com/githubnext/projections/pull/1860) |

Times are UTC. All three merged after that day's nightly run (06:26 UTC), so no
full run saw them. They showed up in other pull requests instead: unrelated pull
requests whose plans ran Windows went red.
[#1858](https://github.com/githubnext/projections/pull/1858) names two,
[#1695](https://github.com/githubnext/projections/pull/1695) and
[#1711](https://github.com/githubnext/projections/pull/1711). Each break was
found by whoever happened to hit it. The nightly run had already failed six days
in a row, each time on something different:

| Nightly run (06:00 to 06:35 UTC)                                                  | Failed jobs                                          |
| --------------------------------------------------------------------------------- | ---------------------------------------------------- |
| [December 21](https://github.com/githubnext/projections/actions/runs/50744061749) | `public-product` Rust on Linux and macOS             |
| [December 22](https://github.com/githubnext/projections/actions/runs/50990498997) | The renderer harness in WebKit on mobile, two shards |
| [December 23](https://github.com/githubnext/projections/actions/runs/51266073790) | `windows (0)` and one harness shard in Chromium      |
| [December 24](https://github.com/githubnext/projections/actions/runs/51526747981) | The renderer harness in WebKit, five shards          |
| [December 25](https://github.com/githubnext/projections/actions/runs/51739661865) | `public-product (macos-latest, Node)`                |
| [December 26](https://github.com/githubnext/projections/actions/runs/51909044985) | `public-product (macos-latest, Node)`                |

Nobody tracked which commit was last good everywhere, so no recent commit was
known to be releasable.
[The `last-known-good` branch](../../maintainers/last-known-good.md) records
that commit; this proposal says when to move it, and how.

Releases have a second problem. A version pull request folds the changelog
fragments that have merged into one section, and a maintainer approves it. Today
the `release-fragments` gate then fails if any pull request with a fragment
merges before the version pull request does: the maintainer folds again, and the
approver reviews the notes again. What the release ships is whatever `main`
holds when the version commit lands, including changes merged after the
approval. So in practice merges pause while a version pull request is open. They
did for v0.13.0, and they are paused now until v0.14.0 lands. That pause is a
freeze in all but name, and with more maintainers merging it gets harder to
hold.

## Moving the branch

### What runs

A small plain GitHub Actions workflow,
[`last-known-good.yml`](../../../.github/workflows/last-known-good.yml), decides
whether the branch moves. It runs when the nightly full run on `main` finishes,
and when that run's commit is known good and ahead of the branch, its job
summary gives the command that creates or fast-forwards `last-known-good` there.
A maintainer, or their automation, runs it with a `gh` token that has the
`workflow` scope. No agent or model is involved: the decision is a pure rule,
and the workflow holds no credential that can write a ref.

| Trigger                                                                                     | What it does                                                                                                                                |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `workflow_run` of the Projections workflow (`ci.yml`), `completed`, on `main`, a `schedule` | When the nightly's commit is known good and ahead of the branch, fast-forward `last-known-good` to it, or create the branch the first time. |

Nightly runs only, for now. Other runs of the commit still count against it when
they fail, and a manual run or a version bump's full push can make a commit
known good for `tools version --at`, which reads the same rule.

### The rules

The workflow takes no input from a model, from logs or from issue text. Its
script (`tools/scripts/last-known-good.mjs`) and `tools version --at` share one
rule (`tools/cli/src/lib/last-known-good.ts`). A commit is known good when a
full run of it passed and no run of it, full or not, failed in any attempt:

- It reads every run of the Projections workflow on the commit except pull
  requests', and each run's jobs across all attempts (`jobs?filter=all`): a
  re-run keeps its run ID, and a run listing shows only the latest attempt.
- A job that failed, timed out or was cancelled in any attempt fails the commit,
  whatever passed later. A run still in progress can't make the commit good, but
  a job it already failed counts.
- `ci-ok` and `ci-miss` only summarize, `renderer-coverage` only reports, and
  `advisories` checks the whole lockfile against advisories published since, so
  it says nothing about the commit's own code: they don't count either way. The
  plan's job, `changes`, must succeed.
- A run is full when it's a nightly or manual run, or a push whose `ci-plan`
  artifact ran everything.

Then, if the commit is on `main` and ahead of the branch, the summary gives the
command. Run with `MOVE=1`, the same script checks the rule again, then creates
the branch at the commit or fast-forwards it through the REST API with
`force: false`, so GitHub refuses anything but a fast-forward. A commit that
isn't ahead of the branch leaves it where it is.

### Identity and permissions

The workflow's job uses its `GITHUB_TOKEN` (`github-actions[bot]`) with
`actions: read`, for the runs, their jobs and the `ci-plan` artifacts, and
`contents: read`, for `main`'s checkout and the branch's ref. It can't write a
ref. A move that brings in changes to `.github/workflows/` can need the
`workflows` permission, which `GITHUB_TOKEN` can't be given, and a GitHub App
with it would be the most powerful credential the repository stores. So the
workflow stores none: a maintainer, or their automation, moves the branch with a
`gh` token that has the `workflow` scope. It runs only on `main`'s nightly runs,
never on a fork's pull request, so no fork code runs in its context, and it
reads nothing a pull request author writes.

The branch's ruleset blocks deletion and non-fast-forward updates for everyone,
with no bypass actors. A move is a push, but it starts no CI: every workflow's
`push` trigger names its branches (`main`, `release/*`) or tags, never
`last-known-good`, and the commit's runs already happened on `main`.

### Cost

Standard GitHub-hosted runners cost no money on a public repository
([Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)).
The workflow's job takes seconds, once a night, and the workflow lockfile check
covers it like any other.

## Pinning a release

### What has to hold

- Once a release's notes are approved, what ships is exactly the code those
  notes describe, and the notes don't change.
- Nobody pauses merging. Other maintainers merge whenever they like.
- If something new must go in, the approver reviews only what was added.
- The tag stays on `main`'s history: a commit whose own full run passed
  ([merging](../../maintainers/merging.md)), which a repository that pins this
  one to a release tag also needs.

### Recommendation: cut from a known-good commit, merge with a merge commit

1. **Cut.** Pick the commit `last-known-good` points at, or any `main` commit
   whose own full run passed, and run
   `npm run tools -- version 0.14.0 --at <cut>` (a new option). It refuses a cut
   whose own full run didn't pass, then branches `release/0.14.0` from it and
   folds exactly the fragments the cut holds. The result is one version commit,
   `V`, whose parent is the cut.
2. **Approve.** Open the version pull request from that branch. The approver
   reviews and approves the notes at `V`. Merges to `main` carry on; they can't
   change `V`.
3. **Prove `V`.** Push the branch: a version commit that is the bump alone runs
   the release set, the checks that could catch what the bump changes; anything
   else on a release branch runs everything.
4. **Merge with a merge commit.** Once `V`'s run passes, merge the version pull
   request into `main` with "Create a merge commit", not squash. `V` is then on
   `main`'s history, unchanged. Fragments that merged after the cut stay in
   `changelog.d/` for the next release.
5. **Tag `V`**, by its full commit ID, as today. The Release workflow and the
   approval in the `release` environment are unchanged.

What ships is `V`: the cut's code with the approved notes, by construction. A
merge after the approval can't reach it.

If the merge conflicts, which can happen in a lockfile when a dependency changed
on `main` after the cut, merge `main` into the release branch. Its head moves
past `V`, but `V` stays its ancestor, so tag `V`, not the head.

If something must go into the release after approval, such as a fix for `V`'s
failing run, fix it on `main` and cut again from a newer good commit. Folding
from fragments again would lose the wording the approver edited in the first
section, so the new cut carries it over:
`npm run tools -- version 0.14.0 --at <new cut> --from <old V>` (a new option)
keeps the old section as approved and folds only the fragments the old version
commit didn't fold. The approver then reviews every difference from the approved
section, `git diff <old V> <new V> -- CHANGELOG.md`. A newer cut isn't always
additive, though: `main` may have reverted a change and deleted its fragment
since the first cut. So `--from` also lists every fragment the old version
commit folded that is gone or changed at the new cut, and the approver
reconciles the carried-over entries with the new cut (removing or rewording
them) before approving again.

### What changes

- **Which fragments a release folded.** Git already records it: the version
  commit deletes exactly the fragments it folded, so they are
  `git diff --diff-filter=D --name-only <cut> <V> -- changelog.d/`. The rules
  below use that list, not the section's text: an entry may credit no pull
  request (`credit: none`), and an intro fragment credits none.
- **`tools/cli/src/lib/release-fragments.ts` and the `release-fragments` gate
  (`releaseFragmentsPlan` in `tools/cli/src/lib/gates.ts`).** Today a version
  change fails for any fragment left in `changelog.d/`. The new rule: a version
  change fails for a leftover fragment only if it was in the cut: the version
  commit folded it, or left it unfolded. Fragments that merged after the cut
  belong to the next release, and pass. On a merge (the merge-back pull
  request's merge commit, or its merge commit on `main`), the gate finds the
  release side's version commit: the oldest commit on the second parent's
  first-parent chain, since the sides met, that changes the release version. The
  fragments it folded are those it deleted from `changelog.d/` itself, so a
  merge of `main` into the release branch that brings one back doesn't hide it,
  and any fragment still in the version commit is one it left unfolded. A
  version commit that folded nothing still merges back. A merge with no version
  commit on either side, and any change with one parent (`V` itself, or a
  version pull request squash-merged by mistake), keeps today's strict rule. The
  CI job deepens its two-commit checkout until it has the version commit's
  parent, only when the merge changes the root `Cargo.toml`.
- **`tools version --at <commit>`**, a new option for the cut, so the maintainer
  doesn't have to branch from the right commit by hand. It reads every run of
  the Projections workflow on the commit except pull requests', and every
  attempt of each (through `gh`), and refuses the commit unless a full run of it
  passed on its first attempt and no run of it, full or smoke, failed in any
  attempt: the same rule that moves `last-known-good`. Then it creates
  `release/<version>` at that commit and makes the version commit there, as
  `tools version <version>` does today. Without `--at`, `tools version` works on
  the current branch as it does now.
- **`tools version --from <commit>`**, a new option for cutting again: it starts
  the section from that version commit's approved section, rather than from the
  fragments, and folds only the fragments at the new cut that it didn't fold. It
  still deletes every fragment at the new cut, so `--tag`'s check below holds. A
  fragment the old commit folded but that changed on `main` since keeps its
  approved entry; `tools version` prints the change, and the approver decides
  whether to fold it into the wording before approving again. A fragment the old
  commit folded that's gone at the new cut (a revert deleted it, say) also keeps
  its entry until someone removes it: `tools version` lists each one, and the
  approver reconciles those entries with the new cut before approving again.
- **`tools version --tag`**, which the release's inputs job runs: also fails if
  `changelog.d/` at the tagged commit holds any fragment, so every fragment the
  cut held is in the tag's notes. It still only reads files.
- **`.github/workflows/release-approval.yml`**: one new check, before
  publishing, that the tagged commit is a cut's version commit:
  - no run of the tagged commit, full or smoke (pull requests' runs aside, which
    test a merge commit), failed in any attempt, and a full run of it passed on
    its first attempt, so a commit a later run failed on can't publish;
  - the tagged commit itself is on `main`'s history (`compare/main...<tag>` is
    `identical` or `behind`), so a version commit whose pull request hasn't
    merged can't publish;
  - its first parent (the cut) is on `main` too, and is known good by the rule
    `tools version --at` checks: a full run of it passed on its first attempt,
    and no run of it, full or smoke, failed in any attempt. This reads the cut's
    own runs rather than asking whether `last-known-good` contains it: a cut
    proved by a manual run while later merges keep `main` red is still a good
    cut, though the branch can't reach it;
  - it differs from the cut only as `tools version <version>` makes it: running
    that at the cut gives the same files, except `CHANGELOG.md`, where the
    approver may have edited the new section's wording. That covers every file
    the command writes (manifests, lockfiles, the version-pinned links in
    `docs/agents/`, the folded fragments), without a list to keep up.

  The existing check, that the tagged commit has a full run that passed, stays.
  Step 3's manual run is that run.

- **`.github/workflows/ci.yml`: unchanged.** It still runs on pushes to `main`,
  pull requests, manual runs and the nightly schedule. The merge commit's push
  changes the root `Cargo.toml`, so it runs everything, which also lets
  `last-known-good` advance past the release.
- **`.github/workflows/release.yml`: unchanged.** It still runs on version tags.
- **The "Release tags" rulesets: unchanged.** Maintainers still create `v*.*.*`
  tags, and nobody moves or deletes them.
- **The repository's merge settings.** Allow merge commits, and add `merge` to
  the `main` ruleset's allowed merge methods. Squash stays the default, and only
  version pull requests use a merge commit. GitHub can't restrict a merge method
  to some pull requests, so the `release-fragments` job on `main`'s push also
  warns about a merge commit whose release branch holds no version commit, found
  the same way as for the `release-fragments` rule.
- **[Releasing](../../maintainers/releasing.md#cutting-a-release)**: the steps
  above replace "Cutting a release" steps 1 to 3, and the advice to merge the
  version pull request quickly goes away.

### Alternatives

- **A version pull request that merges only if `main` hasn't moved since the
  approval**, with re-approval of the added entries otherwise. It pins the code,
  but with several maintainers merging, the version pull request keeps losing
  the race, which is a freeze again. It also costs a full run per attempt.
- **A release branch whose version commit is tagged off `main`, then
  squash-merged back** with a gate that knows the cut. It pins code and notes
  the same way, but the tag is never on `main`'s history. That changes
  [merging](../../maintainers/merging.md)'s rule that a release is tagged on a
  `main` commit, `last-known-good` would never contain a release, and a
  repository that requires its pin of a release to be on `main` would have to
  change its rule. The recommendation gets the same pinning with a narrower
  exception to squash merges: one merge commit per release.
- **Today's flow, folding again whenever a fragment merges.** The notes change
  after the approval, the approver reviews them again, and in practice merges
  pause. That's the problem.
- **Building the notes at tag time, from the tag's fragments.** The approver
  could approve a preview, but the code still ships from whatever `main` holds
  when the version commit lands, so it pins nothing.

## Rejected topologies

- **`main` always green, with `develop` as the working branch.** Logically the
  same as `last-known-good` with the names swapped. GitHub's default branch
  decides what pull requests target and what the front page shows, and the open
  pull requests, CI triggers, rulesets, contributing guide, agents' instructions
  and a pinning repository's rules all key on `main`. Renaming costs far more
  and gains nothing.
- **A long-lived release branch per version line.** Every fix lands twice. The
  cut above is short-lived: it holds one version commit and merges back.
- **A merge queue.** Rejected in
  [0226](../../../.decisions/0226-merge-on-own-checks.md) for its cost.

## Migration

### This repository

- [x] Add `last-known-good.yml` (the nightly check above), whose summary gives
      the command that creates the branch on the first good nightly and
      fast-forwards it after.
- [x] A ruleset for `refs/heads/last-known-good` that blocks deletion and
      non-fast-forward updates, with no bypass actors (an admin created it).
- [x] Limit `copilot-setup-steps.yml`'s `push` trigger to `main`. It was the
      only workflow whose `push` trigger had no branch filter, so moving
      `last-known-good` past a change to it would have started its run.
- [x] For pinning a release: [merging](../../maintainers/merging.md) and
      [releasing](../../maintainers/releasing.md#cutting-a-release) say how it
      works; the `release-fragments` rule; `tools version --at`; the release set
      on a version commit, and full CI on any other push to a `release/*`
      branch; the release approval accepting a version commit's release set when
      its cut is known good; the merge settings (merge commits allowed, and
      `merge` in the `main` ruleset's methods), with a check on `main` that
      fails any merge commit that isn't a release branch's; and
      [releasing](../../maintainers/releasing.md#cutting-a-release).
- [ ] The rest of [what changes](#what-changes): `tools version --from` and
      `--tag`'s fragment check, and the rest of the `release-approval.yml`
      check: the tagged commit on `main`'s history, and no failed run of it.
- [ ] Update
      [the `last-known-good` branch](../../maintainers/last-known-good.md) as
      each part lands.

### A repository that embeds this one

- [ ] Its rule that a pin is on this repository's `main` still holds:
      `last-known-good` and every release tag are on `main`'s history.
- [ ] Its release checklist: cut from `last-known-good` (with
      `tools version --at`), approve the notes on the version pull request,
      merge it with a merge commit, then tag the version commit.

### Rollback

Delete `last-known-good.yml`, the `last-known-good` branch and its ruleset.
Restore squash-only merges and the strict `release-fragments` rule, and
[merging](../../maintainers/merging.md) with them. Nothing else depends on them.

## Settled questions

1. **How often full runs happen.** Nightly for now; starting a full run whenever
   the runners are free (rolling CI) can come later.
2. **A long red `main`.** Once `main` has been red for two full runs with no fix
   in flight, a revert of the merge is proposed. The revert is an ordinary pull
   request that merges like any other, never automatically.
3. **A helper for the cut.** `tools version` takes `--at <commit>` and refuses a
   commit whose own full run didn't pass (see [what changes](#what-changes)).
4. **The branch's name.** `last-known-good`, because it says what the branch is
   and uses no color for meaning. Chromium's `lkgr` ("last known good revision")
   is the precedent. Earlier drafts called it `stable`, which collides with
   "stable release" and Rust's stable toolchain; `green` was ruled out for using
   a color.
