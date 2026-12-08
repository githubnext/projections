---
section: renderers
---

- **A data field only one revision has is drawn as added or removed, not as a change from or to `null`** (#PR). The graph, architecture, dependencies and infrastructure diff cards and the database's tags drew a field a change added as a struck `null` then its value (`calls null → ["WithProperties"]`), and a removed one as its value then `null`, though the other revision had no such field. They now show only the field's value, marked new where it was added and struck through where it was removed; a list added or removed whole lists its members (`+ WithProperties`), and the card's accessible name says `calls WithProperties added`. An extracted `null` is still a value, so `null → 3` still reads as a change.
