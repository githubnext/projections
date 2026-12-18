---
section: fixes
---

- **`--pr-artifact` draws its still images for a projection with a custom renderer** (#0). The stills, which the page shows while its view loads and wherever its scripts can't run, were drawn from a copy of the document without its definition's `renderer`, which the artifact envelope requires, so the CLI warned `Invalid artifact envelope` at `provenance.definition` and wrote the page without them. They are now drawn from the document as saved, with the custom renderer left out and the built-in renderer for the extraction's schema in its place, as the page's own view draws it.
