// Where a schema's tags sit under its cards: wrapped into lines with the kit's `balancedWrap`, and, while the schema
// moves between two frames, each tag's slot moved from one wrap to the other.
import {balancedWrap} from '@githubnext/projections-renderer-kit'

/** Each tag's slot: the pill plus its status tab's reserved room, in canvas coordinates. */
export interface TagSlot {
  x: number
  y: number
  width: number
}

/** The slots' measured sizes: each tag's width, in the order of the tags, their height, and the gaps between them. */
export interface TagSizes {
  widths: number[]
  height: number
  columnGap: number
  rowGap: number
}

/** Where tags sit: each tag's slot, the block's height, and each line's width. */
export interface TagLayout {
  slots: Map<string, TagSlot>
  height: number
  widths: number[]
}

/** The tags `present` names (IDs joined by NUL), in `tags`' order, wrapped into `available` with the kit's `balancedWrap`. */
export function wrapTags(tags: readonly {id: string}[], sizes: TagSizes, available: number, present: string): TagLayout {
  const shown = new Set(present.split('\u0000'))
  const picked = tags.flatMap((tag, index) => (shown.has(tag.id) ? [{id: tag.id, width: sizes.widths[index] ?? 0}] : []))
  const wrap = balancedWrap(
    picked.map(tag => tag.width),
    sizes.columnGap,
    available,
  )
  const slots = new Map<string, TagSlot>()
  wrap.lines.forEach((line, row) => {
    let x = Math.max(0, (available - (wrap.widths[row] ?? 0)) / 2)
    for (const index of line) {
      const tag = picked[index]
      if (!tag) continue
      slots.set(tag.id, {x, y: row * (sizes.height + sizes.rowGap), width: tag.width})
      x += tag.width + sizes.columnGap
    }
  })
  const height = wrap.lines.length ? wrap.lines.length * sizes.height + (wrap.lines.length - 1) * sizes.rowGap : 0
  return {slots, height, widths: wrap.widths}
}

const between = (a: number, b: number, mix: number) => a + (b - a) * mix

/**
 * Tags `mix` of the way from one wrap (`was`) to another (`now`): a tag both place moves between its slots, one only
 * either places stays in its slot (fading in or out there), and the block's height moves with them.
 */
export function movedTags(was: TagLayout, now: TagLayout, mix: number): TagLayout {
  const slots = new Map<string, TagSlot>()
  for (const id of new Set([...was.slots.keys(), ...now.slots.keys()])) {
    const [from, to] = [was.slots.get(id), now.slots.get(id)]
    const [start, end] = [from ?? to, to ?? from]
    if (!start || !end) continue
    slots.set(id, {x: between(start.x, end.x, mix), y: between(start.y, end.y, mix), width: between(start.width, end.width, mix)})
  }
  return {slots, height: between(was.height, now.height, mix), widths: now.widths}
}
