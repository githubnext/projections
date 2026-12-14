---
section: highlights
---

- **The pull request comment links the interactive viewers** (#PR). `githubnext/projections/comment@v0` has a new `html-artifact-url` input: given the compare command's `html-artifact-url` output, the sticky comment (and the job summary) adds an **Open the viewers** link to the artifact holding each changed projection's `<id>.html` viewer. The pull request workflow passes it, so with `html: true` its comment links the viewers; without the input, the comment is as before. See [Pull request comments](docs/setup/pull-request-comments.md).
