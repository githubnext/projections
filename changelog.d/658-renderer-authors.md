---
section: renderer-authors
---

- **A comparison without changes keeps the Changes scope** (#658). A renderer that declares the `changesScope` capability now receives an unchanged comparison's Changes scope as `changesOnly: true` with an empty `scope`, where hosts used to send All. Kit renderers draw `NoChanges` in its place (`showsNoChanges`), titled from `MountOptions.subjectNoun`; a renderer built without the kit should draw its own no-change state.
