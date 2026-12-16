---
section: viewer
---

- **`--pr-artifact FILE`: a page for a pull request's Artifacts tab** ([#1181](https://github.com/githubnext/projections/issues/1181)). `projections show` and `compare` write the interactive viewer as an `embedded_html` artifact that GitHub's preview runs: GitHub's look, light or dark with the reader's system; its engine as JavaScript and its renderer frames as `srcdoc`, since the preview allows no WebAssembly, Workers or `blob:` frames; the selection's details docked beside the view. It opens in one step: its own still of the view in GitHub's look, drawn light and dark at the preview's size, waits where the drawing will be and fades into it, with no white flash or loading screens in between, and the comparison is presented as saved rather than computed again in the browser. Where its scripts can't run, that still and the change list show after a moment; GitHub's code view opens on a short note of what the file is. Custom renderers are left out.
