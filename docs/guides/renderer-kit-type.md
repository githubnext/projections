# Renderer kit: type and values

Readers scan a projection in seconds, so its text hierarchy needs to be clear at
a glance. The kit's type roles and quiet text pieces keep that hierarchy
consistent across renderers; the authoring guide's
[visual craft](../agents/create-projection.md#visual-craft) rules cover when to
use each one.

## Type roles

A type role describes what a piece of text is and sets its size, weight, font,
and tone from the theme so cards read consistently across views. Use a role
instead of a raw size:

<!-- prettier-ignore -->
| Role | Use | Style |
|---|---|---|
| `title` | Card name | Body size, semibold |
| `heading` | Section inside a card or group header band | One step smaller, semibold |
| `kind` | Category word above a title ("Job", "Service") | Smallest step, muted |
| `label` | Key beside a value ("Runs on") | Muted, matching the value's size |
| `value` | Body text | Matches surrounding text |
| `code` | Identifier, path, version, or expression | Monospace, one pixel smaller |
| `meta` | Secondary detail ("40 min") | Smallest step, muted |
| `figure` | Count or number in a column | Tabular figures |

Pass `Text variant="title"` (or any other role) in React, or add the
`pk-type-<role>` class (`typeRoleClass(role)`, from the kit's main entry) to any
element without React. Kit components apply these roles themselves: an
`EntityCard` name uses `title`, `Facts` labels use `label`, and a `Group` header
band uses `heading`. Unmuted roles inherit the surrounding text color, so
removed items stay muted.

## Subject icons

A projection is mostly text, so a little iconography lets the eye land on what
kind of thing changed before reading. Use it sparingly, and only to say what
kind of thing something is: a subject icon from the SDK's vocabulary
(`subjectIconNames`, such as `route`, `command`, `package`, `table`, `schema`,
`event`, `job`, `host` or `setting`) goes in one of two places:

- **Before a section's title**, for the subject the section holds:
  `Group icon="table"`. When every card in a view is one kind, this is the only
  icon it needs.
- **Before a card's kind word**, small and muted in the kind line's own color:
  `EntityCard kind="Job" icon="job"`. The icon always sits beside the word,
  never in its place; a card without a `kind` draws no icon, and a card has at
  most one. The graph canvas does the same with its `icon` prop.

The kit sets either icon a space-1 (about a third of the text's size) before its
word, centred midway between the middle of the word's capitals and of its
lowercase letters, on a whole pixel: centred on the capitals alone, an icon
looks high beside a mixed-case word. A renderer drawing its own icon beside a
title does the same.

Rows, values, chips, table cells and statuses get no subject icons. Icons are
hidden from assistive technology (the word says what they mean), and a renderer
asks for a name, never a glyph: each is the host's `icon-<name>` theme token, so
a host can draw its own icon set. Choose a subject only for a kind the renderer
knows; never guess one from an arbitrary data field. The built-in
`subject-icons` check fails an icon in a row, cell, chip, value or status, one
without its word beside it, and one exposed to assistive technology.

## Facts and value lists

`Facts` and `Fact` render a key-value list with muted UI-font labels ("Runs on")
in an aligned column. `meta` adds a muted note after a value ("and 8 run steps")
instead of a separate row, and `change` marks an added or removed row. `Fields`
and `Field` are the same list with `labelFont="code"` for raw data keys.

`ValueList` renders a list of values as text, separated by commas (or
`separator="dot"`) and wrapping between items, or stacked one per line
(`layout="stack"`). Added items appear in the added hue after `+`, removed items
are struck through in the removed hue after `−`, and changed items show the old
value (`was`) struck through, an arrow, and the new value. The hue and
strikethrough fade with `emphasis`, which inherits from the surrounding item
when omitted. At zero emphasis, the sign stays visible in a muted color, as it
does on a chip. Marks are announced in words to assistive technology. Items are
unboxed by default; `display="chips"` renders them as chips (`ChangePills`) for
small or selectable sets. `ValueMark` marks one value the same way, and
`ValueChange variant="text"` renders a single value change without pills.

## Quiet text pieces

`Code` renders inline code in prose or a value (an expression, path, or version)
in monospace, inheriting the surrounding text color with no fill or border.
`Slot` renders a named placeholder in a template (`Build on os`) as muted
monospace without brackets. `Tag` renders a quiet category label (such as a
lifetime or mode) with a recessed fill and no border.

## Grids over two axes

`MatrixGrid` renders a two-axis table (such as matrix runs by OS and compiler,
or flags by environment). The corner names both axes (`os × compiler`), the
edges list row and column values once, and each cell shows only what its
headings don't already say. `cell(row, column)` returns a cell, or `null` for an
empty hatched cell. A cell without `content` shows a small mark, using its full
name (`title`) as a tooltip and for screen readers (or `present`, "Present" by
default, when it has no title). Added or removed values and cells render as
change regions. Pass a `caption` to place several grids side by side, one per
extra dimension. With one axis (no `columns`), cells run down the side by
default. Pass `across` to place them in one row under their values instead,
keeping a few short values (such as versions) to two rows.
