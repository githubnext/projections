---
section: fixes
---

- **`explore --sweep` counts a change's entities and relationships apart, and a containment relationship with the item it holds** (#PR). A sweep counted every item a comparison listed, so a change that added 13 declarations to a package read `added: 25`, the 12 `contains` relationships placing them counted as changes of their own, while its picture showed 13 new declarations. A relationship that only places an item inside another now counts with that item: not at all when the item changed too, and as the item `modified` when only it moved. `explore --sweep`'s text, its JSON, the `sweep` tool and `adopt`'s choice of the most-changed changes to bookmark all read these counts, so they agree with each other and with the picture.
