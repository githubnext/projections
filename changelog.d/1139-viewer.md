---
section: viewer
---

- **The details panel wraps a property's JSON between its values** (#1139). A list or object in the raw data properties broke inside a word (`O bjectRegistry`); it now wraps after its commas, colons and brackets, and breaks a word only when the word alone is longer than the line.
