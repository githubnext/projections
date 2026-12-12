---
section: fixes
---

- **The kit wraps a group's meta and a value change before it cuts them** (#PR). A `Group`'s `meta` (and its count) was one line cut with an ellipsis, and a `ValueChange` cut a value past 48 characters, so the kit's own wrap-before-cut check failed renderers that set a few words of meta or a long changed value with room to wrap. The meta now stays beside the title where it fits whole and otherwise wraps between its words on lines of its own under it, the group's icon and title staying on one line together; a `ValueChange` shows its values whole by default, wrapped as an unchanged field's value is, and cuts only to a `limit` it is given (a one-line `DataTable` cell still cuts at `valueChangeLimit`).
- **The `frame-edges` check measures only the drawn part of a word cut short** (#PR). A word the kit sets whole and cuts with an ellipsis (an `Identifier` segment longer than its column) was measured at its full, hidden length, so its hidden end could read as touching its card's edge.
