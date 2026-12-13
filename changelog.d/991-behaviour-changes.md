---
section: behaviour-changes
---

- **The summary bar lists kinds by count** (#991). A renderer's nouns no longer set the order of the summary bar's figures: entity kinds come first, then relationship kinds, each from the most numerous. The dependency graph's bar now reads `70 packages · 3 workspaces · 129 dependencies`, where it used to start with the workspaces, and the dependency-injection bar starts with whichever of implementations, registrations and services there are most of. A check that matches the summary sentence by position needs the new order.
