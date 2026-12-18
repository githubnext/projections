# Projections compare

`githubnext/projections/compare@v0` compares a pull request's Projections run
with the base branch's, from their artifacts alone. It finds the pull request
run's artifact (`run-id`, by default the `workflow_run` that triggered the job)
and the base branch push run's artifact for the commit the merge commit merges
into (in a stack, where the base branch is the head of the pull request below,
that pull request's run's artifact when its merge commit has exactly the base
commit's files), checks each manifest against the run, repository and commits
GitHub reports, and skips a run the pull request has moved on from. It then
compares each projection's saved extractions and draws what changed, light and
dark (with `apng`, also as looping animated PNGs), and uploads the comparison as
an artifact for the [comment](../comment/README.md) and
[publish](../publish/README.md) commands. It never extracts, checks out or
fetches a commit, and needs only `actions: read`, `contents: read` (to read the
merge commit's parents) and `pull-requests: read` (to tell which pull request
the run is for).

Most repositories use it through the pull request workflow, which wires the
three together: see
[Pull request comments](../docs/setup/ci.md#pull-request-comments) and the
[reference](../docs/reference/github-action.md#compare). Its scripts are in
[`packages/integrations/github-action/src/pull-request/`](../packages/integrations/github-action/src/pull-request/).
