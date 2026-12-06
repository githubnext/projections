---
section: renderers
---

- **Relationship kinds the graph renderer colors no longer take a change hue** (#512). With **Relationship colors** on (the default when two kinds join the same cards), each kind took the palette slot its name hashed to, and half the slots are the added, removed and modified hues, so `references` lines read as added and `parent` lines as removed, in side-by-side panes too. A kind on one of those slots now takes a free calm slot instead; card colors are unchanged.
