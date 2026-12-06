---
section: fixes
---

- **`status-text` no longer expects status from an item before its own step** (#PR). After each step of an animated comparison, the check expected every changed entity the step touched to state its status, including the ends of a relationship the step changed. An end changed by a later step has no status yet, so a renderer that marks each item at its own step, such as one built on the kit's `DataTable`, failed on the scaffold's own `split` scenario: "After step 1, the modified "service:checkout" states no status as text". The check now expects status after a step only from the entities that step changes.
