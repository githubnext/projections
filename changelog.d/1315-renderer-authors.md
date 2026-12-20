---
section: renderer-authors
---

- **Scope switches glide by default, and the new `scope-switch` check fails one that jumps** (#1315). A kit renderer's page now moves from the Changes scope's view to All's and back on its own: anything laid out with CSS, `useFolds`, `DataTable` or `Group` needs no code. A renderer that lays out its own picture moves it with the kit's `useScopeMorph` (or `useViewMorph`, for a layout that arrives later) and spreads the SDK's `ownViewChange` on its root; see [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md). The `scope-switch` check runs for any renderer that declares `changesScope` and names each item in view that jumps to its new place rather than moving there.
