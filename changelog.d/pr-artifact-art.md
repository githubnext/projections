---
section: viewer
---

- **A pull request artifact's source opens with the Projections mark** (#NUMBER). The `--pr-artifact` page's opening comment, which GitHub's Code view shows first, now starts with the Projections mark drawn in `#` and spaces, 32 columns wide, above the lines that say what the file is. It's on by default; `--no-pr-artifact-art` on `show` and `compare` leaves it out, as does `pr-artifact-art: false` on the compare command and the pull request workflow. The page itself, in the Artifacts tab's preview, is unchanged; see [Pull request artifacts](docs/setup/pull-request-artifacts.md#what-a-reader-sees).
