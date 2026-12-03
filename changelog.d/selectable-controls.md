---
section: kit
---

- **Read-only views have no focusable selection controls** (#PR). When a host disables selection (`selectable: false`), built-in renderers take their item buttons out of the tab order and mark them disabled, while `EntityCard`, `RelationshipItem`, `Chip`, and `ValueList` render plain text instead of buttons. For custom renderers, the kit adds `useSelectControl()` to build selection attributes in place of `aria-pressed` and exports `useSelectable()` to check whether the view is selectable. A new built-in `read-only` check fails if any selection control stays focusable. Mark controls that do something else, such as a toggle, with `data-projections-action` so the check skips them.
