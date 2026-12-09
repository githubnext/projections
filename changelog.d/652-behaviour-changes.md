---
section: behaviour-changes
---

- **New renderer check: `link-craft`** (#652). Every routed link (`data-projections-route`) must run straight for at least 8 px into its arrowhead and keep clear of the boundaries round cards (`data-projections-surface="group"`): crossing an outline only to enter or leave, away from its corners and at least 8 px behind the head, never running along an outline or over a heading, and never through a boundary that holds neither end. A custom renderer that draws routes along its regions' outlines now fails it in `projections check` and the Inspector; route with `boxEdge`'s `boundaries` to pass.
