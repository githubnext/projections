---
section: fixes
---

- **A `RelationshipItem` of several lines is padded inside its tint** (#563). A relationship whose content is a block of lines (a `Stack` of a flag's name, its usage and its status) was set 3px from its tint's edge and centred as one line. It is now padded like a card's contents, 4px above and below and 8px at its sides; a one-line relationship keeps its height.
- **A run that `include` adds in the `github-actions` matrix is padded inside its tint** (#563). Its values and runner sat 2px from the tint's edge; they now sit 4px from it.
