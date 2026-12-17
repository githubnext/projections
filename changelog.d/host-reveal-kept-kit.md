---
section: kit
---

- **`hostScrollEvent` tells a renderer when the SDK scrolled it for the host**. The interactions controller dispatches `projections-host-scroll` on a scroll container as soon as it scrolls it to reveal a selection from the host or to mirror the host's `scroll`, before the browser's `scroll` event. A renderer that keeps its view at an opening until the person scrolls can listen for it, so a later render doesn't undo the host's scroll; the kit's `useScrollAnchor` does.
