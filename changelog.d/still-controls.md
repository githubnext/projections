---
section: renderers
---

- **Still images draw no controls** (#1033). In a pull request comment's images, `--png`, `--apng` and `--frames`, the built-in renderers leave out what can only be pressed: fold and expand glyphs, Show and Hide, sort arrows, the graph's ⤢ expanders and "Inspect" button, text diffs' `⋯` and the gallery's Before/After toggle. A fold keeps its count as text, such as "3 unchanged declarations", left-aligned where its glyph was, and a dependency-injection fold card is only as wide as its words.
