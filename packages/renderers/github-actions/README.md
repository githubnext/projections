---
description: "Built-in GitHub Actions renderer: a workflow's triggers, its jobs and their needs, and each matrix as a grid of runs"
---

# GitHub Actions renderer

`@githubnext/projections-renderer-github-actions` renders a GitHub Actions
workflow—or a comparison of two revisions—from the `dag/v0` extraction produced
by the [`github-actions-jobs`](../../extractors/github-actions-jobs/README.md)
extractor. It handles the `github-actions` definition renderer name and is built
on the [renderer kit](../kit/README.md), using kit cards, change pills, and
regions arranged with the kit's layered graph layout.

## What it shows

- **Start card.** Shows the workflow's name and lists each trigger event
  (`push`, `pull_request`, `schedule`, `workflow_dispatch`…) with readable
  filters (`branches main nightly`, `not paths .github`), with arrows connecting
  it to every job with no prerequisites.
- **Job cards.** Laid out in the order defined by `needs`, so jobs with no
  ordering dependencies sit side by side beneath the start card. Each card shows
  whether it is a job, a matrix job, or a reusable workflow call, along with its
  timeout, the naming pattern when its name interpolates matrix values
  (`Build on ‹os›`), runner, `if:` condition, environment, container, services,
  called reusable workflow, and a step summary: the actions used with their
  versions and step counts (`actions/setup-dotnet@v5 ×2`), followed by how many
  steps run a command.
- **Matrix grid.** Varying dimensions form the grid axes: the runner's dimension
  (or otherwise the dimension with the most values) runs down the rows, the next
  runs across the columns, and any additional dimensions produce one grid per
  combination of their values. Each cell represents one run, labeled with the
  values that distinguish it (`macos-15 · TransparentCompiler`), with its
  evaluated name shown on hover. Combinations removed by `exclude` appear as
  hatched gaps, standalone runs added by `include` are listed after the grid,
  and values shared by every run are listed once (`Every run`). The run count
  and any non-default policy (`fail-fast off`, `at most 2 at once`) appear in
  the matrix header.
- **Runtime expressions.** Expressions that can only be evaluated at run time
  stay as written, styled as code on a muted background. A matrix built with
  `fromJSON`, a `needs` output, or an `if:` condition is shown verbatim rather
  than guessed.
- **Summary bar.** Reports jobs and needs in the host's summary bar, plus the
  runs those jobs start whenever a matrix results in more than one run per job
  (`2 jobs · 7 runs`).

## Comparisons

Supports Diff (the default) and Side by side. In Diff mode, added jobs, needs,
events, filters, actions, and runs are highlighted, while removed ones are
dashed in the removed color—dashed means removed and nothing else. A value that
changes in place reads old → new. Matrix axes combine the values from both
revisions, so adding or removing dimension values reads as rows, columns, or
grids appearing or disappearing, with each run matched by its position in the
grid (`18 runs → 6 runs`). In Side by side mode, each pane renders its own
revision and tints what differs from the other side while the host's change
highlighting is on.

## Development

```sh
npm run tools -- build packages/renderers/github-actions
npm run tools -- test packages/renderers/github-actions                                   # grid, model, cards and summary
npm run tools -- test packages/renderers/github-actions --browser chromium-desktop        # layout and diff in the real frame
```

[`scenarios.json`](scenarios.json) defines the gallery's scenarios from the
extractor's fixtures: a build matrix narrowed to one runtime, a release pipeline
that gains a signing job, and a single revision of a build and test workflow.
