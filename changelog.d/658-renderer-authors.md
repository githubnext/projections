---
section: renderer-authors
---

- **A comparison without changes keeps the Changes scope** (#658). A renderer that declares the `changesScope` capability now receives an unchanged comparison's Changes scope as `changesOnly: true` with an empty `scope`, where hosts used to send All. Kit renderers draw `NoChanges` in its place (`showsNoChanges`), titled from `MountOptions.subjectNoun`; a renderer built without the kit should draw its own no-change state.
- **`MountOptions.nounsOf` computes the summary bar's words from the document** (#658). Give `nounsOf` a function of the document (`SummaryNounsOf`, given the same context as `facts`) and the shell words the summary bar from the whole document, in place of `nouns`, whether the renderer's picture or `NoChanges` is drawn. Words declared from the picture with `useSummaryNouns` aren't declared while it isn't drawn.
