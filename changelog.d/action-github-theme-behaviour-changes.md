---
section: behaviour-changes
---

- **Pull request comments draw their images in GitHub's theme** (#NNNN). The compare command and the pull request workflow draw each changed projection's images, animated images and `html` viewers in the built-in theme `github`, light and dark, rather than Projections' own, so they look like the pull request page they sit on. A new `theme` input names another, a built-in theme's name or a theme seed's JSON, and empty draws them in Projections' own as before. See [pull request comments](docs/setup/pull-request-comments.md).
