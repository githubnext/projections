import type {DrawnSize} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * How much the snapshot's picture draws, from what each shown pane's renderer reported (`drawn`): the largest pane's,
 * by the changes it draws and then its items, since a reader reads every pane and the largest bounds what they take
 * in. Undefined when any shown pane reported none, so a measure is never of part of the picture.
 */
export function snapshotDrawn(panes: readonly {drawn?: DrawnSize | undefined}[]): DrawnSize | undefined {
  let largest: DrawnSize | undefined
  for (const {drawn} of panes) {
    if (!drawn) return undefined
    if (!largest || drawn.changes > largest.changes || (drawn.changes === largest.changes && drawn.items > largest.items)) largest = drawn
  }
  if (!largest) return undefined
  const focused = snapshotFocused(panes.map(pane => pane.drawn?.focused))
  return focused === undefined
    ? {items: largest.items, changes: largest.changes}
    : {items: largest.items, changes: largest.changes, focused}
}

/**
 * Whether the snapshot opened on the item its `--entity` names, from what each pane's renderer said (`focused`): when
 * any pane draws it, the picture is framed on it; when every pane says it draws nothing the ID names, it isn't. Undefined
 * when a pane doesn't say, since a renderer that doesn't say may have framed it.
 */
function snapshotFocused(said: readonly (boolean | undefined)[]): boolean | undefined {
  if (said.includes(true)) return true
  if (said.length && said.every(focused => focused === false)) return false
  return undefined
}
