// How a data table (`DataTable`) layers what it draws: the one place each decision is made. Each list is ordered top to
// bottom, and every z-index in the table's CSS is derived from it (scripts/table-layers.mjs writes
// styles/table-layers.generated.css and the table guide's "How table lines layer"): to change a decision, reorder a list
// and run `npm run tools -- fix`. This module imports nothing, so the script reads it as it is.

/** One layer: its name (its custom property is `--pk-table-layer-<name>`) and why it sits where it does. */
export interface TableLayer {
  name: string
  why: string
}

/** An ordered list of layers in one stacking context, top to bottom, and the layer at z-index 0 there. */
export interface TableLayerList {
  /** What the list layers, in a few words. */
  title: string
  /** The context's own paint, at z-index 0: the layers above it are positive, those below it negative. */
  base: string
  layers: readonly TableLayer[]
}

/**
 * Where a table's lines meet, which one is drawn on top, top to bottom: the lines are layered in the frame's stacking
 * context by the row (or part of the frame) that draws them, and a column's own lines (its hairlines and divider) cross
 * a row's rules only where they rank above them. A row's sides are the frame's sides there, drawn in the row's own
 * kind, so a changed row's sides take its hue.
 */
export const tableLinePrecedence: TableLayerList = {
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
export const tableRowLayers: TableLayerList = {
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
export const tableGroupLayers: TableLayerList = {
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
export function unhonoredOrders(list: TableLayerList = tableLinePrecedence): string[] {
  const depths = tableLayerDepths(list)
  const columns = depths.filter(({name}) => tableColumnLineKinds.includes(name))
  const others = depths.filter(({name}) => name !== list.base && !tableColumnLineKinds.includes(name))
  return columns.flatMap(column =>
    others
      .filter(other => column.z > other.z)
      .map(other => `${column.name} ranks above ${other.name}, but a column's lines are drawn inside its row, under ${other.name}`),
  )
}

/** Every list, in the order the generated CSS and the guide set them out. */
export const tableLayerLists: readonly TableLayerList[] = [tableLinePrecedence, tableRowLayers, tableGroupLayers]

/** Each layer's z-index in its list: its distance above the list's base (negative below it). */
export function tableLayerDepths(list: TableLayerList): {name: string; z: number; why: string}[] {
  const base = list.layers.findIndex(layer => layer.name === list.base)
  if (base < 0) throw new Error(`${list.title}: its base, ${list.base}, isn't one of its layers`)
  return list.layers.map((layer, index) => ({name: layer.name, z: base - index, why: layer.why}))
}
