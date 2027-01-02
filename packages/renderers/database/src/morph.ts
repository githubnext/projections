import {lerp, lerpBox, smooth} from './fading.js'
import type {FrameColumn, FrameLink, FrameTable, FrameTag, SchemaFrame} from './frame.js'
import {sideX} from './links.js'
import {carriedRoute, morphedRoute} from './switch-routes.js'
import {turnFit} from './interpolate-links.js'
import {crampedPresence} from './constants.js'
import type {SchemaBox, SchemaPoint} from './schema.js'

/** How present something only one frame has is: what leaves fades out as the move starts, what arrives fades in as it settles. */
const leaving = (mix: number) => 1 - smooth(mix * 2)
const arriving = (mix: number) => smooth(mix * 2 - 1)

const noRuns: ReadonlySet<number> = new Set()

const lerpPoint = (a: SchemaPoint, b: SchemaPoint, mix: number): SchemaPoint => ({x: lerp(a.x, b.x, mix), y: lerp(a.y, b.y, mix)})

/** Each card's box and its rows' tops: where a link's ends are attached. */
type Places = Map<string, {box: SchemaBox; tops: Map<string, number>}>

function places(tables: readonly FrameTable[]): Places {
  return new Map(
    tables.map(table => [table.change.id, {box: table.box, tops: new Map(table.columns.map(row => [row.change.id, row.top]))}]),
  )
}

/**
 * A card's rows between two layouts: rows both have move, and rows only one has fade. One arriving is never more present
 * than the card has room for it; one leaving fades out where it was, as the card closes, rather than going at once as
 * the card's edge passes it (an edge can cross a whole row in a frame).
 */
function morphColumns(from: readonly FrameColumn[], to: readonly FrameColumn[], mix: number, height: number): FrameColumn[] {
  const before = new Map(from.map(row => [row.change.id, row]))
  const after = new Set(to.map(row => row.change.id))
  const room = (row: FrameColumn) => Math.max(0, Math.min(1, (height - row.top) / row.height))
  return [
    ...to.map(row => {
      const old = before.get(row.change.id)
      if (!old) return {...row, opacity: row.opacity * arriving(mix) * room(row)}
      return {
        ...row,
        top: lerp(old.top, row.top, mix),
        height: lerp(old.height, row.height, mix),
        opacity: lerp(old.opacity, row.opacity, mix),
      }
    }),
    ...from.filter(row => !after.has(row.change.id)).map(row => ({...row, opacity: row.opacity * leaving(mix)})),
  ]
}

/**
 * A card's box while it moves (`box`, from `was`), kept tall enough for the rows only its old layout has (`from`, not
 * in `to`) as they fade out: its edge, which clips what it holds, follows them in as they go, rather than cutting a row
 * still drawn.
 */
function closing(box: SchemaBox, was: SchemaBox, from: readonly FrameColumn[], to: readonly FrameColumn[], mix: number): SchemaBox {
  const kept = new Set(to.map(row => row.change.id))
  const leavingRows = from.filter(row => !kept.has(row.change.id) && row.opacity > 0)
  // No taller than the card was drawn as the move starts: a move that starts mid-move holds what was still drawn.
  const foot = Math.min(was.height, Math.max(0, ...leavingRows.map(row => row.top + row.height)))
  return foot > box.height ? {...box, height: box.height + (foot - box.height) * leaving(mix)} : box
}

/** Tags between two frames: those both draw blend, those only one draws fade in or out in their slots. */
function morphTags(from: readonly FrameTag[], to: readonly FrameTag[], mix: number): FrameTag[] {
  const before = new Map(from.map(tag => [tag.change.id, tag]))
  const after = new Set(to.map(tag => tag.change.id))
  return [
    ...to.map(tag => {
      const old = before.get(tag.change.id)
      return {...tag, opacity: old ? lerp(old.opacity, tag.opacity, mix) : tag.opacity * arriving(mix)}
    }),
    ...from.filter(tag => !after.has(tag.change.id)).map(tag => ({...tag, opacity: tag.opacity * leaving(mix)})),
  ]
}

/**
 * A schema frame between two layouts of it (before and after a change of scope or a fold opening): cards and rows move
 * from their old places to their new ones, and every link stays attached to the rows it joins while they move. Only
 * what one layout has fades: a card, row or link the change adds or removes. `mix` runs from 0 (`from`) to 1 (`to`).
 */
export function morphSchemaFrame(from: SchemaFrame, to: SchemaFrame, mix: number): SchemaFrame {
  if (mix >= 1) return to
  const before = new Map(from.tables.map(table => [table.change.id, table]))
  const after = new Set(to.tables.map(table => table.change.id))
  const tables: FrameTable[] = [
    ...to.tables.map(table => {
      const old = before.get(table.change.id)
      if (!old) return {...table, opacity: table.opacity * arriving(mix)}
      const box = closing(lerpBox(old.box, table.box, mix), old.box, old.columns, table.columns, mix)
      return {
        ...table,
        box,
        header: lerp(old.header, table.header, mix),
        opacity: lerp(old.opacity, table.opacity, mix),
        columns: morphColumns(old.columns, table.columns, mix, box.height),
      }
    }),
    ...from.tables.filter(table => !after.has(table.change.id)).map(table => ({...table, opacity: table.opacity * leaving(mix)})),
  ]
  const placed = {from: places(from.tables), to: places(to.tables), now: places(tables)}
  // A link's end where it is in its own layout, carried along with its card and row to where they are now.
  const attach = (point: SchemaPoint, side: 'left' | 'right', table: string, row: string | undefined, own: Places): SchemaPoint => {
    const then = own.get(table),
      now = placed.now.get(table)
    if (!then || !now) return point
    const top = (place: NonNullable<typeof then>) => place.box.y + (row === undefined ? 0 : (place.tops.get(row) ?? 0))
    return {x: point.x + sideX(now.box, side) - sideX(then.box, side), y: point.y + top(now) - top(then)}
  }
  const ends = (link: FrameLink, own: Places) => [
    attach(link.points[0]!, link.sides[0], link.dependent, link.dependentColumn, own),
    attach(link.points.at(-1)!, link.sides[1], link.principal, link.principalColumn, own),
  ]
  const carried = (link: FrameLink, start: SchemaPoint, end: SchemaPoint) => carriedRoute(link.points, start, end)
  // A link only one scope draws is only as present as its turns have room where its cards are now (as the comparison's),
  // and stays faint (`crampedPresence`) rather than gone where the move leaves them none from one frame to the next.
  // Its own opacity already holds the room its turns had where its frame drew it, so only the change from that counts:
  // at the move's end it is exactly as present as its frame draws it.
  const fitting = (link: FrameLink, points: readonly SchemaPoint[]) => {
    const own = link.shape === 'curved' && link.dependent !== link.principal ? turnFit(link.points, link.sides, noRuns) : 0
    if (own <= 0) return 1
    else return Math.max(crampedPresence, Math.min(1, turnFit(points, link.sides, noRuns) / own))
  }
  // Each link and the one it was: by its key, else the same relationship drawn another way (between rows in one layout
  // and between the tables' headers in the other, as when its column folds).
  const keys = new Set(to.links.map(link => link.key))
  const unmatched = from.links.filter(link => !keys.has(link.key))
  const byKey = new Map(from.links.map(link => [link.key, link]))
  const previous = new Map<string, FrameLink>()
  const taken = new Set<string>()
  for (const link of to.links) {
    const was = byKey.get(link.key) ?? unmatched.find(item => item.relationship === link.relationship && !taken.has(item.key))
    if (!was) continue
    previous.set(link.key, was)
    taken.add(was.key)
  }
  const links: FrameLink[] = [
    ...to.links.map(link => {
      const was = previous.get(link.key)
      const [startTo, endTo] = ends(link, placed.to)
      if (!was) {
        const points = carried(link, startTo!, endTo!)
        return {...link, points, opacity: link.opacity * arriving(mix) * fitting(link, points)}
      }
      const [startFrom, endFrom] = ends(was, placed.from)
      // Each end between where it was and where it goes on its moving row, unless it changes sides: then on its new side.
      const start = was.sides[0] === link.sides[0] ? lerpPoint(startFrom!, startTo!, mix) : startTo!
      const end = was.sides[1] === link.sides[1] ? lerpPoint(endFrom!, endTo!, mix) : endTo!
      const alike =
        was.shape === link.shape &&
        was.points.length === link.points.length &&
        was.sides[0] === link.sides[0] &&
        was.sides[1] === link.sides[1]
      const opacity = lerp(was.opacity, link.opacity, mix)
      // Through other ranks: crossings only one layout has grow out of an end, as the comparison draws them.
      const morphed = alike ? undefined : morphedRoute(was, link, [from.mode, to.mode], mix, start, end)
      if (morphed) return {...link, ...morphed, opacity}
      const points = alike
        ? [start, ...link.points.slice(1, -1).map((point, index) => lerpPoint(was.points[index + 1]!, point, mix)), end]
        : carried(link, start, end)
      const tracks =
        alike && was.tracks.length === link.tracks.length
          ? link.tracks.map((track, index) => lerp(was.tracks[index]!, track, mix))
          : link.tracks
      return {...link, points, tracks, opacity}
    }),
    ...from.links
      .filter(link => !taken.has(link.key))
      .map(link => {
        const [start, end] = ends(link, placed.from)
        const points = carried(link, start!, end!)
        return {...link, points, opacity: link.opacity * leaving(mix) * fitting(link, points)}
      }),
  ]
  const tagMove = {origin: from, to: to.tags.map(tag => tag.change.id), mix}
  return {
    ...to,
    width: lerp(from.width, to.width, mix),
    height: lerp(from.height, to.height, mix),
    tables,
    links,
    tags: morphTags(from.tags, to.tags, mix),
    tagMove,
  }
}
