---
section: behaviour-changes
---

- **`projections check` fails a changed value drawn as JSON** (#1139). The new `change-values` renderer check reads diff mode: no changed value a renderer draws (an `<ins>` or `<del>`, a kit pill's side, a part marked `data-projections-changed-value`) may be serialized JSON (`{"`, `[{`, or JSON holding a list or object inside another) or a list or object written out past 80 characters. Text an item's label or data holds as a string passes as it is. A custom renderer that passed before can fail it: write changed values with the kit's `formatValue`, and name what changed inside a deeper value with `changedDetails`.
