---
section: kit
---

- **`present(row, progress)`: the version of a row that exists at that point, or nothing** (#PR). `current(row, progress)` falls back to the side a row has, so an entity card that fades in with `presence()` has something to draw; a list inside a card has no fade, so listing its rows with `current` showed an added row at Before and failed check's neutral endpoints. `present` gives Before until halfway and After from then on with no fallback: skip what it leaves out (`rows.map(row => present(row, local)).filter(Boolean)`). `current` is unchanged.
