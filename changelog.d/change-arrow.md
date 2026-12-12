---
section: kit
---

- **`ChangeArrow` and `Replacement`: a change on a line reads `old → new` where it fits, and `↳ new` under the old where it wraps** (#PR). The kit draws the arrow itself, one arrowhead for both layouts, its shaft centred on the value it points at on a whole pixel. Where the new value doesn't fit beside the old one, measured on the page, it takes a line of its own, after the arrow turned down: its stem stands where the old pill's bottom edge turns straight and rises to the new value's top through a rounded corner. `ValueChange` (pills and text), `ValueText` and every built-in renderer's replacements use it, so an arrow never ends a line with nothing after it.
