---
section: fixes
---

- **Card header metrics end at the card's right text inset** (#PR). A header metric with a card icon (`29 test files`) ended about 20 units short of the card's right edge, because its slot was sized from an estimated character advance and its text drawn from the slot's left. Every metric now ends at its slot's right, the last at the same inset as the card's other right-aligned text, and each slot is as wide as its widest text as drawn, so the unit and icon still hold still while scrubbing and a change still takes the wider value's room.
