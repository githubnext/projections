// How the kit layers what it draws: the one place each decision is made. Each list is ordered top to bottom, and every
// z-index in the kit's CSS is derived from one (scripts/layers.mjs writes the generated stylesheets and the guides'
// lists): to change a decision, reorder a list and run `npm run tools -- fix`. A data table's lists set
// `--pk-table-layer-<name>` (styles/table-layers.generated.css, the table guide's "How table lines layer"); the rest
// set `--pk-layer-<name>` (styles/layers.generated.css, the frames guide's "How frames layer"). This module imports
// nothing, so the script reads it as it is.

/** One layer: its name (its custom property is its family's prefix and the name) and why it sits where it does. */
export interface Layer {
  name: string
  why: string
}

/** An ordered list of layers in one stacking context, top to bottom, and the layer at z-index 0 there. */
export interface LayerList {
  /** What the list layers, in a few words. */
  title: string
  /** The context's own paint, at z-index 0: the layers above it are positive, those below it negative. */
  base: string
  layers: readonly Layer[]
}

/**
 * Where a table's lines meet, which one is drawn on top, top to bottom: the lines are layered in the frame's stacking
 * context by the row (or part of the frame) that draws them, and a column's own lines (its hairlines and divider) cross
 * a row's rules only where they rank above them. A row's sides are the frame's sides there, drawn in the row's own
 * kind, so a changed row's sides take its hue.
 */
export const tableLinePrecedence: LayerList = {
  title: 'Where lines meet, which is on top',
  base: 'row-rule',
  layers: [
    {
      name: 'frame-top',
      why: "The frame's top edge and corners, drawn again over everything outside the scroll box, so the curve they follow isn't thinned by clipping.",
    },
    {
      name: 'ring',
      why: "A ringed row (hovered, selected or focused): its ring is its edge while it shows, the heading's rule included.",
    },
    {
      name: 'change-hue',
      why: "A changed row whose lines carry its hue (added, removed, renamed, or modified with no changed cells): a change's hue wins over every neutral line, so the row is outlined on all four sides.",
    },
    {
      name: 'held-change',
      why: 'A modified row drawn around its changed cells keeps its amber edge on all four sides, under a neighbour drawn wholly in its hue.',
    },
    {
      name: 'heading-rule',
      why: "The heading's rule is the frame's, so between neutral rows it is the frame's color whichever row the sort puts under it (githubnext/projections#71).",
    },
    {
      name: 'held-neutral',
      why: 'A row drawn neutral around its changed cells (renamed, its new name a changed cell): gray, so the heading keeps its rule over it.',
    },
    {
      name: 'frame-foot',
      why: "The frame's bottom edge and corners, over the last row's bottom line, whichever row the sort puts there.",
    },
    {
      name: 'divider',
      why: "A column's divider (`divider`), where a tinted column's hairline would share its edge.",
    },
    {
      name: 'column-hairline',
      why: "A tinted column's hairlines (`tint`), unbroken over the quieter rules between rows.",
    },
    {
      name: 'row-rule',
      why: "The rules between rows and an unchanged row's sides, the quietest lines.",
    },
  ],
}

/** The parts of one row, top to bottom, in the row's own stacking context. */
export const tableRowLayers: LayerList = {
  title: "A row's parts",
  base: 'row-content',
  layers: [
    {
      name: 'sticky-edge',
      why: "A fold's or group heading's own line for the frame's left edge, over the button it spans, in view as the table scrolls.",
    },
    {name: 'row-content', why: "The row's own paint and what it holds."},
    {
      name: 'frozen-cell',
      why: 'The frozen first column and Change column, over the cells that scroll under them, and under the row, so they never cover its ring.',
    },
    {name: 'scrolling-cell', why: 'The cells that scroll sideways under the frozen ones.'},
  ],
}

/** A `Group` that holds a table, top to bottom. */
export const tableGroupLayers: LayerList = {
  title: 'A group holding a table',
  base: 'group-paint',
  layers: [
    {name: 'group-paint', why: "The group's own edge and ring."},
    {
      name: 'group-content',
      why: "The table and a group stacked after it, under the group's paint, so they never cover its ring where they reach its edge.",
    },
  ],
}

/** The kinds a column draws (`--pk-table-column-lines`, table-columns.css), the rest being drawn by rows and the frame. */
export const tableColumnLineKinds: readonly string[] = ['divider', 'column-hairline']

/**
 * The orders of `tableLinePrecedence` the CSS can't draw, each a sentence naming the pair: a column's lines are drawn in
 * its row's stacking context, so they can reach over that row's own rules (the `base` kind) but never over a line drawn
 * by another row or the frame. Each column kind must rank below every kind but the base and the other column kinds.
 */
export function unhonoredOrders(list: LayerList = tableLinePrecedence): string[] {
  const depths = layerDepths(list)
  const columns = depths.filter(({name}) => tableColumnLineKinds.includes(name))
  const others = depths.filter(({name}) => name !== list.base && !tableColumnLineKinds.includes(name))
  return columns.flatMap(column =>
    others
      .filter(other => column.z > other.z)
      .map(other => `${column.name} ranks above ${other.name}, but a column's lines are drawn inside its row, under ${other.name}`),
  )
}

/** Every list, in the order the generated CSS and the guide set them out. */
export const tableLayerLists: readonly LayerList[] = [tableLinePrecedence, tableRowLayers, tableGroupLayers]

/**
 * Inside a frame (`pk-frame`, and every `Group`), which isolates its own stacking context: its edge is drawn again over
 * everything it holds, so no fill thins it at its corners, and a change run's edge over that, so a boundary is one line
 * in the change's hue (see the frame in layout.css and the runs in regions.css).
 */
export const frameLayers: LayerList = {
  title: 'Inside a frame',
  base: 'frame-content',
  layers: [
    {
      name: 'change-crossing',
      why: "A change run's edges that cross a line another run's side lies on, over that side, where two of the lines there are the run's (text diff's After line, whose top and bottom edges cross the line between the columns it owns).",
    },
    {
      name: 'change-edge',
      why: "A change run's edges, over the frame's edge where they share it, so the boundary is in the change's hue.",
    },
    {
      name: 'frame',
      why: "The frame's edge, drawn again over everything it holds, so no fill inside it covers or thins it at its corners.",
    },
    {
      name: 'status-tab',
      why: "A pill's status tab, hanging over what comes after it, under the frame's edge.",
    },
    {name: 'frame-content', why: 'What the frame holds, in document order: its fills, rows and cards.'},
    {
      name: 'under-frame',
      why: "Under the frame's paint, so its ring is never covered: a group in another's body, and while the SDK rings a frame, its change runs and a database table's rows (an outline paints under positioned descendants).",
    },
  ],
}

/** A graph canvas's stage: its footer strip floats over the foot of the drawing that scrolls under it. */
export const graphLayers: LayerList = {
  title: "A graph's stage",
  base: 'graph-drawing',
  layers: [
    {
      name: 'shared-routes',
      why: 'The shared dependencies list, opened from the footer, over the rest of the footer and the drawing.',
    },
    {name: 'graph-footer', why: "The footer strip, over the stage's foot, where the drawing scrolls under it."},
    {name: 'graph-drawing', why: 'The drawing.'},
  ],
}

/**
 * A drawing of positioned cards (the database renderer's canvas) while an animation carries a card over others
 * (docs/guides/renderer-kit-scope-switches.md): the card in transit and its links are drawn over the cards that stay, in an order that holds for the
 * whole move. Raised by z-index, so the document keeps its order and each card its element; each card's frame isolates
 * its own stacking context, so nothing inside a card that stays reaches over one in transit.
 */
export const transitLayers: LayerList = {
  title: 'Cards in transit',
  base: 'resting-cards',
  layers: [
    {
      name: 'transit-heads',
      why: "The arrowheads of a card in transit's links, over it and the cards it passes, so each tip lies on its border.",
    },
    {name: 'transit-card', why: 'A card an animation carries over others, over the cards that stay.'},
    {
      name: 'transit-links',
      why: "A card in transit's links, over the cards that stay, so they go with it where it passes over them.",
    },
    {name: 'resting-cards', why: 'The cards that stay where they are, with their links and arrowheads, in document order.'},
  ],
}

/** The kit's lists other than a data table's, in the order the generated CSS and the guide set them out. */
export const kitLayerLists: readonly LayerList[] = [frameLayers, graphLayers, transitLayers]

/** A family of lists: the custom property prefix their layers set, and the lists. */
export interface LayerFamily {
  name: 'table' | 'kit'
  property: string
  lists: readonly LayerList[]
}

/** Every family of the kit's lists: each layer's custom property is its family's prefix and its name. */
export const layerFamilies: readonly LayerFamily[] = [
  {name: 'table', property: '--pk-table-layer-', lists: tableLayerLists},
  {name: 'kit', property: '--pk-layer-', lists: kitLayerLists},
]

/** Each layer's z-index in its list: its distance above the list's base (negative below it). */
export function layerDepths(list: LayerList): {name: string; z: number; why: string}[] {
  const base = list.layers.findIndex(layer => layer.name === list.base)
  if (base < 0) throw new Error(`${list.title}: its base, ${list.base}, isn't one of its layers`)
  return list.layers.map((layer, index) => ({name: layer.name, z: base - index, why: layer.why}))
}
