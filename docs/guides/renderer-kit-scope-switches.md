# Renderer kit: scope switches

When the host switches between the Changes scope and All, a renderer moves its
picture from the old view to the new one rather than jumping. The `scope-switch`
check fails a renderer that declares the Changes scope (`changesScope`) when an
item in view jumps to its new place in one frame.

## The page glides by default

The kit's shell measures the page as the host's new scope arrives and, once the
renderer has drawn it, moves each block from where it was to where it is:

- A block both views draw glides to its new place, carrying what it holds.
- A block only the new view draws fades in where it goes, or opens out of the
  closed fold that presented it (`data-entity-aliases`).

A list folded with `useFolds` and `Fold`, a `DataTable`, a `Group`, or any other
HTML a renderer lays out with CSS gets this with no code of its own. The glide
runs on the graph canvas's clock: it takes longer the farther its farthest block
travels (`viewChangeDuration`), and under the host's reduced motion the new view
lands at once.

## A picture you lay out yourself

The page glide can't see inside a picture you lay out yourself, such as an SVG
canvas, a packing, or absolutely placed cards. Move it yourself:

```tsx
const target = useMemo(() => ({circles, view}), [circles, view])
const {circles: drawn, view: shown} = useScopeMorph(target, props, morph, travel).frame
```

- `morph(from, to, mix)` returns the frame `mix` (0 to 1) of the way between two
  of your frames. Fade in what only `to` draws with `arrivalPresence`.
- `travel(from, to)` says how far the farthest thing drawn moves, in CSS px,
  which sets how long the move takes.
- When the layout for a new scope arrives later, as one laid out in the
  background does, use `useViewMorph(frame, view, morph, options)` instead,
  keyed on the scope the drawn layout was laid out for.

Spread the SDK's `ownViewChange` onto the picture's root, so the page glide
leaves what is inside it alone, as `GraphCanvas` does. If part of the picture
draws the new scope a render or more after the switch, call
`useScopeLanding(pending)` while it does: the page glide waits until it has
drawn.

Keep the view where it was while the picture moves. A stage that refits or
scrolls to the new layout's opening view in one frame jumps every card with it,
however smoothly the cards move within the stage.
