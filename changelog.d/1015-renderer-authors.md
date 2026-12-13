---
section: renderer-authors
---

- **Nothing derives a word's case from its text** (#1015). A lint rule, `words/no-derived-casing`, reports raising a string's first letter (`text.charAt(0).toUpperCase()`, `text[0]?.toUpperCase()`, a `replace` of `/^./` that raises it). Write a word as it starts a label: a literal, or a declared label. `MountOptions.subjectLabel` is `subjectNoun` as it starts a title (`Workflow`, for "Workflow not added yet"); without it, the kit's absent state starts with the noun as written. `AbsentDomain` takes it as `label`.
