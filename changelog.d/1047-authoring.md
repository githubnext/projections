---
section: authoring
---

- **`projections explore` doesn't propose what a projection of your own command already reads** (#1047). A candidate whose files all fall within the `execution.scope` of an adopted projection with a custom extractor (one composing several tools, say) is listed in `notProposed`, naming that projection, instead of being proposed again. `projections adopt <id>` still adopts it.
