// What a move between two frames starts from: what each frame draws, and each link it draws and the one before it.
import {VISIBLE} from './fading.js'
import type {FrameLink, SchemaFrame} from './frame.js'
import type {LinkShape} from './links.js'
import {pixelTolerance} from './constants.js'

/** Whether a link is drawn the same way in two frames: the same shape, waypoints and sides, so its waypoints can move. */
export function drawnAlike(was: FrameLink, link: FrameLink): boolean {
  return (
    was.shape === link.shape && was.points.length === link.points.length && was.sides[0] === link.sides[0] && was.sides[1] === link.sides[1]
  )
}

/** Whether a link is drawn through the same points in two frames: it doesn't move, though a card may move past it. */
export function samePoints(was: FrameLink, link: FrameLink): boolean {
  return (
    was.points.length === link.points.length &&
    was.points.every((point, index) => {
      const other = link.points[index]
      return other !== undefined && Math.abs(point.x - other.x) < pixelTolerance && Math.abs(point.y - other.y) < pixelTolerance
    })
  )
}

/**
 * Each card's place in two frames, keeping only the cards placed in both whose place changes: the ones that move past
 * a link that stays where it is.
 */
export function shiftedOnly<Box extends {x: number; y: number; width: number; height: number}>(
  places: readonly [{tables: ReadonlyMap<string, Box>}, {tables: ReadonlyMap<string, Box>}],
): readonly [{tables: Map<string, Box>}, {tables: Map<string, Box>}] {
  const [a, b] = places
  const moved = (box: Box, other: Box | undefined) =>
    other !== undefined &&
    (Math.abs(box.x - other.x) >= pixelTolerance ||
      Math.abs(box.y - other.y) >= pixelTolerance ||
      Math.abs(box.width - other.width) >= pixelTolerance ||
      Math.abs(box.height - other.height) >= pixelTolerance)
  const ids = new Set([...a.tables].filter(([id, box]) => moved(box, b.tables.get(id))).map(([id]) => id))
  const only = (tables: ReadonlyMap<string, Box>) => new Map([...tables].filter(([id]) => ids.has(id)))
  return [{tables: only(a.tables)}, {tables: only(b.tables)}]
}

/**
 * Each link `to` draws and the one `from` drew for it: by its key, else the same relationship drawn another way
 * (between rows in one layout and between the tables' headers in the other, as when its column folds).
 */
export function linkPairs(from: SchemaFrame, to: SchemaFrame): Map<string, FrameLink> {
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
  return previous
}

/** A frame's drawing of a link as the link morph reads one (`linkMorph`): its route between its ends, on its sides. */
export function shapeOf(link: FrameLink, mode: SchemaFrame['mode']): LinkShape {
  const start = link.points[0] ?? {x: 0, y: 0}
  return {
    mode,
    sides: link.sides,
    route: link.points.slice(1, -1),
    tracks: link.tracks,
    ports: {from: 0, to: 0},
    start,
    end: link.points.at(-1) ?? start,
    signature: '',
  }
}

const drawnFrames = new WeakMap<SchemaFrame, SchemaFrame>()

/**
 * What a frame draws: without the cards, rows, links, tags and namespace boxes it keeps at no opacity, as a move
 * interrupted mid-way keeps what it was taking away. A move starts from what is drawn, so such a card is one that
 * arrives (after its namespace's box has room), never one that moves while its box waits to fade in.
 */
export function drawnOf(frame: SchemaFrame): SchemaFrame {
  const found = drawnFrames.get(frame)
  if (found) return found
  const shown = <T extends {opacity: number}>(items: readonly T[]) => items.filter(item => item.opacity > VISIBLE)
  const tables = shown(frame.tables).map(table => {
    const columns = shown(table.columns)
    return columns.length === table.columns.length ? table : {...table, columns}
  })
  const hides =
    tables.length !== frame.tables.length ||
    tables.some((table, index) => table !== frame.tables[index]) ||
    frame.links.some(link => link.opacity <= VISIBLE) ||
    frame.tags.some(tag => tag.opacity <= VISIBLE) ||
    (frame.groups ?? []).some(group => group.opacity <= VISIBLE)
  const drawn = hides
    ? {
        ...frame,
        tables,
        links: shown(frame.links),
        tags: shown(frame.tags),
        ...(frame.groups ? {groups: shown(frame.groups)} : {}),
      }
    : frame
  drawnFrames.set(frame, drawn)
  return drawn
}
