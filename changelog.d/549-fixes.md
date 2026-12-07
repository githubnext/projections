---
section: fixes
---

- **A `DataTable` fold draws the table's left edge, and a card grid between folds in a `Group` is set in from its edge** (#549). A fold's band in a table drew no left edge, so a table under the Changes scope showed its frame broken beside every fold; its hover covers the edge no longer either. A `CardGrid` in a `Stack` in a `Group`, between `Fold`s, now takes the inset a `CardGrid` has directly in a `Group`, so its first card's border no longer runs against the group's.
