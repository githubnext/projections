---
section: behaviour-changes
---

- **A summary bar wider than the content wraps instead of widening the image** (#1115). An image that hugs its content or is capped with `--max-width` (`show --png`, `compare --png`, `--apng`, `--frames` and `view screenshot`) is widened for its summary bar on one line only up to 1280 CSS pixels, or the content's own width if that is wider; a longer bar wraps onto more lines there, where #1059 widened the whole image to fit the bar on one line. A projection with many kinds no longer draws images far wider than their drawing, with empty canvas beside it: content 1,900 pixels wide under a 2,600-pixel bar is now a 1,900-pixel image, with or without `--max-width 3000`. A bar no wider than that room sets the image's width as before, and `--width` is unchanged.
