---
section: fixes
---

- **A graph's animated comparison no longer moves a card one way and then straight back** (#PR). Between its first and last steps a staged graph transition holds the union of both revisions, which makes room for everything the comparison brings. A card whose children change could sit somewhere in the union that neither revision does: a workspace swapping one dependency for another rose towards the arriving package on the first step and dropped back on the last, a move the final state undid. The union held between the steps now keeps each card that both revisions place between where they put it, so it moves only towards where it ends, if at all, unless keeping it there would pass a card or relationship through another card. The diff view is unchanged.
