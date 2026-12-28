# Proposal: a `stable` branch and a keeper

Status: **accepted** as
[decision 0099](../../../.decisions/0099-releases-from-stable.md), which
supersedes [decision 0027](../../../.decisions/0027-no-merge-queue.md). Nothing
here is implemented yet. The decision fixes no frequency for full runs: the
keeper works from the nightly run at least, and more runs are added only if
breaks keep surviving a day.

`main` stays the branch every pull request targets and everyone clones. It may
still be red between full runs. A new branch, `stable`, only ever fast-forwards
to a `main` commit whose full CI run passed. So `stable` always points at the
newest commit known to be good on every platform. Releases are tagged on commits
that `stable` holds. A keeper watches the full CI runs on `main` (the nightly
run at least), advances `stable` when one passes, and gets a fix started when
one fails.

## Settled decisions this touches

- [0003](../../../.decisions/0003-ci-job-projects-own-commit.md), a CI job
  projects only the commit it checked out: unchanged. The keeper starts ordinary
  full runs of the Projections workflow, each on the commit it checks out. It
  never extracts or projects another commit. Attributing a failure reads CI
  runs, logs and diffs, not extractions.
- [0014](../../../.decisions/0014-failing-check-is-evidence.md), a failing check
  is evidence: the keeper never re-runs a failure until it passes. Only a run's
  first attempt can advance `stable`.
- [0027](../../../.decisions/0027-no-merge-queue.md), no merge queue: kept. Pull
  requests still squash-merge on their own `ci-ok` and `fragment` checks, and
  `main` may still be red. Its release rule changes. A release is still tagged
  only on a commit whose own full run passed. That commit must now also be on
  `stable`. Decision 0099 records this and supersedes 0027, keeping its merge
  rule.
- [0051](../../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md),
  CI scope: unchanged. Pull requests keep running Linux and Chromium plus what
  their files reach. The keeper works from its nightly run, and may add full
  runs later. Its implications on releases point to 0099.

## The problem

Pull requests deliberately run partial CI (0051). A break that only macOS,
Windows or WebKit shows is found after merging. The nightly run is the only
regular full run, so a break can sit on `main` for up to a day before anyone
sees it. Nobody is assigned to it when it's found.

### Evidence from December 2026

Three merges on December 26 broke Windows:

| Merged                                                                | What broke on Windows                                                 | Fix                                                                                       |
| --------------------------------------------------------------------- | --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| [#1845](https://github.com/githubnext/projections/pull/1845) at 11:07 | The Java SDK's `GitObjectsTest` couldn't delete Git's read-only files | [#1858](https://github.com/githubnext/projections/pull/1858)                              |
| [#1846](https://github.com/githubnext/projections/pull/1846) at 14:28 | `django-migrations`' pinned diagnostics differed in line endings      | [#1859](https://github.com/githubnext/projections/pull/1859)                              |
| [#1772](https://github.com/githubnext/projections/pull/1772) at 17:24 | `swift-public-api`'s symbol graph locations and a test on Windows     | [#1860](https://github.com/githubnext/projections/pull/1860), open at the time of writing |

Times are UTC. All three merged after that day's nightly run (06:26 UTC), so no
full run saw them. They showed up in other pull requests instead: unrelated pull
requests whose plans ran Windows went red.
[#1858](https://github.com/githubnext/projections/pull/1858) names two,
[#1695](https://github.com/githubnext/projections/pull/1695) and
[#1711](https://github.com/githubnext/projections/pull/1711). Each break was
found by whoever happened to hit it.

The nightly run had already failed six days in a row, each time on something
different:

| Nightly run (06:00 to 06:35 UTC)                                                  | Failed jobs                                          |
| --------------------------------------------------------------------------------- | ---------------------------------------------------- |
| [December 21](https://github.com/githubnext/projections/actions/runs/50744061749) | `public-product` Rust on Linux and macOS             |
| [December 22](https://github.com/githubnext/projections/actions/runs/50990498997) | The renderer harness in WebKit on mobile, two shards |
| [December 23](https://github.com/githubnext/projections/actions/runs/51266073790) | `windows (0)` and one harness shard in Chromium      |
| [December 24](https://github.com/githubnext/projections/actions/runs/51526747981) | The renderer harness in WebKit, five shards          |
| [December 25](https://github.com/githubnext/projections/actions/runs/51739661865) | `public-product (macos-latest, Node)`                |
| [December 26](https://github.com/githubnext/projections/actions/runs/51909044985) | `public-product (macos-latest, Node)`                |

A release must be tagged on a commit whose own full run passed (0027, 0051).
Nothing requires a freeze for that.
[Cutting a release](../../maintainers/releasing.md#cutting-a-release) lets other
pull requests keep merging, and the approval checks only the tagged commit. But
the version commit carries every break merged before it. To release in a week
like this one, someone has to get `main` fully green first, and nobody owns
that. In practice the maintainer drives the fixes and asks people to hold merges
until the version commit's run passes. That is an informal freeze, not a rule.

[Merging](../../maintainers/merging.md#when-to-revisit) lists "a red `main`
starts delaying releases" as the reason to revisit 0027. That has now happened.

## The topology

```text
pull requests ──squash──▶ main ──fast-forward only, to commits whose full run passed──▶ stable ──▶ tags v*.*.*
```

- **`main`** is unchanged. It's the default branch. Every pull request targets
  it, everyone clones it, and its push runs the smoke set (0051). It may be red.
- **`stable`** is new. It only moves forward, and only to a `main` commit whose
  full Projections run passed on its first attempt. Squash merges keep `main`'s
  history linear, so `stable` is always an ancestor of `main` (or equal to it).
- No pull request targets `stable`, and no person pushes to it. A ruleset on
  `stable` blocks deletion and force-pushes. It restricts updates to one bypass
  actor, the keeper's GitHub App, which also signs the keeper's other writes
  ([where the agent runs](#where-the-agent-runs)).
  - GitHub doesn't allow the Actions app (`GITHUB_TOKEN`) as a bypass actor,
    which is why the major-version tag uses a deploy key
    ([repository settings](../../maintainers/releasing.md#repository-settings)).
  - A deploy key would work here too, but a single App identity is simpler.
- Moving `stable` starts no workflow. `ci.yml` and `projections.yml` keep
  `push: branches: [main]`, so `stable` costs no CI of its own.
- Releases are tagged on commits `stable` holds.

`stable` also gives everyone a name for "the newest commit known to be good
everywhere":

- a repository that pins this one can pin it;
- a person bisecting a failure starts there;
- a team trying an unreleased fix can install from it.

"Stable" also names a release that isn't a prerelease, and Rust's stable
toolchain. Docs write "the `stable` branch" wherever it could be read either
way.

## The keeper

The keeper has two parts. Moving `stable` must not depend on an agent being
available, so the mechanical part is a workflow. Deciding what broke is
judgment, so that part is an agent.

### Cadence

The decision fixes no frequency.

- **The nightly run, at least.** The keeper works from the full runs on `main`
  that already happen: the nightly run, manual runs and the version bump's push.
  It needs no runs of its own to start.
- **More runs, if breaks keep surviving a day.** The keeper can then start extra
  full runs on `main`'s head (`gh workflow run ci.yml --ref main`, which runs
  everything, as a manual run does today), every four hours for example.
  - It skips a run when `main`'s head already has a full run, finished or in
    progress, so quiet days cost little.
  - A full run takes about 1 hour 45 minutes of wall time. Four hours leaves
    room for one run to finish before the next starts. Two hours finds breaks
    sooner, at twice the cost ([costs](#costs)).
- **A scheduled check of open issues.** At least daily, whether or not a run
  started, the keeper checks the open "`main` is red" issues. One open past the
  revert threshold starts the agent to escalate
  ([judgment duties](#judgment-duties-an-agent-started-by-a-failed-full-run)). A
  failure on a head that nothing merges past still escalates on time.

### Mechanical duties (a workflow)

- **Advance `stable`.**
  - When a Projections run on a non-pull-request event finishes, the workflow
    checks four things:
    1. Its `ci-plan` artifact says it ran everything.
    2. Its `ci-ok` passed.
    3. It's the run's first attempt.
    4. Its commit is on `main` and descends from `stable`.
  - If all four hold, it pushes that commit to `stable` without force, so Git
    refuses anything that isn't a fast-forward.
  - The test is the one `release-approval.yml` already applies to a release's
    commit, plus the first-attempt and ancestry checks.
  - A run counts whatever ref started it (`main`, a tag or a temporary branch),
    as long as its commit is on `main`.
  - Advancing `stable` doesn't depend on any open issue. Full runs on `main` may
    overlap (`ci.yml` doesn't cancel them), so an older commit can pass after a
    newer one failed. `stable` still moves to the older commit.
- **Start extra full runs**, once they're added ([cadence](#cadence)).
- **Bring open pull requests up to date** after a red spell.
  - Each "`main` is red" issue records the first commit that showed its failure.
    When a passing full run's commit contains that commit, the red spell is
    over: the workflow lists open pull requests whose latest Projections run
    failed. A passing run on an older commit ends nothing.
  - It then closes the issue, unless the agent marked its failure flaky. A
    passing run doesn't show that a flaky test is fixed. That issue stays open,
    with the flaky label, until a fix lands, as
    [flaky tests](../../maintainers/flaky-tests.md) requires.
  - It updates each one's branch from `main` (the REST `update-branch` endpoint,
    as `gh pr update-branch` calls). Each update starts a new run that includes
    the fix.
  - This step is a rule, not a judgment, so it doesn't need the agent. It uses
    the keeper's GitHub App token, not `GITHUB_TOKEN`. A `pull_request` run
    started by `GITHUB_TOKEN` waits until someone with write access approves it
    ([triggering a workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)).
  - A pull request whose branch it can't update, from a fork or with a conflict,
    is left as it is. The issue already explains the failure.

### Judgment duties (an agent, started by a failed full run)

It starts when a full run on `main` fails its `ci-ok`. A failed job that `ci-ok`
ignores, such as the report-only `renderer-coverage`, doesn't count: that run
can still advance `stable`, so it's no red `main`. It also starts from the
scheduled check to escalate an issue past the revert threshold. When a full run
fails, the agent:

1. **Checks the failure still matters.** Full runs can finish out of order. If
   `stable` already contains the failed commit, a newer commit has passed since.
   Then the agent files no "`main` is red" issue and proposes no revert. It
   records the failure as possible flaky-test evidence, in the flaky test's own
   issue. It checks again before it updates or escalates any issue.
2. **Attributes the failure.**
   - The candidates are the merges between `stable` and the failed commit.
   - It reads each failed job's failing tests (Playwright's and nextest's
     failure lines, as
     [flaky tests](../../maintainers/flaky-tests.md#finding-them) describes) and
     matches them against the files each candidate merge changed.
   - `ci-miss` already reports the jobs a merged plan skipped, and that narrows
     it further.
   - A day can hold dozens of merges (92 on December 23), so this matching
     matters. When it can't narrow to one merge, it names every candidate and
     starts with the likeliest.
3. **Gets a fix started.**
   - It files a "`main` is red" issue for the failure, or updates the open one
     for the same failure. The issue names the merge, the failing tests, the
     evidence and the first commit that showed the failure.
   - For a clear case, it opens a fix pull request itself. A larger fix goes to
     Copilot coding agent or to the merge's author.
   - A failure that a later run shows again gets no new issue.
   - A test that fails and then passes on the same commit is a flaky test. It
     goes to [flaky tests](../../maintainers/flaky-tests.md), and the agent
     never re-runs it until it passes.
4. **Escalates a long red.** If an issue is still open after 24 hours, it opens
   a pull request that reverts the attributed merge. The revert follows the
   normal pull request flow and merges only with a person's approval.

When a run passes, the workflow advances `stable`. It closes only the issues
whose first failing commit that run's commit contains
([mechanical duties](#mechanical-duties-a-workflow)).

The keeper never:

- pushes to `main`;
- merges a pull request;
- tags or approves a release;
- re-runs a failed job until it passes.

### Where the agent runs

Only the judgment duties need an agent. The options were checked against their
documentation on December 26, 2026.

**1. The maintainer's own machine.** A local coordinator on a timer polls CI and
starts sessions.

- What it does well: it has the most context, it can drive local sessions, and
  `gh pr update-branch` and every other `gh` command are available.
- Identity: the maintainer. Every issue, comment and pull request it makes
  carries the maintainer's name.
- Reliability: it runs only while one laptop is awake and signed in.
- Visibility: anyone else sees nothing until it posts.
- Cost: the maintainer's own Copilot usage.

**2. GitHub Agentic Workflows (gh-aw).** A Markdown workflow compiled to an
Actions workflow
([about agentic workflows](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-github-agentic-workflows)).

- Trigger: `workflow_run` completion of the Projections workflow, filtered to
  failures on `main`
  ([triggers](https://github.github.com/gh-aw/reference/triggers/)). The agent
  must still check two things in the run: its `ci-plan` artifact, to tell a full
  run from a smoke run, and that `ci-ok` itself failed. A schedule also starts
  it for escalation.
- What it can read: with `actions: read`, it can read the failed jobs' logs.
  gh-aw's CI Doctor example does this kind of failure investigation
  ([CI failure investigation](https://github.github.com/gh-aw/gallery/ci-failure-investigation/)).
- How it writes: the agent itself has a read-only token. It writes only through
  declared safe outputs, which separate jobs apply after validating them
  ([safe outputs](https://github.github.com/gh-aw/reference/safe-outputs/)).
- Safe outputs available:
  - `create-issue`, `update-issue` and `add-comment`;
  - `create-pull-request`, enough for a revert or a fix;
  - `update-pull-request` with `update-branch: true`, which can update any open
    pull request's branch
    ([pull request outputs](https://github.github.com/gh-aw/reference/safe-outputs-pull-requests/)).
- Handing a fix to Copilot coding agent: `assign-to-agent` and
  `create-agent-session` do this. Both need a fine-grained personal access
  token, not the workflow's token
  ([Copilot cloud agent outputs](https://github.github.com/gh-aw/reference/copilot-cloud-agent/)).
- Identity: a bot, either `github-actions[bot]` or a GitHub App configured for
  the safe outputs.
- Limits:
  - a network firewall with an allowlist
    ([network](https://github.github.com/gh-aw/reference/network/));
  - a 20-minute default time limit
    ([frontmatter](https://github.github.com/gh-aw/reference/frontmatter/));
  - no memory between runs beyond an Actions cache or a repository branch it
    saves to
    ([cache memory](https://github.github.com/gh-aw/reference/cache-memory/),
    [repo memory](https://github.github.com/gh-aw/reference/repo-memory/)). The
    open issue serves as its memory.
- Reliability: it runs on GitHub-hosted runners, with no machine to keep awake.
- Visibility: issues, pull requests and Actions logs that anyone can read.
- Cost: standard runner minutes, free for a public repository, plus model usage,
  only when a full run fails.

**3. Copilot coding agent, assigned an issue.**

- Trigger: an assigned issue, an `@copilot` mention or the API. It doesn't watch
  CI by itself
  ([starting sessions](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/start-copilot-sessions)).
- What it can do: work on one branch, a new `copilot/` branch or the pull
  request it was mentioned on. It can't update other pull requests' branches
  ([risks and mitigations](https://docs.github.com/en/copilot/concepts/security-governance-and-network-settings/risks-and-mitigations)).
- Identity: Copilot, with the assigner as co-author. Programmatic assignment
  needs a user's token
  ([using the API](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/use-cloud-agent-via-the-api)).
- Review: by default its pull requests' workflow runs wait for approval, and a
  person reviews and merges them.
- Verdict: a good fixer, not a keeper. It pairs with option 2: the agentic
  workflow triages and files, and the coding agent fixes what the workflow can't
  fix in one step.

**4. Cloud agent sessions started by a coordinator.** The same cloud agent,
started with `gh agent-task create` or the agent tasks API
([from the CLI](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/use-cloud-agent-from-cli),
[agent tasks API](https://docs.github.com/en/rest/agent-tasks/agent-tasks#start-a-task)).

- Identity: the API takes a user's token, not an App's.
- Reliability: the coordinator still has to notice the failure. If the
  coordinator is local, this inherits option 1's dependence on one machine.
- Verdict: useful for the fix, not for watching CI.

**5. Copilot automations.** The published trigger list covers schedules, issue
and pull request events, and the API. Its live catalog also offered a
`workflow_run` failure trigger, but the published docs don't confirm it. Shared
automations act as Copilot
([about automations](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-automations)).

- Blocker: the docs make cloud automations available only in private and
  internal repositories, so this public repository can't host one
  ([availability](https://docs.github.com/en/copilot/concepts/agent-capabilities/agent-powered-workflows-and-operations/about-automations#availability-and-permissions)).
- Verdict: ruled out for now. Revisit if public repositories gain support.

#### Compared

| Where                     | Notices a failure by itself | Files the issue, opens a fix or revert | Updates other pull requests' branches | Acts as                    | Needs a machine awake                       |
| ------------------------- | --------------------------- | -------------------------------------- | ------------------------------------- | -------------------------- | ------------------------------------------- |
| 1. Maintainer's machine   | Only by polling             | Yes                                    | Yes                                   | The maintainer             | Yes                                         |
| 2. Agentic workflow       | Yes, on `workflow_run`      | Yes, through safe outputs              | Yes, through a safe output            | A bot                      | No                                          |
| 3. Coding agent           | No                          | A fix on one branch                    | No                                    | Copilot, with the assigner | No                                          |
| 4. Coordinator's sessions | No                          | Yes                                    | Through the coordinator               | The user who started it    | If the coordinator is local                 |
| 5. Copilot automations    | Possibly (unconfirmed)      | Depends on the tools granted           | No such tool listed                   | Copilot                    | No, but not offered for public repositories |

#### Recommendation

- **The keeper's agent is an event-driven agentic workflow (option 2) that acts
  as a bot.** It starts when a full run on `main` fails. It files or updates the
  "`main` is red" issue with its attribution. For a clear case, it opens a
  revert or fix pull request itself. A larger fix goes to Copilot coding agent
  (option 3). That handoff needs a fine-grained personal access token, scoped to
  this repository. Until one is set up, the workflow assigns the merge's author
  instead.
- **Updating open pull requests' branches is a plain workflow step**, not an
  agent decision ([mechanical duties](#mechanical-duties-a-workflow)).
  - The step uses a GitHub App's token, not `GITHUB_TOKEN`. Runs that
    `GITHUB_TOKEN` starts on a pull request wait for someone to approve them,
    and the point is to need nobody.
  - The same App can sign the agentic workflow's pull requests, so their CI
    starts unattended too. A person still reviews and merges them.
- **The maintainer's local coordinator (option 1) watches the issue.** It
  doesn't do the keeper's work. It picks up the "`main` is red" issue, which
  carries a label, and steps in when:
  - the issue stays open past the revert threshold;
  - attribution names several candidates;
  - a fix needs judgment the bot can't give. The coordinator learns of a red
    `main` from the issue, so nothing depends on the laptop being awake.

## Releasing

### The flow

1. Merge the version pull request into `main` like any pull request
   ([bumping the version](../../maintainers/releasing.md#bumping-the-version)).
   Nobody stops merging. Its push changes the root `Cargo.toml`, so it runs
   everything, as today.
2. When that run passes, the keeper fast-forwards `stable` to the version
   commit.
3. Tag the version commit and push the tag, as today. The owner approves the
   release in the `release` environment, as today.
4. `release-approval.yml` checks two things, and publishes nothing unless both
   hold:
   - the existing check: the tagged commit has a full run that passed;
   - a new check: `stable` contains the tagged commit (`compare/<sha>...stable`
     is `identical` or `ahead`).

### Where the tag sits

The tag sits on the version commit, which is on `main`. `stable` reaches that
commit before the tag is pushed, so the tag is always reachable from both
branches. Nothing new needs to merge back anywhere.

**If `main` has moved on by then**, nothing changes:

- `stable` fast-forwards to the commit whose run passed, not to `main`'s head.
  Later merges are after the release and don't affect it.
- If a later run already advanced `stable` past the version commit, `stable`
  still contains it. Tag it all the same.

**If the version commit's own run fails**:

1. Fix forward on `main`.
2. Fold any fragments that merged since into the same release section, with
   `npm run tools -- version <the same version>` in a follow-up pull request.
   [Cutting a release](../../maintainers/releasing.md#cutting-a-release) already
   describes this step.
3. Tag that commit once it has a passing full run and `stable` contains it,
   never before.
   - If no keeper run landed on it, start one without a tag. If `main` still
     points at it, run `gh workflow run ci.yml --ref main`.
   - Otherwise, push a temporary branch at the commit and run the workflow on
     that branch. Delete the branch afterward.
   - When the run passes, the keeper advances `stable` to the commit (or
     `stable` is already past it). Then tag it.

### What this changes for a release, and what it doesn't

- **Unchanged.** A release waits only for its own commit, and merges after the
  version commit can't delay it. That's already true:
  [cutting a release](../../maintainers/releasing.md#cutting-a-release) lets
  merges continue, and the approval checks only the tagged commit. Any freeze
  today is informal.
- **Changed.** Every red full run has an owner: it's attributed and has a fix
  under way. That happens before release day, not during it, so the maintainer
  no longer drives `main` to green, or holds merges, to release.
- **Changed.** `stable` names the newest commit known good everywhere. "Is
  `main` releasable right now?" has an answer without reading CI: it is when
  `stable` equals `main`. That's the best moment to merge the version pull
  request.
- **Changed.** The rule that a release is tagged on a known-good commit is
  enforced in one place: `stable` contains the tagged commit.
- **Unchanged.** A break merged _before_ the version commit still has to be
  fixed before that release. `stable` doesn't remove that. Finding breaks sooner
  shortens the wait, which is the reason to add full runs. Fully decoupling a
  release from what merged before it needs a release commit off `main`, which
  the alternatives below reject.

## Alternatives

- **Mirror topology: `main` always green, `develop` as the working branch.**
  Logically the same as this proposal, with the names swapped. Rejected:
  - GitHub's default branch decides what pull requests target and what the front
    page shows, so `develop` would have to become the default branch anyway.
  - Everything already keys on `main`:
    - the 58 open pull requests;
    - CI triggers (`ci.yml` and `projections.yml` on push to `main`,
      `schemas-pages.yml` and `tag-go-module.yml` dispatched on `main`);
    - the `main` ruleset (it targets the default branch);
    - CONTRIBUTING and agents' session briefs;
    - the rule in a repository that embeds this one that its pin must be on
      `main`.
  - Renaming would cost about ten times this migration and gain nothing.
- **A release branch per version.** Every fix a release needs lands twice, on
  `main` and on the release branch. Release notes and fragments would split
  between them.
- **A merge queue.** Rejected in
  [0027](../../../.decisions/0027-no-merge-queue.md) for its cost: a second CI
  run for every pull request, two or three merges an hour, and pull requests
  dropped over flaky tests. Batched full runs on `main`, even every four hours,
  check every merge since the last one for a fraction of that.
- **Tagging a version commit built on `stable`, off `main`.** Doing so decouples
  a release from breaks merged before it. Rejected:
  - The tag would be on neither long-lived branch.
  - `main` would need its own copy of the version bump, and fragments merged
    between `stable` and `main` would land in one branch's notes but not the
    other's.
  - The embedding repository's pin rule would break.
- **Every platform on every pull request.** Rejected in
  [0051](../../../.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md)
  for cost: about ten times what its value justified.
- **No change, with an informal freeze before each release.** That's what this
  proposal removes the need for. A freeze holds every contributor for the
  slowest platform's fix.

## Costs

### CI minutes

A full run is about 1,200 job-minutes:

| Runner  | Job-minutes |
| ------- | ----------- |
| Linux   | 750 to 800  |
| macOS   | about 270   |
| Windows | about 170   |

The figures come from the passing manual run
[51015857545](https://github.com/githubnext/projections/actions/runs/51015857545)
and the December 26 nightly run.

| Schedule                         | Full runs a day | Job-minutes a day |
| -------------------------------- | --------------- | ----------------- |
| Decided: the nightly run         | 1               | about 1,200       |
| Option: every four hours         | up to 6         | up to 7,200       |
| Option: every two hours          | up to 12        | up to 14,400      |
| Before 0051, for comparison only | –               | about 395,000     |

As decided, the keeper adds no full runs, so its CI cost is nothing beyond
today's. If runs every four hours are added later, skipped runs make the real
number lower: on a day with seven merges, as on December 25, most would be
skipped. That option adds at most about 6,000 job-minutes a day, under 2% of
what CI cost before 0051. About 450 minutes of each run is macOS and Windows,
which bill at higher rates.

The agent's cost is one session per red run, plus a short scheduled check.

### If `main` stays red for days

- `stable` stops moving, so releases wait for the fix, as they do today.
  Development doesn't stop: pull requests keep merging into `main`.
- Pull requests whose plans run the broken platform are red for a reason that
  isn't theirs, as [#1695](https://github.com/githubnext/projections/pull/1695)
  and [#1711](https://github.com/githubnext/projections/pull/1711) were. The
  keeper's issue names the cause. Its branch updates pick up the fix as soon as
  it lands.
- A second failure can land while the first is open. `stable` waits for a run
  where both are fixed. Each failure gets its own issue and fix.
- After 24 hours on the same failure, the keeper proposes a revert. A long red
  then costs one reverted change, not a frozen branch.
- Only a run's first attempt counts, so re-running a flaky failure can't qualify
  a commit (0014). It doesn't keep a flaky test out of `stable`: the test can
  fail on one commit and pass on the next commit's first run, and `stable` then
  advances. The test stays tracked in its issue and in
  [flaky tests](../../maintainers/flaky-tests.md) until it's fixed.

## Migration

The order matters: `stable` must exist before the approval checks it, and the
docs change when the keeper starts.

### This repository

- [ ] Create the keeper's GitHub App. Give it contents and pull requests write,
      issues write and Actions read on this repository alone. Keep its private
      key in a `keeper` environment, restricted to the default branch, with no
      required reviewers.
- [ ] Create `stable` at the newest `main` commit with a passing full run.
- [ ] Add a ruleset for `refs/heads/stable`. It blocks deletion and non-fast-
      forward updates and restricts updates. Its only bypass actor is the
      keeper's App.
- [ ] Add the keeper's workflow:
  - a `workflow_run` trigger on the Projections workflow that advances `stable`
    and closes the "`main` is red" issue, as described under
    [mechanical duties](#mechanical-duties-a-workflow);
  - the step that updates open pull requests' branches after a red spell;
  - a scheduled check of open "`main` is red" issues, at least daily, which
    starts the agent's escalation past the threshold;
  - later, only if breaks keep surviving a day, a schedule of extra full runs on
    `main` that skips a head that already has one.
- [ ] Keep the nightly `schedule` in `ci.yml`: the keeper works from it.
- [ ] Add the keeper's agentic workflow (gh-aw), with its compiled lock file and
      the workflow lockfile updated:
  - it triggers on a full run on `main` whose `ci-ok` failed, and on the
    keeper's escalation check;
  - its safe outputs are `create-issue`, `update-issue`, `add-comment` and
    `create-pull-request`, signed by the keeper's App;
  - optionally, `assign-to-agent`, which needs a fine-grained personal access
    token scoped to this repository.
- [ ] Add the "`main` is red" label that the issue carries and the maintainer's
      coordinator watches, and a flaky label for issues that stay open until a
      flaky test is fixed.
- [ ] `release-approval.yml`: add the check that `stable` contains the tagged
      commit, after the existing full-run check. Its errors name the keeper and
      what to run. They no longer say to run CI on the tag, since a tag now
      comes after `stable` reaches its commit.
- [ ] `docs/maintainers/releasing.md`:
  - "Cutting a release", steps 1 to 3: the flow above, and that nobody holds
    merges;
  - "Repository settings": the `stable` ruleset, the keeper's App and its
    environment.
- [ ] `docs/maintainers/merging.md`: "The decision" says releases come from
      `stable`, and "When to revisit" is updated.
- [ ] `CONTRIBUTING.md` ["What CI runs"](../../../CONTRIBUTING.md#what-ci-runs):
  - the paragraph after the table says the keeper attributes a platform break a
    full run finds, and `stable` holds the last good commit.
- [x] Accept [0099](../../../.decisions/0099-releases-from-stable.md), with 0027
      superseded and 0051's release implication pointing at 0099 (done in
      [#1864](https://github.com/githubnext/projections/pull/1864)).
- [ ] Leave `schemas-pages.yml`, `tag-go-module.yml` and `move-major-tag.yml` as
      they are. They run on the default branch or the release tag, and neither
      changes.

### A repository that embeds this one

- [ ] The pin rule ("the pin is on public `main`") still holds, because `stable`
      is on `main`. Decide whether deploys should pin to `stable` or a release
      tag instead of any `main` commit.
- [ ] The release checklist's "nothing is tagged until `main`'s own full run at
      the version commit is green" becomes "until `stable` contains the version
      commit". The owner still approves each release.
- [ ] Session briefs and coordinator instructions that say to wait for `main` to
      be green, or to freeze merges, before releasing.
- [ ] The maintainer's coordinator watches the "`main` is red" issue and
      escalates from it, rather than polling CI itself.

### Rollback

Delete the keeper's workflows. Drop the approval's `stable` check, and delete
the branch, its ruleset and the keeper's App. Nothing else depends on `stable`.

## Open questions

1. **When to add full runs.** The decision keeps the nightly run as the minimum.
   Runs every four hours, or two, find breaks sooner. What should count as
   breaks surviving a day often enough to add them?
2. **Where the keeper's agent runs.** An agentic workflow acting as a bot is
   recommended, with the maintainer's coordinator as escalation
   ([where the agent runs](#where-the-agent-runs)). Is that the right split?
3. **Handing fixes to Copilot coding agent.** It needs a fine-grained personal
   access token, which acts as a user. Whose token should it be, or should the
   keeper assign the merge's author instead?
4. **The revert threshold.** Should it be 24 hours, or a number of red runs? And
   should the keeper open the revert, or only propose it in the issue?
5. **Bisecting.** When attribution can't narrow to one merge, should the
   Projections workflow gain a manual input that runs only the failed jobs, so
   the keeper can test each candidate cheaply?
6. **The name.** `stable` reads well but collides with "stable release" and
   Rust's stable toolchain. Alternatives are `green` and `releasable`.
