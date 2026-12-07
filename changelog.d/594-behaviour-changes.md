---
section: behaviour-changes
---

- **New renderer check: `label-lines`** (#594). A name in a description list (a `dt`, as the kit's `Field` and `Fact` draw theirs) drawn beside its value must sit on the value's first line. A custom renderer whose value starts with an inline block that wraps (its baseline is its last line) now fails it: use the kit's `ValueList`, or align the row to the value's first line.
