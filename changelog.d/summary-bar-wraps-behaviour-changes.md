---
section: behaviour-changes
---

- **A summary bar wider than the content wraps at the content's width** (#summary-bar-wraps). An image that hugs its content (`show --png`, `compare --png`, `--apng`, `--frames` and `view screenshot` without `--width`) is now as wide as its content, at least 1280 CSS pixels, and a summary bar longer than that wraps onto more lines, where #1059 widened the whole image to fit the bar on one line. A projection with many kinds no longer draws images twice as wide as their drawing with empty canvas beside it. A bar that already fits is unchanged, and `--width` and `--max-width` behave as before.
