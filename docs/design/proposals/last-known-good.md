# Proposal: running the keeper, and pinning a release

Status: **proposed**. Nothing here is implemented. The
[`last-known-good` branch and keeper procedure](../../maintainers/last-known-good.md)
is how we work now, run by hand. This proposal designs the two parts it leaves
open:

1. [Where the keeper runs](#where-the-keeper-runs): a local child session of the
   maintainers' coordinator session, with `last-known-good`'s fast-forward done
   by a small plain workflow.
2. [Pinning a release](#pinning-a-release): once the owner approves a release's
   notes, what ships is exactly that code with exactly those notes, while other
   maintainers keep merging.

## Settled decisions this touches

- [0003](../../../.decisions/0003-ci-job-projects-own-commit.md), a CI job
  projects only the commit it checked out: unchanged. The keeper reads CI runs,
  logs and diffs. It never extracts or projects a commit. The release cut's own
  full run checks out that commit.
- [0014](../../../.decisions/0014-failing-check-is-evidence.md), a failing check
  is evidence: the keeper never re-runs a failure until it passes, and a commit
  that any full run failed on never moves `last-known-good`, whatever passes
  later.
- [0027](../../../.decisions/0027-no-merge-queue.md), no merge queue: the keeper
  leaves it unchanged. Pull requests still merge on their own checks with no
  queue, `main` may be red, and a release is still tagged only on a `main`
  commit whose own full run passed. The recommended release flow does make one
  exception to 0027's squash merges: the version pull request merges with a
  merge commit, so its version commit, and the tag on it, stay on `main`'s
  history. That exception needs a record, which supersedes 0027 and restates the
  rest of it unchanged, in the pull request that adopts the flow.
- [0051](../../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md),
  CI scope: unchanged. Pull requests keep running Linux and Chromium plus what
  their files reach.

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

Nobody owned those failures, so nobody attributed them. The
[procedure](../../maintainers/last-known-good.md#the-keepers-job) gives them an
owner. Doing that by hand every day is the cost this proposal removes.

Releases have a second problem. A version pull request folds the changelog
fragments that have merged into one section, and the owner approves it. Today
the `release-fragments` gate then fails if any pull request with a fragment
merges before the version pull request does: the maintainer folds again, and the
owner reviews the notes again. What the release ships is whatever `main` holds
when the version commit lands, including changes merged after the approval. So
in practice merges pause while a version pull request is open. They did for
v0.13.0, and they are paused now until v0.14.0 lands. That pause is a freeze in
all but name, and with more maintainers merging it gets harder to hold.

## Where the keeper runs

### Recommendation

Split the keeper's work in two:

- **The keeper itself: a local child session of the maintainers' coordinator
  session.** The coordinator is a Copilot app session on the owner's Mac, and
  its hourly check wakes the keeper. The keeper does everything that needs
  judgment, and the writes that follow from it: reading a failed full run's
  logs, attributing the failure to a merge, starting local sessions to write
  fixes, updating open pull requests' branches once a fix lands, and escalating
  a long red. It reports each attributed failure to the coordinator, which
  tracks it: the coordinator adds it to an existing tracking issue, or files a
  new one only with text the owner approved. The keeper never files, edits or
  closes issues itself.
- **Moving `last-known-good`: a small plain GitHub Actions workflow,
  `last-known-good.yml`.** It runs when a full run on `main` finishes, and
  fast-forwards `last-known-good` if the run passed. No agent and no model is
  involved. Moving `last-known-good` is a pure rule, so it shouldn't wait for a
  Mac to be awake, and the credentials that can push to a protected branch stay
  in Actions rather than on a laptop.

The tradeoff: the keeper acts only while the owner's Mac and the Copilot app are
running. A full run that fails overnight is picked up at the next hourly check
after the Mac wakes, not when it fails. `last-known-good` keeps moving on green
runs either way, and a red `main` waiting a few hours for attention is the same
exposure the nightly run already accepts
([0051](../../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md)).

### Triggers

| What                  | Trigger                                                                       | What it does                                                                                                                                                                                                                                                                                                                          |
| --------------------- | ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The nightly           | `schedule`, daily (06:00 UTC), on `main`                                      | Produces the full run the keeper mostly works from. Manual runs and a version bump's push are full runs too.                                                                                                                                                                                                                          |
| `last-known-good.yml` | `workflow_run` of the Projections workflow (`ci.yml`), `completed`, on `main` | On a passing full run that meets the rules below, fast-forward `last-known-good`. Anything else (a smoke run, a failure) is a no-op.                                                                                                                                                                                                  |
| The keeper            | The coordinator's hourly check                                                | Look at every full run on `main` that finished since its last check. On a failure that still matters: attribute it, report it to the coordinator and start a fix. On a pass: report the failures it fixes and update open pull requests' branches. Propose a revert once `main` has been red for two full runs with no fix in flight. |

The coordinator's check wakes the keeper only when there's something to look at:
a full run on `main` that finished since the last check, or a failure it
reported that isn't fixed yet. A green, quiet hour costs nothing. Full runs stay
nightly for now. If
[rolling CI](../../maintainers/last-known-good.md#how-often-full-runs-happen)
comes later, the keeper's check is also where it would start a full run.

### What stays deterministic

**Moving `last-known-good`** takes no input from a model, from logs or from
issue text. On a completed run of the Projections workflow,
`last-known-good.yml` checks that its `ci-plan` artifact ran everything, its
`ci-ok` passed, it's `run_attempt` 1, and its commit is on `main` and descends
from `last-known-good`. It also checks every other full run of the same commit,
by its ID: `run_attempt` counts attempts of one run, so a new nightly or manual
run of a commit that failed before starts at 1 again. If any full run of the
commit failed, it doesn't move `last-known-good`. Then it pushes that commit to
`last-known-good` without force, so Git refuses anything but a fast-forward.

Everything else is the keeper's, following the
[procedure](../../maintainers/last-known-good.md#the-keepers-job). Its decisions
that a rule settles still rest on data it fetches, not on text: whether a
failure still matters, and whether a pass fixes it, come from the runs and
commits themselves (through `gh`), never from an issue's body or comments. The
keeper reports a failure as fixed only if a passing full run's commit is newer
than every commit the failure was seen on (it contains them and is none of
them), no full run of that commit failed, and the coordinator hasn't marked the
failure flaky. Runs can finish out of order, so a pass on a commit between two
failures, or a second pass on a failing commit, fixes nothing. Branch updates go
only to open pull requests from this repository (not forks) whose latest
Projections run failed in one of the jobs the failure named, through the REST
`update-branch` endpoint; a pull request that failed for its own reasons is left
alone.

### Identity and permissions

| Who                                        | Acts as               | Permissions                                                                                                                        | Used for                                                                                                                |
| ------------------------------------------ | --------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `last-known-good.yml`'s GitHub App         | `<app>[bot]`          | Contents write only. **Not** workflows, issues or pull requests. Its key lives in an environment restricted to the default branch. | Pushing `last-known-good`, as the only bypass actor on its ruleset.                                                     |
| `last-known-good.yml`'s `GITHUB_TOKEN`     | `github-actions[bot]` | Actions read, contents read                                                                                                        | Reading runs and the `ci-plan` artifact.                                                                                |
| The keeper, and the fix sessions it starts | The owner             | The owner's local `gh`                                                                                                             | Reading runs, logs and diffs; opening fix pull requests; updating branches. No issues: the coordinator tracks failures. |

What the keeper doesn't do, whatever its credentials allow:

- It never pushes to `main` or `last-known-good`, merges a pull request, tags or
  approves a release, or re-runs a failure until it passes.
- It never files, edits or closes issues. The coordinator tracks failures, and a
  tracking issue closes only through a fix pull request's own "Fixes" line when
  it merges.
- It reports to the coordinator: what failed, what it attributed it to, and
  which fixes it started. The owner sees that in the coordinator session.
- It proposes a revert, never makes one by itself. Once `main` has been red for
  two full runs with no fix in flight, it proposes reverting the merge to the
  coordinator; the revert is an ordinary pull request that goes through the same
  clearing as any other.
- Its fixes are written by local sessions it starts, and their pull requests
  merge the way any other does: through the maintainers' existing clearing
  process, on their own checks
  ([0027](../../../.decisions/0027-no-merge-queue.md)).

Because the keeper acts as the owner, its branch updates and pull requests carry
the owner's name, and the CI they start runs without waiting for approval, as
for any maintainer. No personal token or App credential sits on the Mac beyond
the owner's own `gh` login.

### Reading untrusted text in a public repository

The exposure is much smaller than an agent on GitHub would have: nothing public
starts the keeper. No pull request, issue, comment or push triggers it; only the
coordinator's timer does, on the owner's machine.

It still reads text anyone can influence: pull request titles and bodies, commit
messages, test output in CI logs, and comments on the tracking issues. So the
design still assumes that text can carry planted instructions:

- **Rules rest on data, not text.** Moving `last-known-good` is the workflow's,
  and the keeper's own rule-based decisions come from runs and commits it
  fetches, as above.
- **What it's told never to do**, as above: no pushes to `main` or
  `last-known-good`, no merges, tags, release approvals or re-runs.
- **No outside code runs.** The keeper and its fix sessions work on `main` and
  their own branches. They never check out or run a fork's pull request.
- **The limits above are the keeper's brief, not an enforced boundary.** The
  keeper and its fix sessions run with the owner's `gh` login on the owner's
  Mac, so a steered keeper could in principle do anything those allow: merge or
  close pull requests, push to branches the owner can push to, edit issues, or
  read local files and credentials and send them out in a comment or a pull
  request. A report or a review only catches that afterward.
- **The worst case, then,** is an action with the owner's full permissions. What
  makes it unlikely is that nothing public starts the keeper, and that it reads
  CI logs and pull request text only for the failures it's attributing. What
  would bound it is a narrower credential: a fine-grained token for the keeper
  alone, scoped to this repository with only the permissions its steps need and
  no administration or workflows, used instead of the owner's login. That's
  worth adding before the keeper runs unattended for long.

### Cost

- **Runners.** Standard GitHub-hosted runners cost no money on a public
  repository
  ([Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)).
  `last-known-good.yml`'s job takes seconds, once per full run.
- **Model.** The keeper runs in the owner's Copilot app, so its model use is the
  owner's Copilot, not the organization's Actions. It works only when there's a
  finished full run or an unfixed failure to look at: with the nightly run,
  about one short session a day, and a longer one with a fix on a red day.
- **Upkeep.** `last-known-good.yml` is a plain workflow, covered by the workflow
  lockfile check like any other. The keeper's brief is the
  [procedure](../../maintainers/last-known-good.md); changing how it works is a
  change to that page.

### The other options

| Where                                             | Notices a failure by itself | Acts as                    | Needs a machine awake       | Why not                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------------------------------- | --------------------------- | -------------------------- | --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **An agentic workflow on GitHub** (gh-aw)         | Yes, from `workflow_run`    | A bot                      | No                          | It would react within minutes, at any hour. But it's an agent that public events lead to, in a public repository, so it needs read-only agent jobs, narrow safe outputs, threat detection and a firewall ([safe outputs](https://github.github.com/gh-aw/reference/safe-outputs/), [threat detection](https://github.github.com/gh-aw/reference/threat-detection/)), plus a dispatching workflow, an App and a compiled lock file to maintain. Its fixes would come from a model with no maintainer nearby, and handing a larger fix to Copilot coding agent needs a user's fine-grained token ([Copilot cloud agent outputs](https://github.github.com/gh-aw/reference/copilot-cloud-agent/)). A local keeper gets the judgment without any of that, at the cost of waiting for the Mac. |
| **Copilot coding agent, assigned an issue**       | No                          | Copilot, with the assigner | No                          | A good fixer, not a watcher: it works on one branch per task and doesn't update other pull requests ([risks and mitigations](https://docs.github.com/en/copilot/concepts/security-governance-and-network-settings/risks-and-mitigations)). Assigning it programmatically needs a user's token.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| **Cloud agent sessions started by a coordinator** | No                          | The user who started it    | If the coordinator is local | The same agent as above; something else still has to notice the failure ([agent tasks API](https://docs.github.com/en/rest/agent-tasks/agent-tasks#start-a-task)). An ongoing owner should be local.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| **Copilot automations**                           | Possibly                    | Copilot                    | No                          | Documented for private and internal repositories only ([availability](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-automations#availability-and-permissions)).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| **A plain workflow alone, no agent**              | Yes                         | A bot                      | No                          | Moves `last-known-good` well, but can't attribute a failure or write a fix. It's the fast-forward half of the recommendation.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

## Pinning a release

### What has to hold

- Once the owner approves a release's notes, what ships is exactly the code
  those notes describe, and the notes don't change.
- Nobody pauses merging. Other maintainers merge whenever they like.
- If something new must go in, the owner reviews only what was added.
- The tag stays on `main`'s history: a commit whose own full run passed (0027),
  which a repository that pins this one to a release tag also needs.

### Recommendation: cut from a known-good commit, merge with a merge commit

1. **Cut.** Pick the commit `last-known-good` points at, or any `main` commit
   whose own full run passed, and run
   `npm run tools -- version 0.14.0 --at <cut>` (a new option). It refuses a cut
   whose own full run didn't pass, then branches `release/0.14.0` from it and
   folds exactly the fragments the cut holds. The result is one version commit,
   `V`, whose parent is the cut.
2. **Approve.** Open the version pull request from that branch. The owner
   reviews and approves the notes at `V`. Merges to `main` carry on; they can't
   change `V`.
3. **Prove `V`.** Start a full run on the branch while its head is `V`:
   `gh workflow run ci.yml --ref release/0.14.0`. A manual run runs everything
   (0051).
4. **Merge with a merge commit.** Once `V`'s run passes, merge the version pull
   request into `main` with "Create a merge commit", not squash. `V` is then on
   `main`'s history, unchanged. Fragments that merged after the cut stay in
   `changelog.d/` for the next release.
5. **Tag `V`**, by its full commit ID, as today. The Release workflow and the
   owner's approval in the `release` environment are unchanged.

What ships is `V`: the cut's code with the approved notes, by construction. A
merge after the approval can't reach it.

If the merge conflicts, which can happen in a lockfile when a dependency changed
on `main` after the cut, merge `main` into the release branch. Its head moves
past `V`, but `V` stays its ancestor, so tag `V`, not the head.

If something must go into the release after approval, such as a fix for `V`'s
failing run, fix it on `main` and cut again from a newer good commit. Folding
from fragments again would lose the wording the owner edited in the first
section, so the new cut carries it over:
`npm run tools -- version 0.14.0 --at <new cut> --from <old V>` (a new option)
keeps the old section as approved and folds only the fragments the old version
commit didn't fold. The owner then reviews every difference from the approved
section, `git diff <old V> <new V> -- CHANGELOG.md`, which should be the added
entries alone.

### What changes

- **Which fragments a release folded.** Git already records it: the version
  commit deletes exactly the fragments it folded, so they are
  `git diff --diff-filter=D --name-only <cut> <V> -- changelog.d/`. The rules
  below use that list, not the section's text: an entry may credit no pull
  request (`credit: none`), and an intro fragment credits none.
- **`tools/cli/src/lib/release-fragments.ts` and the `release-fragments` gate
  (`releaseFragmentsPlan` in `tools/cli/src/lib/gates.ts`).** Today a version
  change fails for any fragment left in `changelog.d/`. The new rule: a version
  change fails for a leftover fragment only if the version commit folded a
  fragment at the same path. Fragments that merged after the cut belong to the
  next release, and pass. The gate finds the version commit by walking the
  release branch's first-parent chain (from the merge commit's second parent on
  `main`, or from the pull request's head) back to the commit whose change from
  its own first parent changes the release version. The walk stops at commits
  already on `main` (the merge commit's first parent, or the pull request's
  base), so an ordinary branch, whose history holds earlier releases' version
  commits, finds none. A merge of `main` into the release branch to resolve a
  conflict doesn't hide it: that merge's first parent is still `V`. The cut is
  `V`'s first parent. The CI job fetches that chain rather than a depth of two.
  At `V` itself, nothing is left over, as today.
- **`tools version --at <commit>`**, a new option for the cut, so the maintainer
  doesn't have to branch from the right commit by hand. It reads the commit's
  full runs of the Projections workflow (through `gh`) and refuses the commit
  unless one passed and none failed: the same rule `last-known-good` and the
  release approval use. Then it creates `release/<version>` at that commit and
  makes the version commit there, as `tools version <version>` does today.
  Without `--at`, `tools version` works on the current branch as it does now.
- **`tools version --from <commit>`**, a new option for cutting again: it starts
  the section from that version commit's approved section, rather than from the
  fragments, and folds only the fragments at the new cut that it didn't fold. It
  still deletes every fragment at the new cut, so `--tag`'s check below holds. A
  fragment the old commit folded but that changed on `main` since keeps its
  approved entry; `tools version` prints the change, and the owner decides
  whether to fold it into the wording before approving again.
- **`tools version --tag`**, which the release's inputs job runs: also fails if
  `changelog.d/` at the tagged commit holds any fragment, so every fragment the
  cut held is in the tag's notes. It still only reads files.
- **`.github/workflows/release-approval.yml`**: one new check, before
  publishing, that the tagged commit is a cut's version commit:
  - no full run of the tagged commit failed, so a commit that `last-known-good`
    points at but that a later run failed on can't publish;
  - the tagged commit itself is on `main`'s history (`compare/main...<tag>` is
    `identical` or `behind`), so a version commit whose pull request hasn't
    merged can't publish;
  - its first parent (the cut) is on `main` too, and, once `last-known-good`
    exists, `last-known-good` contains it;
  - it differs from the cut only as `tools version <version>` makes it: running
    that at the cut gives the same files, except `CHANGELOG.md`, where the owner
    may have edited the new section's wording. That covers every file the
    command writes (manifests, lockfiles, the version-pinned links in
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
  the same way, but the tag is never on `main`'s history. That changes 0027's
  rule that a release is tagged on a `main` commit, `last-known-good` would
  never contain a release, and a repository that requires its pin of a release
  to be on `main` would have to change its rule. The recommendation gets the
  same pinning with a narrower exception to 0027: one merge commit per release.
- **Today's flow, folding again whenever a fragment merges.** The notes change
  after the approval, the owner reviews them again, and in practice merges
  pause. That's the problem.
- **Building the notes at tag time, from the tag's fragments.** The owner could
  approve a preview, but the code still ships from whatever `main` holds when
  the version commit lands, so it pins nothing.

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
  [0027](../../../.decisions/0027-no-merge-queue.md) for its cost.

## Migration

### This repository

- [ ] Create the GitHub App that moves `last-known-good`, with contents write
      alone, installed on this repository alone. Keep its private key in a
      `last-known-good` environment restricted to the default branch, with no
      required reviewers.
- [ ] Create `last-known-good` at the newest `main` commit with a passing full
      run, and a ruleset for `refs/heads/last-known-good` that blocks deletion
      and non-fast-forward updates and restricts updates, with the App as its
      only bypass actor.
- [ ] Add `last-known-good.yml` (the fast-forward above), and update the
      workflow lockfile.
- [ ] Start the keeper as a child session of the maintainers' coordinator
      session, with the [procedure](../../maintainers/last-known-good.md) as its
      brief, and have the coordinator's hourly check wake it.
- [ ] For pinning a release: a decision record that supersedes 0027 and allows
      the version pull request's merge commit; then the `release-fragments`
      rule, `tools version --at`, `--from` and `--tag`, the
      `release-approval.yml` check, the merge settings and
      [releasing](../../maintainers/releasing.md#cutting-a-release), as listed
      under [what changes](#what-changes).
- [ ] Update the [procedure](../../maintainers/last-known-good.md) as each part
      lands.

### A repository that embeds this one

- [ ] Its rule that a pin is on this repository's `main` still holds:
      `last-known-good` and every release tag are on `main`'s history.
- [ ] Its release checklist: cut from `last-known-good` (with
      `tools version --at`), approve the notes on the version pull request,
      merge it with a merge commit, then tag the version commit.
- [ ] Its coordinator takes the keeper's reports and escalates from them, rather
      than polling CI.

### Rollback

Stop the keeper session, and delete `last-known-good.yml`, the `last-known-good`
branch, its ruleset and the App. Restore squash-only merges and the strict
`release-fragments` rule, and supersede the record that made the version pull
request's exception. Nothing else depends on them.

## Settled questions

The owner settled these on December 30, 2026:

1. **Rolling CI.** Keep nightly full runs for now; rolling CI can come later
   ([tradeoffs](../../maintainers/last-known-good.md#how-often-full-runs-happen)).
2. **Handing fixes to Copilot coding agent.** Not needed: fixes go to local
   sessions the keeper starts, so no token is needed.
3. **The revert threshold.** The keeper proposes a revert once `main` has been
   red for two full runs with no fix in flight. It proposes it to the
   coordinator, and the revert goes through normal clearing, never
   automatically.
4. **A helper for the cut.** `tools version` takes `--at <commit>` and refuses a
   commit whose own full run didn't pass (see [what changes](#what-changes)).
5. **The branch's name.** `last-known-good`, because it says what the branch is
   and uses no color for meaning. Chromium's `lkgr` ("last known good revision")
   is the precedent. Earlier drafts called it `stable`, which collides with
   "stable release" and Rust's stable toolchain; `green` was ruled out for using
   a color.
