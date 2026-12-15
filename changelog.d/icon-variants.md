---
section: renderer-authors
---

- **Every icon the SDK draws comes in filled, outline and bare variants** (#PR). The change kinds, version changes, planned actions and `breaking` (`variantIconNames`) can now be drawn as `filled` (the badge, still the default), `outline` (the glyph in a ring at the outline icons' stroke) or `bare` (the glyph alone, a second set drawn on Lucide's 24-unit grid so it matches the Lucide icons beside it). Ask for one with `data-icon-variant` beside `data-icon`, the kit's `<Icon variant>` and `<SvgIcon variant>`, or `iconMaskStyle(name, variant)`; `iconVariants`, `IconVariant`, `defaultIconVariant`, `iconVariantsOf`, `iconRingValue` and `bareIconValues` describe them. Hosts can replace the ring with `--projections-icon-ring` and a bare glyph with `--projections-icon-<name>-bare`. Nothing changes unless you ask for a variant. See [icons](docs/guides/renderer-sdk.md#icons).
