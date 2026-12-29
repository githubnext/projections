---
section: fixes
---

- **A card that moves when a graph switches between Changes and All is drawn over the cards it crosses** (#0114). A card both scopes draw used to slide under the cards that stayed put, so on the architecture example an unchanged card vanished behind an added one partway through and its links seemed to belong to the card on top. Now the moving card and its links are drawn above the cards it crosses, in an order fixed for the whole move, as decision 0114 (`.decisions/0114-a-moving-card-passes-over-others-on-top.md`) records. The kit's per-frame browser check (`measureFrame`, `stackingFailures`, `scopeSwitchSuite`) now fails on cards that overlap at rest, or when the card on top isn't the one moving. It runs over scope switches as well as comparisons.
