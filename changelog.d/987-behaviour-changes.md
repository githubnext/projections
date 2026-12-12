---
section: behaviour-changes
---

- **The Action's `comment` input is deprecated** (#987). It still posts the run's own summary in this release, with a warning, and will be removed in the next. Call the pull request workflow from a workflow on `workflow_run` instead, which comments with what the pull request changes compared with its base branch, and drop `pull-requests: write` from the job that projects. See [Pull request comments](docs/setup/pull-request-comments.md).
