---
section: fixes
---

- **A selection the host reveals in a zoomable stage stays revealed**. Selecting an item from the host (the other pane, a details list) scrolled it into view, but the renderer's own render for that selection could land just after the reveal and put the view back at its opening, so the item was left out of view or under the stage's foot. It happened now and then, depending on which ran first. The kit's `useScrollAnchor` (and so `useStageZoom` and the graph canvas) now treats a scroll the host makes as moving the view, as the person's own scrolling does: later renders, clearing the selection included, keep the view where the host left it. The GitHub Actions renderer also no longer re-runs its opening placement on every render. The `foot-clear` and `stage-frame` checks now wait until the host's selection has reached the frame and been revealed, rather than a fixed 100 ms.
