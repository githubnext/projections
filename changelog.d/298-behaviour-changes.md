---
section: behaviour-changes
---

- **`--png` cards grow to fit tall content** (#298). Without `--height`, card images now grow to the height the renderer requests instead of stopping at 800 px (in side by side, the height both panes need in their arrangement), up to 4096 CSS px and 8192 device px. If the content still doesn't fit, `projections` prints a note. Pass `--height` to keep a fixed maximum.
