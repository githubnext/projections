---
section: fixes
---

- **`--png` no longer waits out its deadline for a renderer frame off the page's viewport** (#PR). Before a capture, each renderer's frame is made to show what it painted, which waited for frames Chrome doesn't animate (a gallery's nested renderers below a clipped image) until the capture's deadline. A frame that runs no animation frame within 2 s draws nothing visible and is now passed over.
