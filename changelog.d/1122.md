---
section: authoring
---

- **The Action's images can be capped with `max-width`**. The project command (for `snapshots`), the compare command and the pull request workflow take an optional `max-width`, the most each image's width is in CSS pixels, passed to the CLI as `--max-width`; wider content is scaled down to fit. Left empty (0 in the workflow), the images hug their content up to the CLI's 4000 pixels, as before, and nothing new is passed, so an older CLI draws them as it did. GitHub shows a comment's or summary's images at its column's width anyway, so lowering it mainly changes the full-size image you get on click. See [Snapshots](docs/setup/ci.md#snapshots) and [Pull request comments](docs/setup/pull-request-comments.md).
