---
section: behaviour-changes
---

- The `workspace-dependencies` extractor identifies workspace packages by their place rather than their name: the root is `workspace-root` and each member `workspace:./<path>`, and the dependencies a member declares name it the same way. A comparison between an extraction from an earlier version and one from this version shows each workspace member removed and added once; rules and exceptions that name member IDs need the new form.
