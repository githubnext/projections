---
section: kit
---

- **A single extraction's cards end at their content, as far below it as above it, and two renderer checks hold them there**. `EntityCard` and `Group` reserved room for change status whenever a renderer passed `change`, so a projection shown as its current state drew an empty footer band under every card, a gutter about three times its top inset. They now reserve it only in a comparison (`Comparing`, which the kit's shell provides; `statusRoomFor` is the rule), whatever change they are given. A card keeps one inset above and below its content (`--pk-card-inset-block`), including when it ends in a `RelationshipList` or has no body. The new `extraction-status` check fails room reserved for status in an extraction, and `card-insets` fails a card whose content sits further from its bottom edge than from its top. The database renderer's status cells in an extraction are ratcheted as a known issue.
