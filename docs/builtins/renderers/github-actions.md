# GitHub Actions

This renderer lays out a GitHub Actions workflow the way it runs: what triggers
it, which jobs wait on which, what each job runs on and uses, and every run its
matrix starts. Across a pull request, it shows how the workflow's shape
changes—a job that now waits on another, a trigger that gains a branch, or a
matrix that loses an entire column of runs.

<!-- generated: facts -->

- Name: `github-actions`
- Draws: [`dag/v0`](../../reference/schemas/dag.md)
- Comparison modes: Diff, Side by side; a comparison opens in Diff
- Package: `@githubnext/projections-renderer-github-actions`

<!-- end generated: facts -->

## When to use it

Use this renderer to review changes to a GitHub Actions workflow extracted with
[`github-actions-jobs`](../extractors/github-actions-jobs.md). It handles both
single-job workflows with a large matrix and long pipelines of jobs linked by
`needs`. For any other `dag/v0` extraction, or if you want to see a workflow as
a plain job graph, use [`dag`](graph.md#dag).

Built-in extractors that use it by default:

<!-- generated: extractors -->

| Built-in extractor                                            | Its default `renderer` |
| ------------------------------------------------------------- | ---------------------- |
| [`github-actions-jobs`](../extractors/github-actions-jobs.md) | `github-actions`       |

<!-- end generated: extractors -->

## What it draws

- **Start card.** Placed at the top, it names the workflow and lists each event
  that triggers it (`push`, `pull_request`, `schedule`, `workflow_dispatch`…)
  with readable filters: `branches main nightly`, `not paths .github .vscode`,
  `types opened`, a schedule's `cron`, or a dispatch's `inputs`. Arrows connect
  the start card to every job with no prerequisites.
- **Job cards.** Laid out in layers according to `needs`, with an arrow from
  each job to every job that waits on it. Jobs with no ordering dependencies sit
  side by side beneath the start card. Each card shows:
  - whether it is a job, a matrix job, or a reusable workflow call, along with
    its timeout (`⏱ 40 min`);
  - when a job's name interpolates matrix values, the naming pattern with
    placeholders for those values (`Build on ‹os› for ‹label›`);
  - **Calls** (the reusable workflow), **Runs on**, **If**, **Environment**,
    **Container**, and **Services** when declared;
  - **Steps**: the actions its steps use, with their versions and how many steps
    use each (`actions/setup-dotnet@v5 ×2`), followed by how many steps run a
    command. Shell commands themselves aren't listed.
- **Matrix grid.** Varying dimensions form the grid axes: the runner's dimension
  (when `runs-on` is `${{ matrix.<key> }}`), or otherwise the dimension with the
  most values, runs down the rows; the next runs across the columns; any
  additional dimensions produce one grid per combination of their values. Each
  cell represents one run, labeled with the values that distinguish it
  (`macos-15 · TransparentCompiler`), with its full evaluated name shown on
  hover.
  - Combinations removed by `exclude` appear as hatched gaps.
  - Standalone runs added by `include` are listed after the grid.
  - Values shared by every run are listed once under **Every run**.
  - The matrix header shows the run count along with any non-default policy
    (`fail-fast off`, `at most 2 at once`).
- **Runtime expressions.** Expressions that can only be evaluated during a run
  stay exactly as written, styled as code on a muted background. A matrix built
  from `fromJSON`, a `needs` output, or an `if:` condition is shown verbatim
  rather than guessed.

## What a comparison shows

Comparisons open in Diff mode and also support Side by side.

In **Diff** mode, added jobs, needs, events, filters, actions, and runs are
highlighted, while removed ones are drawn dashed in the removed color—dashed
means removed and nothing else. A value that changes in place, such as a timeout
or an action's version, reads old → new.

Matrix axes combine the values from both revisions, so adding or removing
dimension values reads as rows, columns, or entire grids appearing or
disappearing. For example, narrowing `dotnet-version: [8.x, 9.x, 10.x]` to
`[10.x]` removes the `8.x` and `9.x` columns, and the run count reads
`18 runs → 6 runs`. Each run is matched by its position in the grid and marked
modified when its name, runner, or other values change.

In **Side by side** mode, each pane renders its own revision and tints elements
that differ from the other side whenever the host's change highlighting is on.

The summary bar counts jobs and needs, plus the runs those jobs start whenever a
matrix results in more than one run per job (`2 jobs · 7 runs`).

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "github-actions-jobs",
  "id": "github-actions-jobs",
  "inputs": {
    "workflowPath": ".github/workflows/ci.yml"
  },
  "renderer": "github-actions",
  "title": "GitHub Actions jobs"
}
```

<!-- end generated: definition -->

## Limitations

- It draws the declared workflow rather than an actual run: `if:` conditions,
  outputs, and statuses aren't evaluated, and jobs inside a reusable workflow
  aren't drawn.
- A matrix that can only be resolved at run time (`${{ fromJSON(...) }}`), or
  one with more than 256 combinations, is described rather than expanded.
- Very large matrices produce wide cards; zoom out or scroll to see them in
  full.

## Related

- [`github-actions-jobs`](../extractors/github-actions-jobs.md) — the extractor
  that targets this renderer.
- [`graph`](graph.md) — its `dag` presentation draws the same extraction as a
  plain job graph.

## How it works

See the [package README](../../../packages/renderers/github-actions/README.md)
for details on the view and how it's tested.

## Build your own

Build a custom renderer when a job graph isn't the view you need—for example, a
timeline of a workflow's actual run durations or a table of every run across
several workflows. Start from the
[minimal template](../../../examples/renderers/minimal/README.md) or follow
[develop a renderer](../../guides/develop-a-renderer.md) with the
[renderer kit](../../guides/renderer-kit.md), and declare that it accepts
`dag/v0`.
