---
section: fixes
---

- **A renderer's "doesn't offer" notices no longer flash while it loads** (#PR). A renderer that declares its controls in two steps, such as the Graph renderer (its zoom controls as it connects, then the document's), showed a band of "The projection definition sets "colorBy", which the Graph renderer doesn't offer; it was ignored." notices for its definition's options until the second declaration arrived, then took the band away, moving the view down and back up. Those notices now wait until the renderer has drawn, and say only what its last declaration lacks. The definition's options still apply as soon as each control is declared.
