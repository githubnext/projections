# Renderer kit: frames

A frame (`Group`, or anything with `pk-frame`) is a bordered, rounded box whose
contents fill it to its edge. This guide covers how its border stays whole over
what it holds, and how the kit layers a frame's contents, a change run's edges
and a graph's stage.

## Borders drawn over their contents

`Group` is the kit's frame: a bordered, rounded box with filled contents. A fill
that meets the border's curve, even one concentric with it, dilutes the border's
antialiased pixels, so the arc comes out thinner than the sides (runtime
policy's header band did this). So a group draws its border a second time over
everything it holds, as an overlay on `--pk-layer-frame`, and change runs draw
their edges above that on `--pk-layer-change-edge`, so the change color still
wins the boundary. Two rules keep this working:

- Nothing between a group and the runs inside it may form a stacking context
  (`isolation`, a `z-index` on a positioned wrapper, `opacity` below 1,
  `transform`, `filter`), or the runs' edges sink under the group's.
- While the SDK rings a group, the ring is its edge: the overlay steps aside and
  the runs inside drop under the group's paint, since an outline paints under
  positioned descendants. The SDK publishes the state as `--projections-ringed`
  (1 on a ringed HTML unit, never inherited). A unit with positioned rows can
  query it with `@container style(--projections-ringed: 1)`, as runtime policy's
  hook lanes do.

`DataTable` draws its frame's top again outside its scroll box, from a box that
never scrolls, because the scroll box's rounded clip thins any line inside it
that follows the same curve. The harness `frames` spec checks every scenario's
groups and tables in pixels, light and dark: each corner's arc stays within 93%
to 160% of its sides, and no stacking context sits between a group and its runs.

## How frames layer

The kit makes every layering decision outside a data table in one place, the
ordered lists in `packages/renderers/kit/src/layers.ts`, and derives each
z-index from them (`--pk-layer-<name>`, in `styles/layers.generated.css`). A
data table's lists are there too
([How table lines layer](renderer-kit-tables.md#how-table-lines-layer)). To
change which layer is on top, reorder a list and run `npm run tools -- fix`. It
regenerates the layers and the lists below. A kit test fails on a z-index in the
kit's CSS that the lists don't name, and the database renderer's tests do the
same for its own.

<!-- layers:start -->

**Inside a frame**, top to bottom:

| Layer             | Why                                                                                                                                                                                                                            |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `change-crossing` | A change run's edges that cross a line another run's side lies on, over that side, where two of the lines there are the run's (text diff's After line, whose top and bottom edges cross the line between the columns it owns). |
| `change-edge`     | A change run's edges, over the frame's edge where they share it, so the boundary is in the change's hue.                                                                                                                       |
| `frame`           | The frame's edge, drawn again over everything it holds, so no fill inside it covers or thins it at its corners.                                                                                                                |
| `status-tab`      | A pill's status tab, hanging over what comes after it, under the frame's edge.                                                                                                                                                 |
| `frame-content`   | What the frame holds, in document order: its fills, rows and cards.                                                                                                                                                            |
| `under-frame`     | Under the frame's paint, so its ring is never covered: a group in another's body, and while the SDK rings a frame, its change runs and a database table's rows (an outline paints under positioned descendants).               |

**A graph's stage**, top to bottom:

| Layer           | Why                                                                                                |
| --------------- | -------------------------------------------------------------------------------------------------- |
| `shared-routes` | The shared dependencies list, opened from the footer, over the rest of the footer and the drawing. |
| `graph-footer`  | The footer strip, over the stage's foot, where the drawing scrolls under it.                       |
| `graph-drawing` | The drawing.                                                                                       |

**Cards in transit**, top to bottom:

| Layer           | Why                                                                                                           |
| --------------- | ------------------------------------------------------------------------------------------------------------- |
| `transit-heads` | The arrowheads of a card in transit's links, over it and the cards it passes, so each tip lies on its border. |
| `transit-card`  | A card an animation carries over others, over the cards that stay.                                            |
| `transit-links` | A card in transit's links, over the cards that stay, so they go with it where it passes over them.            |
| `resting-cards` | The cards that stay where they are, with their links and arrowheads, in document order.                       |

<!-- layers:end -->
