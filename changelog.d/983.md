---
section: viewer
---

- **A comparison without changes says what its projection tracks** (#895). The renderer's Changes pane, the viewer's summary, `projections compare`, the agent's `compare` and `current_view` tools, and VS Code's current view used to say "No changes", which reads as if the change changed nothing. They now say "No request flow changes" with the definition's noun, or "No changes tracked by “Go request flows”" with its title. Built-in extractors whose noun is plain give one by default: request flows, workflows (GitHub Actions jobs), schemas, dependencies, APIs and routes. Thanks to @zachshallbetter for the report and the first patch.
