---
section: renderer-authors
---

- **`diff-changes` accepts changed entities listed in `data-entity-aliases`** (#343). The built-in check now passes a changed entity that has no element of its own when a visible entity element lists it in `data-entity-aliases`, matching how the SDK's hover, selection and filter already treat aliases. `EntitySample` adds an optional `aliases` field.
