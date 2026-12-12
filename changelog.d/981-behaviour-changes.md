---
section: behaviour-changes
---

- **The Action's `snapshots-commit`, `snapshots-path`, `snapshots-commit-message` and `snapshots-branch` inputs are deprecated** (#981). They still work in this release, with a warning that shows the job that replaces them, and will be removed in the next. Move them to a job that runs `githubnext/projections/publish@v0` after the one that projects, with `contents: write` (`snapshots-path` becomes `path`, `snapshots-commit-message` becomes `message`, `snapshots-branch` becomes `branch`), and drop `contents: write` from the job that projects. See [Publishing snapshots](docs/setup/ci.md#publishing-snapshots).
