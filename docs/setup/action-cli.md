# Running the Action's CLI

The project command (`githubnext/projections@v0`) and the compare command
(`githubnext/projections/compare@v0`) each install the Projections CLI. To run
that CLI in a later step of the same job, give the step an `id` and use its
`cli-path` output:

```yaml
- id: projections
  uses: githubnext/projections@v0
- run: '"$PROJECTIONS_CLI" --version'
  env:
    PROJECTIONS_CLI: ${{ steps.projections.outputs.cli-path }}
```

Pass the path through `env`, as above, rather than writing the expression into
the script. Use `cli-path` rather than a path under `$RUNNER_TEMP`: where the
Action installs the CLI isn't part of its interface. Its `cli-version` output is
the CLI's `--version`. The
[GitHub Action reference](../reference/github-action.md) lists every output.
