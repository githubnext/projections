# Proposal: running the keeper, and pinning a release

Status: **proposed**. Nothing here is implemented. The
[`stable` branch and keeper procedure](../../maintainers/stable-branch.md) is
how we work now, run by hand. This proposal designs the two parts it leaves
open:

1. [Where the keeper runs](#where-the-keeper-runs): an agentic workflow on
   GitHub, with every write that doesn't need judgment done by plain workflow
   steps.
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
  that any full run failed on never moves `stable`, whatever passes later.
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
[procedure](../../maintainers/stable-branch.md#the-keepers-job) gives them an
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

Run the keeper on GitHub, as two workflows:

- **`keeper.yml`, a plain Actions workflow**, for every write that follows a
  rule: moving `stable`, opening and closing the "`main` is red" issues,
  updating open pull requests' branches and starting the agent. No model reads
  anything here, so nothing untrusted can steer it.
- **`keeper-triage.md`, an agentic workflow**
  ([GitHub Agentic Workflows](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-github-agentic-workflows),
  gh-aw), for the judgment: reading a failed full run's logs, attributing the
  failure to a merge in a comment on the "`main` is red" issue, and, for a clear
  case, opening a fix or revert pull request.

The maintainer's local coordinator watches the "`main` is red" label and steps
in when an issue escalates. It doesn't run the keeper, so nothing depends on a
laptop being awake.

### Triggers

| Workflow           | Trigger                                                                                  | What it does                                                                                                                                                                                        |
| ------------------ | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `keeper.yml`       | `workflow_run` of the Projections workflow (`ci.yml`), `completed`, on `main`            | On a passing full run: fast-forward `stable`, close fixed issues, update open pull requests' branches. On a failing one that still matters: open or update its issue, then start `keeper-triage`.   |
| `keeper.yml`       | `schedule`, daily                                                                        | Start `keeper-triage` to escalate any "`main` is red" issue open past a day. Later, if [rolling CI](../../maintainers/stable-branch.md#how-often-full-runs-happen) is adopted, start full runs too. |
| `keeper-triage.md` | `workflow_dispatch` from `keeper.yml`, with the failed run's ID or the issue to escalate | Attribute the failure in a comment on the issue, and open a fix or revert pull request.                                                                                                             |

`keeper.yml` decides whether the agent runs at all, so the agent never starts on
a smoke run, a pass, a report-only failure or a failure `stable` has already
moved past (it contains the failed commit and points at a newer one). A failure
on the very commit `stable` points at still matters. gh-aw also supports
`workflow_run` directly
([triggers](https://github.github.com/gh-aw/reference/triggers/)), but starting
it by dispatch keeps that filtering in reviewed, deterministic code and keeps
model costs to real failures. A dispatch started with `GITHUB_TOKEN` creates a
run
([triggering a workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)).

### What stays deterministic

These steps take no input from a model, from logs or from issue text:

- **Moving `stable`.** On a completed run of the Projections workflow, check
  that its `ci-plan` artifact ran everything, its `ci-ok` passed, it's
  `run_attempt` 1, and its commit is on `main` and descends from `stable`. Also
  check every other full run of the same commit, by its ID: `run_attempt` counts
  attempts of one run, so a new nightly or manual run of a commit that failed
  before starts at 1 again. If any full run of the commit failed, it doesn't
  move `stable`. Then push that commit to `stable` without force, so Git refuses
  anything but a fast-forward.
- **Opening and closing the issues.** When a full run fails and still matters,
  `keeper.yml` opens the "`main` is red" issue itself, or adds the run to an
  open one that names the same failed jobs. The App writes the issue's body,
  including the failed run and its commit, taken from the validated triggering
  run. Only the App and maintainers can edit that body; the agent can only
  comment. The body lists every failed commit the issue has collected. A passing
  full run closes the issue only if its commit is newer than all of them (it
  contains them and is none of them), no full run of its commit failed, and a
  maintainer hasn't marked the issue flaky. Runs can finish out of order, so a
  pass on a commit between two failures, or a second pass on a failing commit,
  closes nothing. The keeper trusts only a body the App wrote, so a steered
  agent can't change those commits to close an open failure early.
- **Updating open pull requests' branches** after an issue closes: every open
  pull request from this repository (not a fork) whose latest Projections run
  failed in one of the jobs the issue names, through the REST `update-branch`
  endpoint. A pull request that failed for its own reasons is left alone.
- **Starting the agent**, as above.

### Identity and permissions

| Who                                | Acts as                | Permissions                                                                                                                 | Used for                                                                                                    |
| ---------------------------------- | ---------------------- | --------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| The keeper's GitHub App            | `<app>[bot]`           | Contents write, pull requests write, issues write, Actions read. **Not** workflows, so it can't change `.github/workflows`. | Pushing `stable` (the only bypass actor on its ruleset), opening and closing the issues, updating branches. |
| `keeper.yml`'s `GITHUB_TOKEN`      | `github-actions[bot]`  | Actions write (dispatch), Actions read                                                                                      | Reading runs and artifacts, starting `keeper-triage`.                                                       |
| `keeper-triage`'s agent job        | Nobody: it can't write | Read-only: contents, Actions, issues, pull requests; `copilot-requests: write` for the model                                | Reading logs, diffs, issues and pull requests.                                                              |
| `keeper-triage`'s safe-output jobs | `github-actions[bot]`  | Issues write for one comment; contents and pull requests write for one pull request per run                                 | Applying the agent's validated outputs.                                                                     |

Two choices in that table matter:

- **Branch updates use the App, so their CI starts by itself.** A `pull_request`
  run that `GITHUB_TOKEN` starts waits until someone with write access approves
  it
  ([triggering a workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)).
  An update only merges `main` into a branch whose code already ran, so running
  it unattended is safe.
- **The agent's pull requests use `GITHUB_TOKEN`, so their CI waits.** A
  maintainer approves the run after reading the patch. A pull request from this
  repository runs with the repository's secrets, and the patch came from a model
  that read untrusted text, so a person looks first.

Inference uses `permissions: copilot-requests: write`, which bills the
organization through the Actions token, with no personal token
([authentication](https://github.github.com/gh-aw/reference/auth/)). Handing a
larger fix to Copilot coding agent (`assign-to-agent`) needs a user's
fine-grained personal access token
([Copilot cloud agent outputs](https://github.github.com/gh-aw/reference/copilot-cloud-agent/)),
so it stays off; the issue names a fixer instead.

### Reading untrusted text in a public repository

Everything the agent reads can carry instructions someone planted: pull request
titles and bodies, commit messages, test output in CI logs, and comments anyone
can leave on the "`main` is red" issue. The design assumes the agent can be
steered and limits what that achieves:

- **No write token in the agent step.** The agent's job has read-only
  permissions. Every write is a safe output: the agent emits a request, and a
  separate job validates and applies it
  ([safe outputs](https://github.github.com/gh-aw/reference/safe-outputs/)).
- **Narrow safe outputs.**
  - `add-comment`: only on the issue `keeper.yml` passed in. The agent can't
    create, edit, label or close issues, so it can't touch what the keeper's
    deterministic steps read.
  - `create-pull-request`: at most one, as a draft, with a fixed label;
    `protected-files: fallback-to-issue`, so a patch that touches `.github/` or
    the release configuration becomes an issue instead.
  - No `create-issue`, `update-issue`, `update-pull-request`,
    `push-to-pull-request-branch` or `assign-to-agent`.
- **Threat detection.** gh-aw runs a detection job over the agent's outputs and
  patch before any safe output applies, looking for prompt injection, leaked
  secrets and malicious changes
  ([threat detection](https://github.github.com/gh-aw/reference/threat-detection/)).
  Set it to strict, so a finding blocks the output.
- **A firewall.** The agent reaches only GitHub and the model's endpoint
  ([network](https://github.github.com/gh-aw/reference/network/)).
- **What it can't do at all.** It never pushes to `main` or `stable`, merges,
  tags, approves a release, updates another pull request or re-runs a job. Those
  are either the App's deterministic steps or a person's.
- **The worst case.** An injected instruction can make the agent post a
  misleading comment or open a bad draft pull request. A person reads both
  before anything runs or merges.

The workflow runs only on `main`'s full runs and on its own dispatch, never on a
fork's pull request, so no fork code runs in its context.

### Cost

- **Runners.** Standard GitHub-hosted runners cost no money on a public
  repository
  ([Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)).
  `keeper.yml`'s jobs take seconds. `keeper-triage` runs only on a full run that
  failed and still matters, for up to its 20-minute default timeout
  ([frontmatter](https://github.github.com/gh-aw/reference/frontmatter/)).
- **Model.** One agent session per real failure, plus one per escalation, billed
  to the organization's Copilot. With the nightly run, that's at most one or two
  a day, and none on a green day.
- **Upkeep.** The agentic workflow is compiled to a lock file (`gh aw compile`)
  that the workflow lockfile check covers like any other action.

### The other options

| Where                                              | Notices a failure by itself | Acts as                    | Needs a machine awake       | Why not                                                                                                                                                                                                                                                                                        |
| -------------------------------------------------- | --------------------------- | -------------------------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **The maintainer's local coordinator, on a timer** | Only by polling             | The maintainer             | Yes                         | Every issue and pull request carries the maintainer's name; it stops when the laptop sleeps; nobody else sees its state. It's the right escalation layer, not the keeper.                                                                                                                      |
| **Copilot coding agent, assigned an issue**        | No                          | Copilot, with the assigner | No                          | A good fixer, not a watcher: it works on one branch per task and doesn't update other pull requests ([risks and mitigations](https://docs.github.com/en/copilot/concepts/security-governance-and-network-settings/risks-and-mitigations)). Assigning it programmatically needs a user's token. |
| **Cloud agent sessions started by a coordinator**  | No                          | The user who started it    | If the coordinator is local | The same agent as above; something else still has to notice the failure ([agent tasks API](https://docs.github.com/en/rest/agent-tasks/agent-tasks#start-a-task)).                                                                                                                             |
| **Copilot automations**                            | Possibly                    | Copilot                    | No                          | Documented for private and internal repositories only ([availability](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-automations#availability-and-permissions)).                                                                  |
| **A plain workflow alone, no agent**               | Yes                         | A bot                      | No                          | Moves `stable` and updates branches well, but can't attribute a failure or write a fix. It's the deterministic half of the recommendation.                                                                                                                                                     |

## Pinning a release

### What has to hold

- Once the owner approves a release's notes, what ships is exactly the code
  those notes describe, and the notes don't change.
- Nobody pauses merging. Other maintainers merge whenever they like.
- If something new must go in, the owner reviews only what was added.
- The tag stays on `main`'s history: a commit whose own full run passed (0027),
  which a repository that pins this one to a release tag also needs.

### Recommendation: cut from a known-good commit, merge with a merge commit

1. **Cut.** Branch from the commit `stable` points at, or from any `main` commit
   whose own full run passed: `git switch -c release/0.14.0 <cut>`. Run
   `npm run tools -- version 0.14.0` there. It folds exactly the fragments the
   cut holds. The result is one version commit, `V`, whose parent is the cut.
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
`npm run tools -- version 0.14.0 --from <old V>` (a new option) keeps the old
section as approved and folds only the fragments the old version commit didn't
fold. The owner then reviews every difference from the approved section,
`git diff <old V> <new V> -- CHANGELOG.md`, which should be the added entries
alone.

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
  - no full run of the tagged commit failed, so a commit that `stable` points at
    but that a later run failed on can't publish;
  - the tagged commit itself is on `main`'s history (`compare/main...<tag>` is
    `identical` or `behind`), so a version commit whose pull request hasn't
    merged can't publish;
  - its first parent (the cut) is on `main` too, and, once `stable` exists,
    `stable` contains it;
  - it differs from the cut only as `tools version <version>` makes it: running
    that at the cut gives the same files, except `CHANGELOG.md`, where the owner
    may have edited the new section's wording. That covers every file the
    command writes (manifests, lockfiles, the version-pinned links in
    `docs/agents/`, the folded fragments), without a list to keep up.

  The existing check, that the tagged commit has a full run that passed, stays.
  Step 3's manual run is that run.

- **`.github/workflows/ci.yml`: unchanged.** It still runs on pushes to `main`,
  pull requests, manual runs and the nightly schedule. The merge commit's push
  changes the root `Cargo.toml`, so it runs everything, which also lets `stable`
  advance past the release.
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
  rule that a release is tagged on a `main` commit, `stable` would never contain
  a release, and a repository that requires its pin of a release to be on `main`
  would have to change its rule. The recommendation gets the same pinning with a
  narrower exception to 0027: one merge commit per release.
- **Today's flow, folding again whenever a fragment merges.** The notes change
  after the approval, the owner reviews them again, and in practice merges
  pause. That's the problem.
- **Building the notes at tag time, from the tag's fragments.** The owner could
  approve a preview, but the code still ships from whatever `main` holds when
  the version commit lands, so it pins nothing.

## Rejected topologies

- **`main` always green, with `develop` as the working branch.** Logically the
  same as `stable` with the names swapped. GitHub's default branch decides what
  pull requests target and what the front page shows, and the open pull
  requests, CI triggers, rulesets, contributing guide, agents' instructions and
  a pinning repository's rules all key on `main`. Renaming costs far more and
  gains nothing.
- **A long-lived release branch per version line.** Every fix lands twice. The
  cut above is short-lived: it holds one version commit and merges back.
- **A merge queue.** Rejected in
  [0027](../../../.decisions/0027-no-merge-queue.md) for its cost.

## Migration

### This repository

- [ ] Create the keeper's GitHub App, with the permissions above, installed on
      this repository alone. Keep its private key in a `keeper` environment
      restricted to the default branch, with no required reviewers.
- [ ] Create `stable` at the newest `main` commit with a passing full run, and a
      ruleset for `refs/heads/stable` that blocks deletion and non-fast-forward
      updates and restricts updates, with the App as its only bypass actor.
- [ ] Add `keeper.yml` (the deterministic steps and the daily escalation check).
- [ ] Add `keeper-triage.md` and its compiled lock file, with the safe outputs
      and threat detection above, and update the workflow lockfile.
- [ ] Add the "`main` is red" and flaky labels.
- [ ] For pinning a release: a decision record that supersedes 0027 and allows
      the version pull request's merge commit; then the `release-fragments`
      rule, `tools version --from` and `--tag`, the `release-approval.yml`
      check, the merge settings and
      [releasing](../../maintainers/releasing.md#cutting-a-release), as listed
      under [what changes](#what-changes).
- [ ] Update the [procedure](../../maintainers/stable-branch.md) as each part
      lands.

### A repository that embeds this one

- [ ] Its rule that a pin is on this repository's `main` still holds: `stable`
      and every release tag are on `main`'s history.
- [ ] Its release checklist: cut from `stable`, approve the notes on the version
      pull request, merge it with a merge commit, then tag the version commit.
- [ ] Its coordinator watches the "`main` is red" label and escalates from it,
      rather than polling CI.

### Rollback

Delete the keeper's workflows, the `stable` branch, its ruleset and the App.
Restore squash-only merges and the strict `release-fragments` rule, and
supersede the record that made the version pull request's exception. Nothing
else depends on them.

## Open questions

1. **Rolling CI.** Whether to start full runs whenever the runners are free, and
   how to tell that they are
   ([tradeoffs](../../maintainers/stable-branch.md#how-often-full-runs-happen)).
2. **Handing fixes to Copilot coding agent.** It needs a user's fine-grained
   token. Whose, or should the issue keep naming a person?
3. **The revert threshold.** A day, or a number of red runs? And should the
   agent open the revert, or only propose it in the issue?
4. **A helper for the cut.** Should `tools version` take `--at <commit>` and
   refuse a commit without a passing full run, rather than relying on the
   maintainer to branch from the right one?
5. **The name.** `stable` collides with "stable release" and Rust's stable
   toolchain. Alternatives are `green` and `releasable`.
