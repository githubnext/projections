---
section: fixes
---

- **A graph past its 500-entity limit keeps its changes and hubs** (#PR). The capped view kept the first 500 entities by ID, so a large extraction lost its most connected entities and every relationship into them. It now keeps every change first, then the most connected entities with the relationships among them, and its notice, drawn under the graph so the drawing starts at the frame's top (as the renderer checks' `content-top` requires), says how many entities, changes and relationships it left out.
- **A changed large number no longer reads `1.8T → 1.8T`** (#PR). Graph cards and their data changes write a changed number with as many digits as tell its two values apart (`1.8T → 1.83T`), or in full when no compact form does.
