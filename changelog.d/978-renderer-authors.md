---
section: renderer-authors
---

- **`KindNouns` and `useKindNoun` are public** (#978). A renderer that draws cards under kinds of its own, other than the kinds the summary bar counts, can say them in its own words where the kit counts cards by kind, such as a fold of cards removed together: wrap what it draws in `<KindNouns value={…}>`, built from the frame's words (`useKindNoun()`). See [mass changes](docs/guides/renderer-kit-graphs.md).
