---
section: kit
---

- **`Fields` stacks a list whose names don't fit beside their values** (#PR). Names kept a column up to half the list's width, so in a narrow card a long data key (`posting:default:language`, `InstanceModerationNote#destroy?`) and its value both wrapped into two narrow columns, a card grew to about 800 px, and a long enough key could leave its value too little room to draw, failing check's "Nothing clipped in diff mode". Now a list keeps two columns while every name fits on one line in half its width; otherwise the whole list stacks, each name on its own line and its value indented under it.
