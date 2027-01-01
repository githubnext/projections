---
section: viewer
---

- **Pull request artifact pages are 0.6 MB smaller: they no longer carry the Engine** (#PR). The CLI's own Engine loads the comparison as it writes the page, and the page holds its answers (the comparison's pairing, attribution and review) instead of the Engine compiled to JavaScript. A page looks and works as before and opens faster. It still can't compare anything but the comparison it holds, as before.
