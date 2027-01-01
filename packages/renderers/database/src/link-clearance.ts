// What the kit's `morphStaysClear` checks for a link's morph (see `link-morph.ts`): its drawing at each mix, how far it
// travels, and the tables it must keep clear of.
import {boxAround, boxTravel, lerpBox, lerpPoint, morphStaysClear} from '@githubnext/projections-renderer-kit'
import {linkRoute} from './link-geometry.js'
import {blendAt, drawnRoute, morphAt, type LinkMorph} from './link-morph.js'
import type {SchemaLayout, SchemaPoint} from './schema.js'

/**
 * Whether every frame of a morph keeps the link out of every table both stages lay out (a table only one stage has is
 * hidden while the cards move), its ports where the tables are: the kit's `morphStaysClear`, with the link drawn as
 * this renderer draws it. Its own two tables are the link's ends (`ends`). A step morphs a link's routes as laid out,
 * each drawn through `drawnRoute` (a bracket at its track in its gap); a view change morphs two frames' links, whose
 * points are already drawn so, and draws the morph's points as they are (`drawn`): the check reads them as drawn.
 */
export function linkMorphStaysClear(
  morph: LinkMorph,
  layouts: readonly [Pick<SchemaLayout, 'tables'>, Pick<SchemaLayout, 'tables'>],
  self: boolean,
  ends: readonly string[],
  drawn = false,
): boolean {
  const [a, b] = layouts
  const cards = [...a.tables].flatMap(([id, box]) => {
    const other = b.tables.get(id)
    return other
      ? [
          {
            at: (mix: number) => lerpBox(box, other, mix),
            swept: boxAround(box, other),
            travel: boxTravel(box, other),
            own: ends.includes(id),
          },
        ]
      : []
  })
  const {mode, sides} = morph.from
  // A self link, or a bracket (`isBracket`), loops out right of its cards.
  const bracket = !self && mode === 'columns' && sides[0] === sides[1]
  const loop = self || bracket
  const portsAt = (mix: number) => [lerpPoint(morph.from.start, morph.to.start, mix), lerpPoint(morph.from.end, morph.to.end, mix)] as const
  // The waypoints drawn between a frame's ports: as the morph gives them, or through `drawnRoute`.
  const between = (route: readonly SchemaPoint[], tracks: readonly number[], start: SchemaPoint, end: SchemaPoint) =>
    drawn ? route : drawnRoute(route, mode, loop, start, end, bracket ? (tracks[0] ?? 0) : undefined)
  const routeAt = (mix: number) => {
    const [start, end] = portsAt(mix)
    const {route, tracks} = morphAt(morph, mix, start, end)
    const points = [start, ...between(route, tracks, start, end), end]
    return linkRoute({points, sides, tracks, shape: mode === 'stack' || loop ? 'orthogonal' : 'curved'})
  }
  // Every point of the padded drawing moves monotonically between its two stages (a lerp, or a growing crossing's
  // clamped rise), so its whole path is no longer than the distance between its two ends along both axes.
  const paddedAt = (mix: number) => {
    const [start, end] = portsAt(mix)
    const blend = blendAt(morph, mix, start, end)
    return [start, ...between(blend.route, blend.tracks, start, end), end]
  }
  const [first, last] = [paddedAt(0), paddedAt(1)]
  const travel = Math.max(
    0,
    ...first.map((point, index) => Math.abs((last[index] ?? point).x - point.x) + Math.abs((last[index] ?? point).y - point.y)),
  )
  return morphStaysClear(routeAt, travel, cards)
}
