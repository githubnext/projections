# Proposal: a Projections check

Status: **Deferred: researched 2026-12-17, not scheduled.** Nothing here is
implemented. This records what a spike found about check runs created with a
workflow's `GITHUB_TOKEN`, and a design for reporting structural verification as
a check run named `Projections`, so whoever picks it up starts from the
recommendation below. The spike's repositories were throwaway and are gone; the
evidence below (results, API responses and screenshots) is all there is.

## Recommendation

When this is picked up, add a `Projections` check, created by the pull request
workflow's consumer (`workflow_run`) from the artifact the Action already
uploads, behind an opt-in input in v0 and on by default in the next major
version. It carries the verification's verdict as its conclusion, a summary of
every projection's rules, and an annotation for each violation, without the
10-per-step cap. Keep `sarif: true` as an opt-in for teams that want code
scanning alerts. Don't send `images` (they rendered in a public repository; a
private one wasn't checked), `requested_action` buttons (GitHub says a click on
a GitHub Actions check starts no workflow) or a `details_url` (GitHub replaces
it with the check's own page).

The check works for pull requests from forks, and a ruleset can require it. The
caveat that matters most is cosmetic: GitHub files the check under another
workflow of the pull request (`CI / Projections`, say), and lists it as a job of
that workflow's run. Only a GitHub App gets a check of its own.

## What the Action does today

- **Annotations.** The Action (`collect.mjs`) prints each unexcepted violation
  as an `::error` or `::warning` workflow command, at most 20 per rule. GitHub
  keeps 10 errors and 10 warnings per step and drops the rest; the job summary
  lists everything.
- **The gate.** `enforce: true` fails the job that ran the Action when a
  required rule fails.
- **SARIF.** With `sarif: true`, the CLI writes the verification as SARIF and
  the Action uploads it to code scanning (`uploadsSarif` in `lib.mjs`), never
  from a fork's pull request, and annotates only what SARIF doesn't carry.
- **Comparisons.** The pull request workflow (`pull-request.yml`, which calls
  `pull-request-run.yml` on `workflow_run`) compares each pull request with its
  base and posts the comment, its images and the pull request artifacts. It
  never checks out or extracts a commit.

## What the spike found

The spike ran in a throwaway public repository with synthetic data, on a
same-repository pull request and on a pull request from a fork, with four
workflows:

- **In the job:** a `pull_request` job with `checks: write` that created check
  runs on the pull request's head SHA and on its merge commit, printed 12
  `::error` and 12 `::warning` workflow commands, and updated its own check run.
- **In a consumer:** a `workflow_run` job (on the first workflow's completion)
  with `checks: write` and `actions: read` that created the `Projections` check
  on the run's head SHA, then tried to update the producer job's check run.
- **A listener** on `check_run: requested_action`.
- **SARIF:** the same findings, uploaded with
  `github/codeql-action/upload-sarif`.

Each check carried a Markdown summary, 125 annotations (50 with the create, then
updates of 50 and 25) at five kinds of place (a changed line, an unchanged line
of a changed file, two files the pull request doesn't change, and a path that
doesn't exist), four `images`, three `requested_action` buttons and a
`details_url`. A ruleset required `Projections` from the GitHub Actions app. The
same workflows in a private repository, with fork pull request workflows allowed
and write tokens off, gave the same API results.

| Question                         | What happened                                                                                                                                                                                                                                                                                                                                                                               |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Who can create a check           | A user's OAuth token gets `403 You must authenticate via a GitHub App`. `GITHUB_TOKEN` with `checks: write` creates it as the `github-actions` app.                                                                                                                                                                                                                                         |
| Where it appears                 | In the github-actions check suite of the head SHA that was created first, whichever workflow owns it: `CI / Projections` with a `CI` workflow, `Projections / Projections` when the Action's own workflow happened to start first. The Actions page lists it as a job of that run, and that run's annotation count includes its annotations. A rerun files a second check beside the first. |
| Its own entry                    | Not possible with `GITHUB_TOKEN`: `check_suite` can't be chosen. The only ways are a GitHub App, or naming the Action's job `Projections` and adding to that job's own check run (below).                                                                                                                                                                                                   |
| Required checks                  | A ruleset requiring `Projections` from the GitHub Actions app (integration 15368) blocked the merge while the check failed (`BLOCKED`) and released it when a later run made it succeed (`UNSTABLE`: only other, unrequired checks failing).                                                                                                                                                |
| The merge commit                 | A check on `GITHUB_SHA` (the merge commit) is accepted but never shows on the pull request. It has to go on the pull request's head SHA.                                                                                                                                                                                                                                                    |
| Forks, in the job                | The fork's `pull_request` token is read-only: creating a check, and updating the job's own check run, both get `403 Resource not accessible by integration`.                                                                                                                                                                                                                                |
| Forks, in the consumer           | The `workflow_run` consumer, with the base repository's token, created the check on the fork's head SHA, and it shows on the pull request. The payload's `pull_requests` is empty for a fork, as the plan job already handles.                                                                                                                                                              |
| More than 50 annotations         | One create (50) and two updates (50, 25) gave 125 annotations; `annotations_count` agreed. The Checks tab shows 25 with **Load more annotations**.                                                                                                                                                                                                                                          |
| More than the step cap           | 12 `::error` and 12 `::warning` commands kept 10 of each. Check run annotations have no such cap, including on the job's own check run.                                                                                                                                                                                                                                                     |
| Files changed: changed lines     | Every annotation shows inline under its line, none collapsed: one line with annotations from four checks carried 66 cards.                                                                                                                                                                                                                                                                  |
| Files changed: outside the diff  | On an unchanged line of a changed file, GitHub adds a hunk around the line. Annotations on files the pull request doesn't change appear under **Unchanged files with check annotations** (marked Beta). A path that doesn't exist appears only in the Checks tab.                                                                                                                           |
| `details_url`                    | Ignored: GitHub sets it to the check's own page (`/runs/<id>`) whatever is sent.                                                                                                                                                                                                                                                                                                            |
| `images` and Markdown images     | In a public repository, `https://github.com/<repo>/raw/<sha>/<path>` and `https://raw.githubusercontent.com/<repo>/<sha>/<path>` render, from the `images` field and from Markdown in the summary. An Actions artifact URL doesn't (it's a zip behind sign-in). In a private repository, the same URLs to the repository's own files weren't checked by eye.                                |
| `requested_action` buttons       | Accepted when the check was created. They show only to people with write access, and the spike didn't click them. [GitHub's answer](https://github.com/orgs/community/discussions/25826#discussioncomment-3249396) is that events from the Actions app don't trigger workflows, so buttons need a GitHub App.                                                                               |
| Updating another job's check run | The consumer can add output and annotations to the producer job's check run, from a fork too, but not change its status or conclusion (`403 Check run status and conclusions can only be updated internally by GitHub Actions`).                                                                                                                                                            |
| SARIF from a fork                | Uploaded: see [the follow-up](#follow-up-sarif-from-forks), which is separate from this proposal.                                                                                                                                                                                                                                                                                           |
| Code scanning's check            | Code scanning adds its own check, named after the SARIF tool: `Projections`, from the `github-advanced-security` app. It annotated only the one result on a changed line (of four) and posted it as a review comment with **Dismiss alert**.                                                                                                                                                |

![The check's page: it sits under the CI workflow, beside that workflow's test job](../images/checks-api/check-run.png)

![The same check on the fork's pull request, created by the consumer](../images/checks-api/fork-check-run.png)

![The CI workflow's run lists the API-created checks as its jobs, and counts their annotations](../images/checks-api/borrowed-suite.png)

![Annotations on a changed line, in Files changed](../images/checks-api/annotations-changed-line.png)

![An annotation on an unchanged line of a changed file: GitHub adds a hunk around it](../images/checks-api/annotations-outside-hunk.png)

![Annotations on files the pull request doesn't change](../images/checks-api/annotations-unchanged-files.png)

![Images in the summary: raw URLs at a commit render, an Actions artifact URL doesn't](../images/checks-api/images.png)

![Code scanning annotates only new alerts on changed lines, as a review comment](../images/checks-api/code-scanning-review.png)

### API responses

What the spike's runs logged, trimmed to the calls that matter. SHAs and IDs are
the spike's.

The same-repository pull request, in the `pull_request` job:

```text
POST check-runs (head_sha: the pull request's head)          → 201
PATCH check-runs/154809082082 (50 more annotations)          → 200
PATCH check-runs/154809082082 (25 more annotations)          → 200
GET check-runs/154809082082                                   → output.annotations_count: 125
  check suite 135666962926, app github-actions; owned by workflow run "CI" (pull_request)
  this SHA's suites: CI 135666962926; Code scanning spike 135666963128; Checks spike 135666963232
POST check-runs (head_sha: GITHUB_SHA, the merge commit)     → 201
  check suite 135667161165, owned by none of the merge commit's workflow runs
PATCH check-runs/154808850801 (the job's own check run)      → 200 (output and 30 annotations kept after the job finished)
```

The pull request from the fork, in its `pull_request` job:

```text
POST check-runs (head_sha)    → 403 {"message":"Resource not accessible by integration"}
POST check-runs (merge SHA)   → 403 {"message":"Resource not accessible by integration"}
PATCH check-runs/<own job>    → 403 {"message":"Resource not accessible by integration"}
```

The same pull request, in the `workflow_run` consumer:

```text
workflow_run of "Checks spike" (pull_request), head repository: the fork, pull_requests in payload: 0
POST check-runs (head_sha: the fork's head)                  → 201
PATCH, PATCH                                                  → 200, 200; annotations_count: 125
  check suite owned by workflow run "Checks spike" (the oldest suite on that SHA this time)
PATCH check-runs/<producer job> (output, 15 annotations)     → 200
PATCH check-runs/<producer job> (conclusion: failure)        → 403 {"message":"Check run status and
  conclusions can only be updated internally by GitHub Actions. ..."}
POST statuses/<head SHA> (context "Projections (status)")    → 201
```

With a user's OAuth token, from a terminal:

```text
POST check-runs → 403 {"message":"You must authenticate via a GitHub App."}
```

`details_url`: sent as the workflow run's URL, read back as the check's own
page:

```text
details_url = https://github.com/<repository>/runs/154809300775
html_url    = https://github.com/<repository>/runs/154809300775
```

The pull request's merge state, from `gh pr view --json mergeStateStatus`, with
the ruleset requiring `Projections` from integration 15368:

```text
Projections → FAILURE   mergeStateStatus: BLOCKED
Projections → SUCCESS   mergeStateStatus: UNSTABLE   (only an unrequired check failing)
```

The pull request's checks, from GraphQL
(`checkSuites { app, workflowRun, checkRuns }`):

```text
suite 135666962926 github-actions CI: test | Projections (in-job) | Projections
suite 135666963128 github-actions Code scanning spike: sarif
suite 135666963232 github-actions Checks spike: spike-job
suite 135666998367 github-advanced-security -: Projections
```

## Code scanning and checks

They answer different questions, so SARIF stays as an option rather than the
default.

What code scanning gives that a check doesn't:

- **Alerts that persist.** An alert is tracked across commits by its
  fingerprint, listed under the Security tab, and closes when fixed. A check
  belongs to one commit.
- **Dismissals.** Anyone with access can dismiss an alert with a reason, and it
  stays dismissed.
- **Pull request review comments** on new alerts, and merge protection by
  severity in rulesets.
- **A shared place** with the repository's other analysis tools.

What a check gives that code scanning doesn't:

- **Every repository.** Code scanning needs GitHub Code Security in a private
  repository. Checks need nothing.
- **The whole verdict.** A conclusion that a ruleset can require, and a summary
  with every projection's rules, counts and links. Code scanning's check says
  only how many new alerts the pull request adds.
- **Findings outside the diff.** Code scanning annotates new alerts on changed
  lines only. A rule a pull request breaks somewhere it didn't edit (a new
  import elsewhere, a removed module) shows only as a count.
- **Exceptions in one place.** Projections records accepted violations in the
  rules file, reviewed like code (`projections enforce --record`). A code
  scanning dismissal is a second record, kept by GitHub, that the rules file
  doesn't know about.

## The design

### Who creates it

A new job in `pull-request-run.yml`, beside compare, publish and comment, with
`checks: write` and `actions: read`. It reads the pull request run's artifact
(the manifest and each `verifications/<id>.json`) and creates one check run on
the run's head SHA. It checks out nothing and runs no extractor, so the
[invariant](../../../CONTRIBUTING.md#invariants) holds: the producer projects
its own commit, and the consumer only combines artifacts.

The Action itself doesn't create the check. Its job runs the repository's build
and, on a fork's pull request, has a read-only token. It still runs last in CI,
after the build and tests, and nothing it does changes.

The check job is a dependency-free Node script like the Action's others. It
downloads nothing but the artifact, which the consumer already reads.

### Its name and place

The check is named `Projections`, with a `check-name` input to change it. It
appears as `<some workflow> / Projections`: GitHub chooses the workflow, and
`GITHUB_TOKEN` can't change that. The setup guide says so, with a screenshot,
and says to require it by name with **GitHub Actions** as the source.

Code scanning's check is also named `Projections` when `sarif: true`, from a
different app. A required check that names its source tells them apart.

### Its conclusion

| Conclusion | When                                                                                                                                                                                                |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `success`  | Every projection's rules pass or only warn, and no projection failed (or `fail-on-error` is off).                                                                                                   |
| `failure`  | A required rule fails and `enforce` is on, a stale, moved or loose exception fails a rule, rules couldn't be enforced, or a projection failed with `fail-on-error` on.                              |
| `neutral`  | Rules fail but `enforce` is off: reported, not gating. A required check counts `neutral` as passing, which is what `enforce: false` means.                                                          |
| `failure`  | The run finished without an artifact: the build failed before the Action ran, or the Action failed. The title says which run, so a required check never passes for a commit Projections didn't see. |

The check is created only for a pull request's newest run: the plan job already
skips runs a pull request has moved on from. `skipped` is never used, since a
required check counts it as passing.

Once the check carries the gate, the Action's `enforce` no longer needs to fail
the build job. In v0 it still does, so nothing changes for anyone who doesn't
turn the check on. In the next major version, `enforce` decides the check's
conclusion and the Action's job fails only for `fail-on-error`.

### Its summary

- **Title:** the verdict in a line: `2 rules fail in api-routes`, or
  `All 14 rules pass in 3 projections`.
- **Summary** (up to 64 KB): the structural rules section the job summary
  already has (`verificationMarkdown`), each projection's enforcement, rule
  counts and unexcepted violations, then links to the pull request's comment,
  its Artifacts tab and the run's artifact. The links go here because
  `details_url` is ignored. Past the limit, the list ends with how many more
  there are, as the job summary does.
- **Text:** the excepted violations, collapsed in the job summary today.
- **No images.** Raw URLs at a commit rendered in a public repository, a private
  one wasn't checked, and the comment already shows them. A later change can add
  them.

### Its annotations

One per unexcepted violation, where the CLI located it, else at its rule in the
rules file, with the same title and message as today's annotations: `failure`
for a required rule, `warning` for an advisory one, `notice` for an inconclusive
one. They're sent in batches of 50, the first with the create and the rest as
updates.

Files changed shows every annotation in full and can't collapse them, so the
check keeps a cap per rule and one for the check (constants in the integration's
`constants.ts`), and the summary lists everything past them. Their lines come
from the commit the Action projected, the pull request's merge commit, as
today's do; where the base branch changed the same file, a line can be off by
the base's edits.

With `sarif: true`, code scanning annotates the violations and the check
doesn't, so each shows once. It still carries the conclusion and the summary.

Once the check is on, the Action's own violation annotations repeat it. A new
Action input, `annotations: false`, turns them off; the setup guide sets it
alongside the check, and the next major version makes it the default.

### Forks

The consumer creates the check with the base repository's token, on the fork's
head SHA, after the fork's run completes. The fork's run needs no new
permission. Nothing in the consumer runs the fork's code.

As with any check a GitHub Actions workflow reports, a fork's pull request can
add a workflow with a job named `Projections`, and that job's check comes from
the same app. A required `Projections` check is as strong as the repository's
approval rules for fork workflows, as every Actions check is.

### Permissions

| Job                                | Needs                                                                     |
| ---------------------------------- | ------------------------------------------------------------------------- |
| The Action                         | No change: `contents: read`, plus `security-events: write` with `sarif`.  |
| The pull request workflow's caller | `checks: write` added to the permissions it grants the reusable workflow. |
| The new check job                  | `actions: read` (the artifact) and `checks: write`.                       |

A caller that doesn't grant `checks: write` would fail the reusable workflow, so
the check is opt-in (`check: true`) until the next major version.

### Migration and defaults

1. **v0, opt-in.** `check: true` on the pull request workflow adds the check.
   The Action is unchanged; `annotations: false` is available to drop the
   duplicate annotations.
2. **The next major version.** The check is on by default, the caller grants
   `checks: write`, `enforce` decides the check's conclusion rather than failing
   the build job, and the Action no longer prints violation annotations.
   `check: false` and `annotations: true` restore the old behaviour.

`sarif` keeps its meaning throughout.

## Alternatives

- **Annotations on the job's own check run.** The spike's consumer added output
  and annotations to the producer job's check run, from a fork too, past the
  step cap. That would lift the cap without a new check, but the conclusion
  stays the job's (an update to it is refused), the summary on a job's check run
  isn't where readers look, and it needs the producer's job ID. Worth it only if
  a separate check proves unwelcome.
- **A commit status.** In the spike, a status the consumer posted with
  `statuses: write` showed as an entry of its own, under no workflow, and kept
  its link. It carries 140 characters and no annotations, so it could stand
  beside the check later, for the link to the Artifacts tab.
- **A GitHub App.** Its own check suite (`Projections` alone in the list),
  `details_url`, buttons that work, and images it can host. It also means
  installing and running an app, so it's out of scope here.

## Follow-up: SARIF from forks

This is a separate finding, not part of the proposal, and needs its own change.

The Action skips the SARIF upload on a fork's pull request (`uploadsSarif` in
`lib.mjs` returns false when the head repository differs), and the
[structural verification guide](../../guides/structural-verification.md#sarif-and-code-scanning)
and the [CI setup](../../setup/ci.md) say a fork's token can't upload. In the
spike's public repository, `github/codeql-action/upload-sarif@v3` in the fork's
`pull_request` run, whose token couldn't create a check run (403 above), logged
`Successfully uploaded results`. Code scanning then listed an analysis for the
pull request's merge ref with all four results, and posted its check and review
comment on the pull request:

```text
GET code-scanning/analyses → refs/pull/2/merge  Projections  results=4
GET code-scanning/alerts?ref=refs/pull/2/merge → 4 open (spike/changed.txt:2, :40, README.md:1, services.json:3)
check run "Projections", app github-advanced-security: failure, "1 new alert including 1 error"
```

Before the Action uploads from forks, check it in a private repository too (the
spike's fork ran only in the public one), and check what code scanning does with
an upload from a fork that later closes unmerged. If it holds, `uploadsSarif`
can drop the fork condition and the docs their sentence about forks.

## Open questions

- Whether the check's default name should differ from code scanning's
  (`Projections rules`, say) rather than relying on the source to tell them
  apart.
- Whether to create the check `in_progress` when the pull request's run starts
  (a `workflow_run: requested` trigger), so a required check shows it's coming
  rather than **Expected**.
- Whether images in the check are worth it for public repositories.
