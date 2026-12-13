# Pull request comments

To show reviewers what a pull request changes on the pull request itself, add a
second workflow that runs when the one with the Projections step completes. It
calls the pull request workflow,
`githubnext/projections/.github/workflows/pull-request.yml`, pinned at the same
version as the step:

```yaml
# .github/workflows/projections-pull-request.yml
name: Projections pull request
on:
  workflow_run:
    workflows: [Projections] # the name of the workflow that runs the Action
    types: [completed]
concurrency:
  group: projections-pull-request-${{ github.event.workflow_run.head_repository.full_name }}-${{ github.event.workflow_run.head_branch }}
  cancel-in-progress: true
permissions: {}
jobs:
  pull-request:
    if: github.event.workflow_run.event == 'pull_request'
    uses: githubnext/projections/.github/workflows/pull-request.yml@v0
    permissions:
      actions: read # compare: the runs and their artifacts
      contents: write # publish: the images, on projections-snapshots
      pull-requests: write # comment
```

It runs three jobs, each with only the permissions it needs:

1. **compare** (`actions: read`, `contents: read`, `pull-requests: read`) finds
   the pull request run's artifact (its merge commit) and the base branch's push
   run's artifact for the commit that merge commit merges into, checks each
   manifest against the run, repository and commits GitHub reports, and skips a
   run the pull request has moved on from. It compares each projection's saved
   extractions with
   `projections compare --before-extraction … --after-extraction …`, using the
   newer of the two CLI releases that produced them, and draws each changed
   projection light and dark, in the browser's sandbox, with the built-in
   renderer for its schema. Only its first step gets the token.
2. **publish** (`contents: write`, `pull-requests: read`) commits the images
   under `pull/<number>/compare/` on the `snapshots-branch` input's dedicated
   branch (by default `projections-snapshots`; empty skips it, and the comment
   links the comparison artifact instead).
3. **comment** (`pull-requests: write`) creates or updates the one sticky
   comment, or deletes it when the pull request changes no projection.

So the workflow that runs the Action must run on `push` to the base branch as
well as on `pull_request`, as [the step](ci.md#the-step) does. When the base
branch's run hasn't projected its commit yet, the comment says so and never
extracts it; it updates when the pull request's workflow next completes. A pull
request that changes a projection's definition can't be compared from saved
extractions, so the comment shows its head alone. A projection with a custom
comparator is listed as not compared: CI's artifacts don't carry its
comparator's rules yet, and Projections never compares it with the wrong ones.
Custom renderers aren't in the artifacts either, so each projection is drawn
with the built-in renderer for its schema. Because `workflow_run` runs the
default branch's workflow with the base repository's token, and nothing checks
out or extracts the pull request, pull requests from forks get the comment too.

**Interactive viewers.** With `html: true` (an input of the workflow and of the
compare command), compare also exports each projection the pull request changes
as a self-contained HTML viewer, `<id>.html`, drawn with the same built-in
renderer as the images and needing no server or network. It uploads them
together as the `projections-comparison-html` artifact (an unarchived artifact
holds a single file, so they're in one archive), and lists them in its `html`
output. The workflow passes `html` and `html-artifact-url` on as outputs, and
compare's `cli-path` output names the CLI it installed, for later steps of its
job.

To arrange the jobs yourself, use the commands directly, for example
`githubnext/projections/compare@v0` in a job with `actions: read`,
`contents: read` and `pull-requests: read`, then
`githubnext/projections/comment@v0` in a job with `pull-requests: write` (and
`actions: read` outside `workflow_run`, to read the compared run). Each binds
the pull request an artifact names to the one GitHub associates with the run,
and refuses anything ambiguous.

The commands' inputs and outputs are in the
[GitHub Action reference](../reference/github-action.md#compare).

To post a Mermaid diagram instead of images, or beside them, draw the compare
command's comparisons with a script of your own:
[Draw a comparison as Mermaid](../guides/mermaid.md#on-pull-requests) has one,
and a workflow that posts it.
