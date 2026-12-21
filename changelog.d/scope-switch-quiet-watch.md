---
section: authoring
---

- **`projections check` reads a scope switch once its view has come to rest** (#1600). The `scope-switch` and `link-shape` checks watched every switch between the Changes scope and All for a fixed 1.6 s before waiting for it to rest. They now end the watch once the view has drawn nothing new for 500 ms after the new scope lands or last moved, so a move that starts late is still read. Over the built-in renderers' 146 comparison scenarios, their checks took a median of 2.3 s less (1.3–3.4 s) and found the same.
