---
section: renderer-authors
---

- **`check`, `search` and `x` marks join the icon vocabulary** (#TBD). Plain answers for a table's cells and legend: `check` (yes, present or offered), `search` (found by searching) and `x` (no, absent or not offered). Projections draws them itself, licensed with this repository (MIT), in filled, outline and bare variants like the change kinds; draw them bare beside their word (`<Icon name="check" variant="bare" />`, or `data-icon="check" data-icon-variant="bare"`).
- **Outline icons are centred in their rings** (#TBD). The outline variant drew its glyph through a mask smaller than the icon, which Chromium snapped to whole CSS pixels, half a pixel up and to the left of the ring's centre. Each outline glyph is now an image the icon's size (`outlineIconValues`, `--projections-icon-<name>-outline` for a host's own), and `iconGlyphScale` is gone: every variant's layers are the icon's size.
