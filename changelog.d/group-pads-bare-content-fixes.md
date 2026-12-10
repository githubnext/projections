---
section: fixes
---

- **`card-insets` measures a code word on the line it sits on** (#PR). A card ending in a code `ValueList` failed the check with 7.3px above its content and 10.5px below, though both are the kit's 8px: a word set whole (`BreakableText`) was measured by its font's own height rather than by its line's.
