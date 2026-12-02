---
section: kit
---

- **Hosts can mark a view as read-only with `selectable: false`** (#PR). `useProjection`, `ProjectionView`, and `ComparisonExplorer` accept `selectable: false` for views where nothing can be selected, such as embeds and static images. Every pane receives the value as `RendererEnvironment.selectable` so both sides of a side-by-side view keep the same layout. Frames exchange no selection or hover messages. Kit renderers ignore clicks and hover for selection, and `GraphCanvas` omits its focus strip so infrastructure and package-dependency drawings fit larger.
