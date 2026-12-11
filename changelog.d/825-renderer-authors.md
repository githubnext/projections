---
section: renderer-authors
---

- **`nested-accents` now checks that change hues never stack** (#825). It fails a change or accent colour drawn directly on a background of another hue (the nearest painted background beneath it), rather than any hue inside a hued element. An edge isn't a background, so a modified item's amber edge around a neutral body is allowed; green or red on an amber fill still fails. The kit's `--pk-band-fill` and `--pk-band-edge` now carry a modified item's light amber band, for a renderer's own modified rows.
- **`DataTable` stripes every other row by default** (#825). Item rows alternate between the raised surface and the subtle canvas (`--canvas`), counted among item rows alone, so the pattern holds in any sort and around folds and group headings. Stripes are styling only: a row in a change's hue keeps its own surface under its tint. Pass `striped={false}` to draw every row on the raised surface, as before.
