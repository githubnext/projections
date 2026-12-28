---
section: behaviour-changes
---

- **`useKitMessage` is no longer exported from `kit/react`** (#1943). The kit's components read the kit's words themselves; a renderer's own words are `defineMessages`' `useMessage`, and `useKitMessages()` still gives the kit's words to its helpers (`statusParts`, `foldLabel`). A renderer that read a kit word with `useKitMessage(id)` reads `useKitMessages()[id]` instead.
