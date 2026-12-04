---
section: renderer-authors
---

- **`diff-changes` counts a change drawn on a card that presents it** (#PR). The built-in check passes a changed entity that has no element of its own when a visible entity element lists it in `data-entity-aliases`, as the SDK's hover, selection and filter already do. `EntitySample` has an optional `aliases` field for it.
