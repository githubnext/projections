---
section: viewer
---

- **Pull request artifact pages start much sooner** (#PR). The JavaScript engine they run in GitHub's preview (wasm2js) copied its whole heap into a new buffer every time its memory grew, a page at a time; it now grows with spare capacity, so a grow within it copies nothing. On real pull request artifacts the slowest drew in 2.7 seconds instead of 4.9 on a desktop, and in 10 instead of 21 on a throttled phone. The engine's memory still reports exactly the pages it asked for.
