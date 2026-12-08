---
section: fixes
---

- **The Inspector's command palette takes the keys typed straight after ⌘K / Ctrl+K**. It focused its command field a frame after opening, so a query typed quickly after the shortcut, or an Escape to close it, could reach the page behind instead, leaving the palette open with an empty query. It now takes focus as it opens.
