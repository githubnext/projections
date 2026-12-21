---
section: renderer-authors
---

- **Scope switches glide by default, and the new `scope-switch` check fails one that jumps** (#1315). A kit renderer's page now moves from the Changes scope's view to All's and back on its own: anything laid out with CSS, `useFolds`, `DataTable` or `Group` needs no code. A renderer that lays out its own picture moves it with the kit's `useScopeMorph` (or `useViewMorph`, for a layout that arrives later) and spreads the SDK's `ownViewChange` on its root; if part of it draws the new scope a render after the switch, it calls `useScopeLanding(pending)` until it has. See [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md). The `scope-switch` check runs for any renderer that declares `changesScope` and names each item in view that jumps to its new place rather than moving there, so such a renderer that redraws its own layout in one frame now fails it until it moves the layout.
