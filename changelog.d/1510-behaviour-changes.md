---
section: behaviour-changes
---

- **A custom typescript-public-api stage's limitations add to the built-in's** (#1510). A stage that set `context.metadata.limitations` used to replace the built-in's own limitations (such as its note on tolerated type errors); now the built-in's are kept and the stage's follow them, so a stage that copied the built-in's limitations to keep them should stop, or they're listed twice.
