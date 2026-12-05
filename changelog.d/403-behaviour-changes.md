---
section: behaviour-changes
---

- **`--focus changes` frames the changes and their neighbours, not the whole Changes scope** (#403). In the Changes scope, graph renderers framed every item the scope showed when asked to focus on changes, including all of its context. In the `dependencies` renderer, that context includes the full path that pulls in each change, so a change at the end of a long path could open off the edge of a `--png` image. A focus on changes now frames the changed items, the ends of changed relationships and the context items one relationship away from a changed item. The rest of the scope is still drawn and reachable by scrolling. Because a comparison opens on its changes in the Changes scope, the viewer's opening view frames the same area. `--focus all`, `--entity` and `--fit` are unchanged, and so is `--focus changes` outside the Changes scope.
