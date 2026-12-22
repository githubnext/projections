---
section: kit
---

- **`EntityCard` can state its change status in its name row** (`statusPlacement="name"`). The card shows its status as a badge at the end of its first line instead of a footer band, and its edge, tint and body stay neutral, so the badge is the only place the change color is drawn. The status cell is reserved on every card while a transition plays, and in the diff only on changed cards. `footer` stays the default.
