---
section: renderer-authors
---

- **`Fields` sets raw data values as code** (#555). A `Field`'s value is now in monospace, like its name, because a raw value is what a person would search for. Pass `font="text"` to a `Field` whose value is words (a description), or `valueFont="text"` to the whole `Fields`. Elsewhere, set code in monospace with the new `font="code"` props and check the `code-font` warning in `npm test` (see [Code and words](docs/guides/renderer-kit-type.md#code-and-words)).
