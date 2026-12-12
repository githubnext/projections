# Projections publish

`githubnext/projections/publish@v0` commits the snapshots a Projections run
rendered (the project command's `snapshots` input) to your repository through
the GitHub API. Run it in a job of its own after the job that projects, so that
job alone needs `contents: write`:

```yaml
publish:
  needs: projections
  if: github.event_name == 'push'
  runs-on: ubuntu-latest
  permissions:
    contents: write
  steps:
    - uses: githubnext/projections/publish@v0
```

On a push to the default branch it commits changed images to `path` (by default
`.github/projections/snapshots`), unless the branch moved on; with `branch`, to
that dedicated branch instead, and a pull request's under `pull/<number>/`
there. It commits only snapshots of the run's own event (the pushed commit, or
the pull request at its head) and checks each image is the PNG its index lists,
since they may come from another job's artifact. It extracts nothing and runs no
Git command. See
[Publishing snapshots](../docs/setup/ci.md#publishing-snapshots) and the
[reference](../docs/reference/github-action.md#publish). Its script is
[`publish.mjs`](../packages/integrations/github-action/src/publish.mjs).
