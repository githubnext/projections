---
section: fixes
---

- **A custom renderer rebuilds after any change to its sources** (#PR). Deciding whether a renderer's bundle was current compared only its newest source's modification time and the number of files, over at most 2,000 entries, so an edit past that limit, a rename that kept every timestamp, or a folder it couldn't read left the viewer and VS Code showing the old bundle. Sources are now compared by each file's path, size and modification time, the scan covers 10,000 files and folders, and a scan that can't see everything never counts as unchanged: opening the projection builds it, and a change the scan can't rule out says so in the build's output (save a source to rebuild, or narrow `renderer.sources`). Showing a projection again, in the same session or a later one, builds only if its sources differ from those its last successful build read.
