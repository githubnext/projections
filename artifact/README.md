# Projections artifact

`githubnext/projections/artifact@v0` publishes each projection a pull request
changes as a
[pull request artifact](https://docs.github.com/pull-requests/reference/pull-request-artifacts),
in the pull request's **Artifacts** tab: the page the
[compare](../compare/README.md) command writes with `pr-artifacts: true`, an
interactive viewer in GitHub's look that shows the comparison's images and list
of changes first. Each artifact is named `<prefix>.<projection id>` and tied to
the compared head commit. It updates them on each run, removes its own once the
pull request no longer changes their projection, and does nothing for a run the
pull request has moved on from or one still waiting for its base. It needs only
`pull-requests: write`.

It runs in its own job, or as a step beside [comment](../comment/README.md) in
the comment's job, which has that permission already; give comment its
`artifacts` output (`pr-artifacts`) so the comment links each artifact. Readers
see the Artifacts tab once they turn on the Pull Request Artifacts feature
preview; the comment and its images stay the default.

Its script is
[`publish-artifacts.mjs`](../packages/integrations/github-action/src/pull-request/publish-artifacts.mjs).
