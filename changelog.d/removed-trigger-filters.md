---
section: fixes
---

- **The GitHub Actions renderer marks a trigger's filters as removed or added with the trigger** (#000). When a workflow change removed an event such as `push`, the diff struck the event through but drew its `branches`, `tags` and `paths` filters unmarked, as if they had stayed; an added event's filters likewise read as unchanged. A filter now takes its event's change: under a removed event it is struck through in the removed colour, and under an added one it is drawn in the added colour, with the sign on the event alone. A side-by-side pane draws them in the event's colour as well.
