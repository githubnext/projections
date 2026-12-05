---
section: renderer-authors
---

- **`CardGrid` folds runs of cards in comparisons** (#396). A custom renderer's `CardGrid` now folds a dozen or more `EntityCard`s removed (or added) together, of one kind, into one card, and in the All scope folds a run of a dozen or more unchanged ones into a band; each opens in place. It reads each card's status and kind from the `change` row you pass, and folds nothing for a single revision. The `diff-changes`, `diff-neutral` and `highlight-scope` checks accept a change drawn on a card that lists it in `data-entity-aliases`, and the selection round trip passes by an entity element marked `data-projections-action`, as a fold's card is.
