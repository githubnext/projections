---
section: fixes
---

- **A removed card's dashes no longer show a grey line between them** (#PR). The card's plain border stayed under its dashed red edge, so every gap showed a grey stroke instead of the card's surface. It now fades out as the dashed edge fades in, in the graph renderers' cards and compound boundaries, dependency-injection cards and file-packing folders; turning highlighting off brings the plain border back.
