---
section: viewer
---

- **`--pr-artifact FILE`: a page for a pull request's Artifacts tab** ([#1181](https://github.com/githubnext/projections/issues/1181)). `projections show` and `compare` write the interactive viewer as an `embedded_html` artifact that GitHub's preview runs: GitHub's look, light or dark with the reader's system; its engine as JavaScript and its renderer frames as `srcdoc`, since the preview allows no WebAssembly, Workers or `blob:` frames; the selection's details docked beside the view. With `--png`, its images (both with `--theme light,dark`) and the change list come first, which is what shows wherever its scripts can't run, and what GitHub's code view opens on after a short note of what the file is. Custom renderers are left out.
