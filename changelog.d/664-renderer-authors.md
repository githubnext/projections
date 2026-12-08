---
section: renderer-authors
---

- **`FieldLine`'s `before` and `after` are optional: one is `undefined` for a field only one revision has** (#664). `fieldLines`, `relationshipLines` and the new `fieldLine(key, before, after)` apply the kit's field presence rule (`fieldStatus`): a field only After has is `added` and has no `before`, one only Before has is `removed` and has no `after`, and only a field both have is a value change. A renderer that reads a line's values should handle the missing side (`fieldLineValues(line)` gives its one value or both by its `status`, and `fieldLineWords(line)` words it for an accessible name) rather than expect `null`. `FieldChange` (from `fieldChanges`) gains the same `status`.
