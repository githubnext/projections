---
section: fixes
---

- **The Reach view reads the whole document in the Changes scope** (#reach-whole-document). The scope lays out only the changed items, so a revision whose `reaches` relationships were all unchanged had none in view and was read from its `metadata.reaches` instead: in a comparison, an entry point whose reach grew appeared to lose every system it already reached. The view now reads every item and lists the entry points whose reach changed.
