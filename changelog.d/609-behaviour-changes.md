---
section: behaviour-changes
---

- **`typescript-public-api` member IDs change once** (#609). Members are identified by their parent's ID followed by their own parts, without encoding the parent's ID a second time. Comparisons extract both sides with the same version, so they're unaffected, but a saved extraction, a bookmark or a rule exception that names a member by its old ID needs the new one.
