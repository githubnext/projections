---
section: behaviour-changes
---

- **The `frame-edges` check covers a frame's sides** (#549). It now fails a row that draws no edge where the other rows of a rounded frame draw it (a data table's fold band, a row of another kind), and a bordered box whose border runs against its frame's on the same side, so the two read as one thick line. A custom renderer composed this way passes after the kit's fixes; one that draws such rows or boxes itself sets them in from the frame's edge, or draws the edge on them.
