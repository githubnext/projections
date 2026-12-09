---
section: fixes
---

- **Infrastructure cards show changed top-level data fields** (#PR). A resource whose change was a field at the top of `data` (a custom extractor's `count`) rather than under `data.values` was drawn as Modified with nothing changed on its card. Its other changed fields are now listed after its attributes, old and new; the plan's own fields and its address are still left to the status words and label.
