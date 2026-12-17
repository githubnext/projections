---
section: kit
---

- **`DataTable` columns can share one width, centre, and set themselves apart** (#PR). `width: 'equal'` makes peer columns (one per environment, say) as wide as each other, each as wide as the widest one's content, taking the width the table has to spare between them. `align: 'center'` centres a column's cells and heading. `surface: 'inset'` puts a column on a quiet surface under the rows' lines and the frame's edges; a row in a change's hue takes no surface, so hues never sit on it. `divider: true` draws a line at a column's leading edge in the frame's edge color. Tables that use none of them draw as before. See [Renderer kit: tables](docs/guides/renderer-kit-tables.md).
