---
section: behaviour-changes
---

- **A new renderer check, `stage-overflow`, fails a renderer whose document scrolls sideways at desktop or gallery width** (#PR). `phone-overflow` checked only 390 px; `stage-overflow` checks 1280 px (a desktop window) and 748 px (a gallery's stage beside its list of examples), in the diff and at progress 0, 0.5 and 1, as `phone-overflow` does. A view wider than its frame should open fitted or pan inside its own scrolling region, as the kit's stage zoom does. `stageWidths` in the check options sets the widths. Every built-in renderer passes it.
