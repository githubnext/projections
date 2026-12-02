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
`pk-type-<role>` class (`typeRoleClass(role)`) to any element without React. Kit
components apply these roles themselves: an `EntityCard` name uses `title`,
`Facts` labels use `label`, and a `Group` header band uses `heading`. Unmuted
roles inherit the surrounding text color, so removed items stay muted.

## Quiet text pieces

`Code` renders inline code in prose or a value (an expression, path, or version)
in monospace, inheriting the surrounding text color with no fill or border.
`Slot` renders a named placeholder in a template (`Build on os`) as muted
monospace without brackets. `Tag` renders a quiet category label (such as a
lifetime or mode) with a recessed fill and no border.
