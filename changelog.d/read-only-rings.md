---
section: kit
---

- **Read-only views draw no hover or selection rings** (#PR). When selection is disabled (`selectable: false`), `applyEnvironment` sets `data-selectable="false"` on the document root, so the SDK's ring stylesheet draws no hover or selection rings. Hovering or tapping an item no longer outlines it, and a graph card keeps its accent band. Keyboard focus rings still appear on controls that take focus. The built-in `read-only` check now also emulates a pointer over each item and fails if any item gains a ring.
