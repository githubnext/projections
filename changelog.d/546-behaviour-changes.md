---
section: behaviour-changes
---

- **The `diff-clipping` check finds hidden starts and rows that don't grow** (#546). It now fails text that a box truncating with an ellipsis draws before its start (so its first letters are hidden), and an item's text drawn past its top or bottom over another item. A custom renderer whose rows keep a fixed height while their text wraps, or whose truncated text inherits a negative `text-indent`, now fails it.
