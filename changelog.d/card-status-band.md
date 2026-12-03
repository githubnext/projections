---
section: renderers
---

- **HTML cards show change status in a footer band**. `EntityCard` draws a card's change status as a footer band across the bottom, matching graph cards: tinted, with a rule in the change's edge color (dashed when removed) and centered text. The band always reserves its space and fades with emphasis. The GitHub Actions, agentic-workflows, and gallery cards no longer show status as loose text below their body. A new `status-bands` check fails when centered status text at the bottom of a card isn't in a band, and `centred-pixels` now measures a scaled drawing in its own CSS pixels.
