---
section: fixes
---

- **The `github-actions` renderer keeps arrows straight** (#PR). Its layout used to balance whole rows, so a triggers card with a single arrow could sit off to one side of the job it starts, making the arrow jog sideways. Now it keeps chains of arrows straight, and a card with exactly one arrow slides sideways to line up with the card at the arrow's other end, as long as it stays inside the drawing and clear of the cards beside it. Side-by-side panes and the diff lay out each revision the same way.
