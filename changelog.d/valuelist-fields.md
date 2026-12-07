---
section: fixes
---

- **A field's name lines up with the first line of a list that wraps** (#PR). A kit `Field` holding an inline `ValueList` whose item wrapped lined its name up with the item's last line, as an inline block's baseline is, so the item's earlier lines read as the value of the row above. Each item is now an inline flex box around its text, whose baseline is its first line; its separator still follows its last line.
- **A stacked `ValueList` in a `Field` passes `text-breaks`** (#PR). The check read a field's code value as one identifier, so the start of each stacked item read as a line broken inside a word (`alias: string|paymentToken`). It now reads a list's items one by one wherever the list is.
