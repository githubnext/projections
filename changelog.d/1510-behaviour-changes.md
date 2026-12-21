---
section: behaviour-changes
---

- **A custom typescript-public-api stage's limitations add to the built-in's** (#1510). A stage that sets `context.metadata.limitations` used to replace the limitations the built-in's stages had recorded; now they're kept, and the stage's follow them.
