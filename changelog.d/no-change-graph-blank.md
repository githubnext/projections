---
section: fixes
---

- **A `--png` image no longer shows a drawing cut short above a blank card** (#NUMBER). When a renderer's content was taller than the page it opened on, the page grew to the height the renderer asked for after the renderer had painted, and could be captured before the renderer drew its grown frame again: a no-change `compare --png` of a large graph drew the graph in the top 780 px of a 4000x4095 image and left the rest blank. The page is now opened again at the height it grows to, so its renderer draws there before the image is captured.
