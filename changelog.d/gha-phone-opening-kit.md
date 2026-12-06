---
section: kit
---

- **`focusStart` and `busiestWindow`, and `contentStart`'s `'top-left'` keeps the top row in view**. `focusStart(cards, bounds, inset, margin, align, orientation)` opens a view on part of its content, such as a diff's changes: on `contentStart` where the view holds them all, else on the window of the view's size that holds the most of them, which `busiestWindow`, the graph canvas's framing, now exported, finds; of windows holding equally many whole, it prefers the one where the most of them start, so cards wider than the view still open in view. `contentStart`'s `'top-left'` opening, on the first column of a layout read left to right, no longer leaves the top row above the view: it opens on the drawing's top where the first column's top card still fits below it, else on the top row, as `'left'` does.
