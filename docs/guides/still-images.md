# Still images

How a renderer draws for a still image, where nothing can be pressed. It assumes
the [renderer SDK](renderer-sdk.md) or the [renderer kit](renderer-kit.md).

A still image (the CLI's `--png`, `--apng` and `--frames`, and so a pull
request's comment images) shows what a person reads, never a control they could
only act on: no expand, fold or sort glyph, no Show or Hide, no standalone `…`
button, no Before/After toggle. A proper text ellipsis that cuts a long name is
text, and stays.

Hosts draw a frame `static` when it becomes a still image or a recording
(`RendererEnvironment.medium`). Wrap each control in the SDK's `Interactive`,
and give it a `still` form where what it says still matters, such as a fold's
count; leave `still` out when it says nothing on its own, such as a sort arrow.
The choice is made as the frame renders, so the still form takes the control's
place and the layout reflows around it, with no gap where a glyph was:

```tsx
import {Interactive} from '@githubnext/projections-sdk/renderer/react'

function UnchangedFields({count, open, onToggle}: {count: number; open: boolean; onToggle: () => void}) {
  const fields = `${count} unchanged ${count === 1 ? 'field' : 'fields'}`
  return (
    <Interactive still={<span className="fold">{fields}</span>}>
      <button type="button" className="fold" aria-expanded={open} onClick={onToggle}>
        <ChevronIcon open={open} /> {open ? `Hide ${fields}` : fields}
      </button>
    </Interactive>
  )
}
```

Where a hook reads better (a component that only drops its control's attributes,
or a layout that keeps no room for one), `useMedium()` returns `'static'` or
`'interactive'`. A renderer without React reads `renderer.environment?.medium`,
and CSS can hide a control under `:root[data-medium='static']`, with
`display: none` so it frees its room. The kit's folds, tables, graph cards and
generated views do this already. Mark a control the check wouldn't otherwise
recognize, such as an SVG group that opens something, with
`data-projections-control`.

## The check

The `still-controls` check draws the renderer static at the end, in its primary
mode and diff, under the Changes scope and All, and lists every visible control
left: a `button`, link, `role="button"` or form field, and anything marked
`data-projections-control` or `data-projections-action` or carrying
`aria-expanded` or `aria-haspopup`. An item drawn as its own button, which
selects it and opens nothing, is the item and passes. The built-in renderers'
own CI fails on it. For your renderer it's advice, and for now it runs only when
named: `projections check --only still-controls`. It isn't in
`projections check`'s default set until a memory problem with checking several
large graphs in one run is fixed
([#1474](https://github.com/githubnext/projections/issues/1474)).
