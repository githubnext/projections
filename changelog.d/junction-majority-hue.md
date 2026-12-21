---
section: renderers
---

- **Where three lines meet, the hue two of them share takes the corner pixel**. In the database renderer's diff, where a modified row sat on an added one (or any two changed rows of different hues met), the lower row's side ran up through the end of the line the upper row draws between them, so an amber line had a green corner. In text diff's two columns, a removed line's side ran up through the corner of the changed After line above it, and the line between the columns stayed neutral where a changed After line's top edge crossed it. Each junction now takes the hue that two of its lines share, and the kit's change runs give renderers the parts to keep it so: `data-run-under` for a run under another run's bottom edge, and `--pk-layer-change-crossing` for edges that cross another run's side (see [the renderer kit's components](docs/guides/renderer-kit-components.md#one-line-per-boundary)).
