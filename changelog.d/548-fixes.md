---
section: fixes
---

- **`show --definition-revision REV --png` draws with REV's custom renderer** (#548). The image used the custom renderer of the revision it extracted, not the revision whose definition applied, as `compare --definition-revision` already did.
