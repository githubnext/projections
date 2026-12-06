---
section: renderers
---

- **A dependency card holding a folded change no longer reads Modified itself** (#495). An unchanged package whose transitive package moved (folded into its card as churn), or a Go module whose indirect requirements moved, now stays neutral and says how many changes it holds in its status band ("1 change below"), as a boundary holding changed cards does.
