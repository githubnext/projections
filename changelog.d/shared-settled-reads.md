---
section: authoring
---

- **`projections check` runs the renderer checks on a large document in about a fifth less time.** Checks that only read a settled view's layout (the text, card and stage inset, header count and label checks) now share one load of that view instead of each rendering it again: a 150-table schema's checks take about 81 s rather than 102 s on a workstation, and a 40-resource architecture's 37 s rather than 48 s. What the checks find is unchanged.
