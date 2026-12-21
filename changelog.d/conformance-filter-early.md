---
section: fixes
---

- **The SDK conformance runner checks an explicit `--filter` before building any driver** (#1447). A filter that selects no case now fails at once rather than after every selected SDK's driver builds, and one that matches only cases the selected SDKs declare as gaps names those gaps instead of suggesting other case IDs. Follows #1362; thanks to @joefeser, whose pull request made a filter that matches nothing fail.
