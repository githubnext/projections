---
section: behaviour-changes
---

- **The new `status-glyphs` check fails change status drawn as a text glyph** (#1507). `projections check` and the renderer test helpers fail a renderer that draws `+`, `−`, `-`, `~`, `→` or `−/+` before a status word (`− Removed`), or, where a change is marked, as the status alone, before what changed (`+ lodash`) or before a count (`~3`), and a change icon drawn filled (its circled badge) outside a status. Draw the kit's change icon (`statusIcons`) as a badge beside a status word, and its bare variant, not encircled, as a mark before what changed (the kit's `ChangeSign`); the kit's `ValueList`, `ValueMark`, `ValueChange` and `Chip` signs now do. Text glyphs (`statusGlyphs`, `listSigns`) stay for plain text such as titles. See [decision 0044](.decisions/0044-status-icons-never-text-glyphs.md).
