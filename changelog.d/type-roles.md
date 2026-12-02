---
section: kit
---

- **Type roles style text by purpose instead of size**. `Text variant` takes a role (`title`, `heading`, `kind`, `label`, `value`, `code`, `meta`, or `figure`) with its size, weight, font, and tone from the theme; without React, use the `pk-type-<role>` class. Kit components apply them automatically (`EntityCard` names use `title`, `Group` header bands use `heading`, and `Facts` labels use `label`). The kit also adds three quiet text pieces: `Code` for inline code, `Slot` for a named placeholder in a template, and `Tag` for a category label without a border. See [Renderer kit: type and values](docs/guides/renderer-kit-type.md).
- **`EntityCard` adds header slots around its title**. Optional muted slots place `kind` above the title ("Job", "Service"), a single-line `subtitle` below it, and `aside` at the end of the first line (such as a timeout); `titleFont="code"` renders code identifiers in monospace. `Facts` placed directly inside a card align with the title. See [Layout components](docs/guides/renderer-kit-components.md#layout-components).
