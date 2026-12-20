---
section: renderer-authors
---

- **The `scope-switch` check reads labels that blink or hop, and things that change size at once** (#1526). Mark a label you draw on a moving picture with `data-projections-label="<key>"`, a key both scopes share, and the check fails a move in which it hides and shows again or jumps along its arrow; it also fails one in which something grows or shrinks in a single frame. `GraphCanvas`'s labels already pass. See [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md).
