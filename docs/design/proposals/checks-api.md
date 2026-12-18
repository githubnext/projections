# Proposal: a Projections check

Status: **proposal**. Nothing here is implemented. It proposes that the pull
request workflow report structural verification as a check run named
`Projections`, created with the Checks API, and it records what a spike found
about doing that with a workflow's `GITHUB_TOKEN`.

## Recommendation

Add a `Projections` check, created by the pull request workflow's consumer
(`workflow_run`) from the artifact the Action already uploads, behind an opt-in
input in v0 and on by default in the next major version. It carries the
verification's verdict as its conclusion, a summary of every projection's rules,
and an annotation for each violation, without the 10-per-step cap. Keep
`sarif: true` as an opt-in for teams that want code scanning alerts. Don't send
`images` (they rendered in a public repository; a private one wasn't checked),
`requested_action` buttons (GitHub says a click on a GitHub Actions check starts
no workflow) or a `details_url` (GitHub replaces it with the check's own page).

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

The spike ran in a throwaway public repository,
[quitepicky/projections-checks-spike](https://github.com/quitepicky/projections-checks-spike),
with synthetic data, on a
[same-repository pull request](https://github.com/quitepicky/projections-checks-spike/pull/1)
and a
[pull request from a fork](https://github.com/quitepicky/projections-checks-spike/pull/2).
Two workflows created check runs with `GITHUB_TOKEN`
([`spike/check.mjs`](https://github.com/quitepicky/projections-checks-spike/blob/main/spike/check.mjs)):
the `pull_request` job itself and a `workflow_run` consumer. A third listens for
`check_run: requested_action`, and a fourth uploads the same findings as SARIF.
The same workflows in a private repository, with fork pull request workflows
allowed and write tokens off, behaved the same way.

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
| `requested_action` buttons       | Accepted when the check was created. They show only to people with write access, and the spike didn't click them; its `check_run: requested_action` listener stays in the repository for that. [GitHub's answer](https://github.com/orgs/community/discussions/25826#discussioncomment-3249396) is that events from the Actions app don't trigger workflows, so buttons need a GitHub App.  |
| Updating another job's check run | The consumer can add output and annotations to the producer job's check run, from a fork too, but not change its status or conclusion (`403 Check run status and conclusions can only be updated internally by GitHub Actions`).                                                                                                                                                            |
| SARIF from a fork                | In the public repository, `upload-sarif` from the fork's read-only `pull_request` run succeeded and code scanning analysed `refs/pull/2/merge`. The Action's `uploadsSarif` skips that case, and the docs say the token can't upload; that's for a separate change to check, private repositories included.                                                                                 |
| Code scanning's check            | Code scanning adds its own check, named after the SARIF tool: `Projections`, from the `github-advanced-security` app. It annotated only the one result on a changed line (of four) and posted it as a review comment with **Dismiss alert**.                                                                                                                                                |

![The check's page: it sits under the CI workflow, beside that workflow's test job](../images/checks-api/check-run.png)

![The same check on the fork's pull request, created by the consumer](../images/checks-api/fork-check-run.png)

![The CI workflow's run lists the API-created checks as its jobs, and counts their annotations](../images/checks-api/borrowed-suite.png)

![Annotations on a changed line, in Files changed](../images/checks-api/annotations-changed-line.png)

![An annotation on an unchanged line of a changed file: GitHub adds a hunk around it](../images/checks-api/annotations-outside-hunk.png)

![Annotations on files the pull request doesn't change](../images/checks-api/annotations-unchanged-files.png)

![Images in the summary: raw URLs at a commit render, an Actions artifact URL doesn't](../images/checks-api/images.png)

![Code scanning annotates only new alerts on changed lines, as a review comment](../images/checks-api/code-scanning-review.png)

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

## Open questions

- Whether the check's default name should differ from code scanning's
  (`Projections rules`, say) rather than relying on the source to tell them
  apart.
- Whether to create the check `in_progress` when the pull request's run starts
  (a `workflow_run: requested` trigger), so a required check shows it's coming
  rather than **Expected**.
- Whether images in the check are worth it for public repositories.
