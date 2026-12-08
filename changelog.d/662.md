---
section: fixes
---

- **`--png` widens a cut-off image to the same width on a busy machine** (#PR). To find how wide a cut-off GitHub Actions workflow (or any content that fits its frame) is at its own size, `--png` resized the page and grew it to the height its renderer asked for, without waiting for the renderer to ask again at the new width. On a busy machine it could measure the content fitted to a frame that was too short, and widen the image too little: the same workflow came out 1440, 1700 or 1989 px wide from run to run. It now opens the page afresh at each width it measures, as it does for the image itself, so the image is as wide as the content at its own size every time.
