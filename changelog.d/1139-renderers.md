---
section: renderers
---

- **No built-in renderer draws a changed value as JSON** (#1139). The graph, api, database, agentic-workflows, GitHub Actions and runtime-policy renderers write changed values through the kit's `formatValue`: a list of objects that changed reads as the paths that changed in it, rather than both lists as JSON.
