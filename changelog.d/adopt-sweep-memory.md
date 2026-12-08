---
section: fixes
---

- **`adopt` and `explore --sweep` hold a change's extractions at a time, not every change's** (#PR). A sweep kept each revision's full extraction in memory until the command ended, although it reads one only to compare the changes on either side of that revision. Its memory therefore grew with every change it swept: on a large Go module, `adopt` re-sweeping the public API was stopped by the operating system for running out of memory before it wrote anything. A sweep now drops each extraction as soon as it has reported every change that compares it, and keeps only those changes' summaries, so its memory stays near that of comparing one change, however many changes it sweeps.
