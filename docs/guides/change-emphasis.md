# Change emphasis and the checks

How a renderer shows each item's change so that the renderer checks agree with
it. It assumes the [renderer kit](renderer-kit.md).

Three renderer checks read how an item shows its change, and they pull in
different directions until you see the one rule behind them: **each item has one
emphasis, between 0 and 1, and everything that shows its change (color, status
words, a status tab) follows it.**

- **Neutral endpoints** (`neutral-endpoints`): at progress 0 and 1 every item is
  painted exactly as in an unchanged comparison of that revision. The check
  compares every painted part of the item, so an extra empty element counts too.
- **Change status as text** (`status-text`): with highlighting on, every change
  is named in words: in the diff; after each step when animated; and, for a
  renderer with side by side but no animation, at progress 0 (Before names
  removals) and 1 (After names additions and changes).
- **No layout shift** (`stable-layout`): turning highlighting on or off moves or
  resizes nothing, in the diff and through the transition.

The recipe:

1. **Take the emphasis from the shell.** `props.emphasis(row, id)` is the
   step-scoped emphasis: 0 at both endpoints of the animation, the host's
   highlighting once a change's step begins, and the host's highlighting
   directly in a held side-by-side or swipe pane. Use it in the diff and, if the
   renderer animates, everywhere.
2. **Without animated mode, use `presentedEmphasis` outside the diff.** The
   checks present a side-by-side-only renderer's two panes as progress 0 and 1
   with highlighting on, so its Before must name removals at progress 0, where a
   step-scoped emphasis is still 0. `presentedEmphasis(row, props.highlighting)`
   is the host's highlighting for every changed row; at the endpoints of a plain
   load the host's highlighting is 0, so the item stays neutral there. The
   built-in `api`, `agentic-workflows` and `runtime-policy` renderers do this.
3. **Show status only above 0.01, in room that is always there.** Draw status
   words and tabs only when the emphasis is above 0.01 (the kit's components
   already do). Reserve their room for every item alike, changed or not, so
   showing them moves nothing. Mount a `StatusTab` in every pill, as the
   `database` renderer's tags do, and let it draw nothing at 0, never only in
   changed pills: its room (`.pk-status-tab-room`) is part of what the pill
   paints, so mounting it only where something changed makes an endpoint differ
   from an unchanged comparison.
4. **Let emphasis change paint, never boxes.** Fade color and words with it (the
   kit's `--emphasis` custom property on the item, `edgePaint` for lines); keep
   borders, padding and sizes the same at every emphasis.

```tsx
import type {Entity} from '@githubnext/projections/schemas'
import type {EntityChange} from '@githubnext/projections/renderer'
import {isChanged, presentedEmphasis} from '@githubnext/projections/kit'
import {StatusTab, type RendererProps} from '@githubnext/projections/kit/react'

type Row = EntityChange<Entity> & {label: string}

// This renderer declares comparisonModes: ['diff', 'side-by-side'], no animated.
function emphasisOf(props: RendererProps, row: Row): number {
  if (!props.comparing || !isChanged(row)) return 0
  return props.diff ? props.emphasis(row, row.id) : presentedEmphasis(row, props.highlighting)
}

function Pill({props, row}: {props: RendererProps; row: Row}) {
  const emphasis = emphasisOf(props, row)
  return (
    <button data-entity-id={row.id} className="my-pill" style={{'--emphasis': emphasis} as React.CSSProperties}>
      {row.label}
      {/* In every pill: it draws nothing for an unchanged row, or at 0. */}
      <StatusTab change={row} emphasis={emphasis} />
    </button>
  )
}
```

When `neutral-endpoints` fails, its message names the property that changed, or
the part one side draws and the other doesn't. Run just that check while you fix
it: `projections check -p <id> --scenario <id> --only neutral-endpoints`.
