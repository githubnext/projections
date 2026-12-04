---
section: renderers
---

- **Graph cards show long changes instead of "too long to show here"** (#PR). A modified card whose changed value was too long for it read "Changed; too long to show here, see details". It now shows only the part that changed, with `…` for the rest (`…"type":"string"…` → `…"type":"number"…`). A list that changed in one or two places shows each place by its path (`payload[5].type: string → number`).
