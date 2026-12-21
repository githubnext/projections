---
section: behaviour-changes
---

- **A run fails rather than reuse a workspace a killed run's extractor may still be using, and `projections workspace clean --json` adds `kept`** (#1422). When a workspace records an extractor process group Projections can't confirm is the killed run's (its leader has exited, say), the next run there fails, naming the record to remove once you've checked nothing that run started is still running, and `workspace clean` keeps that workspace. `workspace clean --json` now always includes `kept`, each workspace it kept (busy ones too) with its `name` and `reason`; a tool that validates that output against the `cli/workspace-clean/v0` schema 0.10.0 published, which allows no other properties, must accept it.
