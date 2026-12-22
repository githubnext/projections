---
id: '0044'
title: Change status is drawn with icons, never text glyphs
status: accepted
date: 2026-12-19
kind: decision
supersedes: ['0026']
superseded_by: []
keywords:
  - change status
  - status
  - status icon
  - status icons
  - statusIcons
  - statusGlyphs
  - glyph
  - glyphs
  - text glyph
  - sign
  - signs
  - plus
  - minus
  - tilde
  - arrow
  - + − ~ →
  - circled
  - circled icon
  - bare
  - bare icon
  - not encircled
  - inline mark
  - inline gap
  - pixel snapping
  - crisp
  - badge
  - icon only
  - icon-only
  - Removed
  - Added
  - Modified
  - Renamed
  - removed was removed
  - quantity
  - +9 lines
  - status-glyphs
  - renderer design
paths:
  - "packages/renderers/**"
  - packages/renderers/kit/src/emphasis.ts
  - packages/renderers/testing/src/checks/frame/status-glyphs.ts
  - packages/renderers/sdk/src/change-mark.ts
  - packages/host/core/src/ui/summary-bar.tsx
  - packages/host/vscode-ui/src/summary-bar.tsx
  - packages/renderers/sdk/icons.css
  - packages/host/core/src/stage/whole-pixels.ts
  - packages/cli/templates/SKILL.md
  - docs/agents/create-projection.md
links:
  - "packages/renderers/testing/README.md"
---

# Change status is drawn with icons, never text glyphs

## Decision

Rendered output, the hosts' summary bars included, draws a change's status with
the kit's change icons (`statusIcons`), never a text character (`+`, `−`, `-`,
`~`, `→`) or a mark drawn to look like one. Text glyphs (`statusGlyphs`) are for
plain text only: titles, tooltips, keys and the host's text view. Where the
words state the change as a quantity or a before and after (`+9 lines`,
`77 → 158 lines`, `+340 B`), no icon is drawn. A mark where a text sign would
stand (before a value, a list member, a chip, a line, a count or in a gutter) is
the change icon's bare variant (`bareIconValues`): the same plus, minus and
tilde, not encircled. A status word (`Removed`, `Added`, `Modified`, `Renamed`)
keeps its filled, circled badge beside it.

## Why

A change looks the same wherever it is drawn only if every renderer uses the
icon, not each view its own way. A text glyph changes with the font, sits on the
text's baseline rather than centered, and reads as part of the text: a bare `−`
before `Removed` reads as "removed was removed", and a `~` before a count reads
as "about". A signed quantity already says what changed, so an icon beside it
only repeats it. A mark set in a run of text or a count reads as part of it: the
bare glyph keeps the sign's shape and weight, where a filled disc would read as
a status badge of its own in the middle of the text.

## Implications

- A status part draws `StatusPart.icon` beside its word; `StatusPart.glyph` is
  for plain text only.
- A sign marking a value, a list member, a chip, a line or a cell (`+ lodash`)
  is the change's icon in its bare variant (the kit's `ChangeSign`, or
  `variant="bare"` on `Icon` and `SvgIcon`), with the change in words for
  assistive technology.
- An arrow between two values (`before → after`) is a transition, not a status,
  and stays text.
- The `status-glyphs` check fails a status drawn as a text glyph, and a change
  icon drawn filled outside a status (an inline mark), so a renderer that breaks
  this rule fails `projections check` and its harness.
- The hosts' summary bars draw each change count after its change's bare icon
  (`ChangeMark`), on whole pixels, as 0026 drew its marks; this supersedes
  0026's pixel-snapped `+`, `−` and `~`.
- An inline mark is nearer what it marks than anything else: its ink is 2px from
  its count or value, and a count's pair is 8px from the pair before it (a
  summary bar, a tray, a value's sign). Review picked 2px over 1px, where `−14`
  reads as a negative number, and 3px.
- A bare mark is as crisp as a hinted text sign: its image is the largest odd
  number of whole pixels its box holds, on whole pixels, and its straight
  strokes are one CSS pixel wide at any size, so each covers whole rows or
  columns rather than two at half ink (icons.css's bare variant,
  `iconMaskStyle`, `SvgIcon`; the kit's `bare-strokes` browser test). A host
  keeps whatever holds a mark on whole pixels without a fractional transform,
  which would move every mark inside it half a pixel off.

## Rejected alternatives

- Fixing each renderer as it is reviewed: the rule is for every renderer, and
  only a failing check keeps new ones to it.
- An icon before a quantity too (the added icon before `+9 lines`): the quantity
  already says the change, and the icon only repeats it.
- The filled, circled badge for inline marks too: in summary-bar counts, a
  tray's counts, list members and a signature's gutter it reads as a status of
  its own in the middle of the text, and review chose the glyph not encircled.
