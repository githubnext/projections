# Still images

How a renderer draws for a still image, where nothing can be pressed. It assumes
the [renderer SDK](renderer-sdk.md) or the [renderer kit](renderer-kit.md).

A still image (the CLI's `--png`, `--apng` and `--frames`, and so a pull
request's comment images) shows what a person reads, never a control they could
only act on: no expand, fold or sort glyph, no Show or Hide, no standalone `…`
button, no Before/After toggle. A proper text ellipsis that cuts a long name is
text, and stays.

Hosts draw a frame `static` when it becomes a still image or a recording
(`RendererEnvironment.medium`). Draw each control with the kit's `Control`, a
button that acts (`.pk-button`), and give it a `still` form where what it says
still matters, such as a fold's count; leave `still` out when it says nothing on
its own, such as Show all. The choice is made as the frame renders, so the still
form takes the control's place and the layout reflows around it, with no gap
where a button was:

```tsx
import {Control, Text} from '@githubnext/projections-sdk/kit/react'

function MoreFields({count, onOpen}: {count: number; onOpen: () => void}) {
  const more = `${count} more ${count === 1 ? 'field' : 'fields'}`
  return (
    <Control still={<Text tone="muted">{more}</Text>} onClick={onOpen}>
      Show {more}
    </Control>
  )
}
```

The renderer `projections init --renderer custom` scaffolds folds a card's
fields this way (`CardFields`).

For a control `Control` can't draw, such as one styled your own way or an SVG
group that opens something, wrap it in the SDK's `Interactive`, which `Control`
is built on, with the same `still`:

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
generated views do this already. An item drawn as its own button, which selects
it, isn't a control: spread the kit's `useSelectControl()` on it, and it stays,
unselectable, in a still.

## The lint rule

This repository's ESLint configuration holds its renderers to `Control`: its
`controls/still-aware` rule (`tools/scripts/controls-rule.mjs`) reports a
`<button onClick>` that isn't inside an `Interactive`, apart from an item drawn
as its own button. A renderer of your own can copy the rule into its own ESLint
configuration.

## The check

The `still-controls` check draws the renderer static at the end, in its primary
mode and diff, under the Changes scope and All, and fails on every visible
control left: a `button`, link, `role="button"` or form field, anything marked
`data-projections-control` or `data-projections-action` or carrying
`aria-expanded` or `aria-haspopup`, and anything that behaves as a control
though nothing marks it one: an element with a pointer cursor it doesn't
inherit, or with a click listener of its own (`addEventListener('click')`,
`onclick`, or a React `onClick`) outside an item. An item drawn as its own
button, which selects it and opens nothing, is the item and passes, as does a
part of it whose click selects it, and so does an element that holds items, such
as a background whose click clears the selection. Each finding says how to fix
it.

`projections check` and the Inspector's **Run checks** run it by default. The
Playwright helpers (`checkScenario`, `expectScenarioToPass`) run it only when a
test names it, `{checks: ['still-controls']}`, until a memory problem with
checking several large graphs in one page of Playwright's bundled Chromium is
fixed ([#1474](https://github.com/githubnext/projections/issues/1474)).
