// Moving cards on top, for the database's frames: the kit's `stackingFailures`, with each frame's visible cards in the order
// the view paints them (`paintOrder`).
import {paintOrder} from '../node_modules/.cache/test/stacking.js'

const {stackingFailures} = await import('../../kit/browser/invariants/stacking.ts')

/** A frame's visible cards as `stackingFailures` reads them, bottom first. */
export const stackedFrame = (frame, label) => ({
  progress: frame.stage?.mix ?? 0,
  label,
  cards: paintOrder(frame.tables.filter(table => table.opacity > 0.01)).map((table, order) => ({
    id: table.change.id,
    order,
    box: {left: table.box.x, top: table.box.y, right: table.box.x + table.box.width, bottom: table.box.y + table.box.height},
  })),
})

/** The stacking failures of one move's frames, labeled, with the first and last at rest. */
export const moveFailures = frames =>
  stackingFailures(
    frames.map(([label, frame]) => stackedFrame(frame, label)),
    (_, index) => index === 0 || index === frames.length - 1,
  )
