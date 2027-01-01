# Projections artifact

`githubnext/projections/artifact@v0` publishes each projection a pull request
changes as a
[pull request artifact](https://docs.github.com/pull-requests/reference/pull-request-artifacts),
in the pull request's **Artifacts** tab: the page the
[compare](../compare/README.md) command writes with `pr-artifacts: true`, an
interactive viewer in GitHub's look that shows the comparison's images and list
of changes first. Each artifact is named after its projection's title
(`Code breakdown projection`) and tied to the compared head commit. It updates
them on each run, removes its own once the pull request no longer changes their
projection, and does nothing for a run the pull request has moved on from or one
still waiting for its base. It needs only `pull-requests: write`.

It runs in its own job, or as a step beside [comment](../comment/README.md) in
the comment's job, which has that permission already; give comment its
`artifacts` output (`pr-artifacts`) so the comment links each artifact. Readers
see the Artifacts tab once they turn on the Pull Request Artifacts feature
preview; the comment and its images stay the default.
[Pull request artifacts](../docs/setup/pull-request-artifacts.md) explains what
readers see and how to turn it on.

## Security

Make the comparison where the pull request's code can't reach it. A pull request
controls its own `pull_request` workflow, a fork's included: whatever that run
uploads, it chose, so a comparison made there could be any HTML at all, which
this command would then publish under the workflow's account. Run
[compare](../compare/README.md) in the `workflow_run` workflow, from the default
branch, as the
[pull request workflow](../.github/workflows/pull-request-run.yml) does: the
pages are then the CLI's own, made from the pull request's extractions. The pull
request's code (its custom extractors) runs only in its `pull_request` run,
which has no write token, and only the job that publishes holds
`pull-requests: write`.

What it reads from the comparison it still checks: the comparison must be of the
run that triggered this one, at the head the pull request is still at; names are
GitHub's characters; each page must match the SHA-256 the index lists and fit
GitHub's size limit. It updates and removes only artifacts its `creator` made
under a name it gives a projection in the comparison. GitHub previews each page
in a sandboxed frame with no network.

Its script is
[`publish-artifacts.mjs`](../packages/integrations/github-action/src/pull-request/publish-artifacts.mjs).
