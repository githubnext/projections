---
section: renderer-authors
---

- **Draw a change's arrow with `ChangeArrow`, or a whole replacement with `Replacement`** (#992). `ChangeArrow({layout})` (`across`, `down` or `auto`), placed in a flex row beside the value it points at, centres its shaft on that value and, pointing down, rises to its top; `Replacement({was, now, text})` lays out your own marks `old → new`, turning the arrow down and setting the new value in under the old where it wraps. `--pk-change-arrow-indent` and `--pk-change-arrow-corner` set where the stem stands and how it turns. SVG renderers draw the same glyph with `changeArrowPaths` (`changeArrowGlyph` gives its box). A `ValueChange` or `ValueText` with both values is now rooted in `.pk-replacement`, its arrow an SVG (`.pk-change-arrow`, still also `.pk-value-arrow`) rather than a `→` character: update any CSS or test that matched the old markup.
