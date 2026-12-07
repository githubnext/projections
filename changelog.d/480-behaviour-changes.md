---
section: behaviour-changes
---

- **`projections check` fails a modified item that doesn't show what changed** (#480). The new `changes-shown` renderer check reads diff mode: an item whose label, kind or data changed beyond its tolerance must show its old and new value, or the members its list gained and lost, rather than only a modified mark. A custom renderer that passed before can fail it: show each changed value with the kit's `ValueChange`, or mark the renderer's own old and new values with `<del>` and `<ins>` or the SDK's `changedValue`.
