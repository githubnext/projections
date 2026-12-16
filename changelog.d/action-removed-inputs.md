---
section: behaviour-changes
---

- **The Action's deprecated `comment` and `snapshots-*` inputs are removed** (#PR). Deprecated in 0.6.0, they did more than project the commit the job checked out. A step that still sets one now fails before it installs or projects anything, with an error that names the command that replaces it and shows the job to add, with the step's values carried over. Set as they did nothing (`comment: false`, say), they fail too: remove them from the step. GitHub's own warning about an input the Action doesn't declare would otherwise have been the only sign. For each input:
  - **`comment`**: call the pull request workflow, `githubnext/projections/.github/workflows/pull-request.yml@v0`, from a workflow of its own on `workflow_run`, which comments with what the pull request changes compared with its base branch, and drop `pull-requests: write` from the job that projects. See [Pull request comments](docs/setup/pull-request-comments.md).
  - **`snapshots-commit`**: add a job that runs `githubnext/projections/publish@v0` after the one that projects, with `contents: write`, and drop `contents: write` from the job that projects. See [Publishing snapshots](docs/setup/ci.md#publishing-snapshots).
  - **`snapshots-path`**: becomes publish's `path`.
  - **`snapshots-commit-message`**: becomes publish's `message`.
  - **`snapshots-branch`**: becomes publish's `branch`, in the same publish job, which commits a pull request's snapshots under `pull/<number>/` on that branch.
  - **The `snapshots-commit` output** is gone with them: read publish's `commit` output instead.
