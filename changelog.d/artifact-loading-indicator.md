---
section: viewer
---

- **Pull request artifact pages show "Loading projection…" while they start, and no longer show a still image first** (#PR). The page's HTML carries a loading indicator, the viewer's own spinner, so it shows from the page's first paint, before any of its scripts run, until the renderer has drawn; it is static under reduced motion, says "This is taking longer than usual." after 15 seconds, and says why when the page can't start. The still image of the view that the page used to show while it started, which only matched the drawing at one width and moved when the drawing replaced it, is gone, and with it the light and dark PNGs: pages are up to 270 KB smaller, and `--pr-artifact` no longer runs a browser. Where a page's scripts can't run, it says it needs JavaScript and shows the list of changes.
