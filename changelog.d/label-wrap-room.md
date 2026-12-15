---
section: fixes
---

- **A card wider than the widest card keeps a label it holds on one line** (#PR). Header metrics on some cards widen every card in their graph, but a diff card still wrapped a label as if it were only the widest card wide (216 units), so `GET /api/forecast/{region}/daily` broke onto three lines on a card that held it on one. A label that fits its card now stays on one line, a longer one balances on the card's own width, and every mode breaks a card's label by the same rule, so the diff and playback wrap alike.
