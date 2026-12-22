import {compareIds, portSpacing, routeTracks, spreadPorts, sTurn} from '@githubnext/projections-renderer-kit'
import {anchorY} from './geometry.js'
import {
  schemaMetrics,
  type SchemaBox,
  type SchemaLayout,
  type SchemaLayoutMode,
  type SchemaLink,
  type SchemaModel,
  type SchemaPoint,
} from './schema.js'
import type {FrameLink} from './frame.js'
import {
  selfLoop,
  rowPortInset,
  selfLoopClearance,
  linkRadius,
  pointEpsilon,
  rankGapGrowth,
  trackGrowthPerLack,
  trackSlack,
} from './constants.js'
export {selfLoop, turnRoom} from './constants.js'

/**
 * Where a link leaves its dependent row and enters its principal row (or a
 * card's header, without a row offset), on which sides, and its shape. A
 * self-link in columns loops out to the card's right; `loop` is its route.
 */
export function linkEnds(
  link: SchemaLink,
  source: SchemaBox,
  target: SchemaBox,
  fromTop: number | undefined,
  toTop: number | undefined,
  mode: SchemaLayoutMode,
  fromHeader: number,
  toHeader: number,
): {start: SchemaPoint; end: SchemaPoint; sides: FrameLink['sides']; shape: FrameLink['shape']; loop?: SchemaPoint[]} {
  // A link meets a row's (or header's) first line, however tall the row grows.
  const fromY = anchorY(source, fromTop, fromHeader)
  const toY = anchorY(target, toTop, toHeader)
  const self = link.dependent === link.principal
  const sides: FrameLink['sides'] = sidesOf(source, target, self, mode)
  const edge = (box: SchemaBox, side: 'left' | 'right') => (side === 'left' ? box.x : box.x + box.width)
  const start = {x: edge(source, sides[0]), y: fromY}
  const end = {x: edge(target, sides[1]), y: toY}
  const loop = self || sides[0] === sides[1]
  const shape = mode === 'stack' || loop ? 'orthogonal' : 'curved'
  if (!loop || mode !== 'columns') return {start, end, sides, shape}
  return {
    start,
    end,
    sides,
    shape,
    loop: [
      {x: start.x + selfLoop, y: fromY},
      {x: start.x + selfLoop, y: toY},
    ],
  }
}

/** One end of a link, for `linkPortOffsets`. */
export interface LinkEnd {
  key: string
  end: 'from' | 'to'
  /** The row (or header) and side it meets: ends sharing one are spread together. */
  group: string
  /** Where the link comes from at this end (its next point's y), to order the ends so they never cross. */
  approach: number
  /** The room about its anchor, within its row. */
  room: number
}

/**
 * How far each link's ends sit from their row's anchor: links meeting one row
 * on one side are spread evenly over a band centred on the anchor, ordered by
 * where they come from (see the kit's `spreadPorts`); a lone link meets the
 * anchor itself.
 */
export function linkPortOffsets(ends: readonly LinkEnd[]): Map<string, {from: number; to: number}> {
  const groups = new Map<string, LinkEnd[]>()
  for (const end of ends) groups.set(end.group, [...(groups.get(end.group) ?? []), end])
  const result = new Map<string, {from: number; to: number}>()
  for (const group of groups.values()) {
    const ordered = group.toSorted((a, b) => a.approach - b.approach || compareIds(a.key, b.key) || (a.end < b.end ? -1 : 1))
    const offsets = spreadPorts(ordered.length, Math.min(...ordered.map(end => end.room)), portSpacing, rowPortInset)
    ordered.forEach((end, index) => {
      const entry = result.get(end.key) ?? {from: 0, to: 0}
      entry[end.end] = offsets[index]!
      result.set(end.key, entry)
    })
  }
  return result
}

/**
 * A bracket: a key between two cards of one column (two namespaces' tables, each ranked by its own keys), which loops out
 * right of them. Its upright runs in the gap right of the column among the S's that cross it, so it takes a track there
 * as they do: it is drawn as one of them, from the gap's far side at its dependent row to its principal row
 * (`bracketRun`), and its upright stands where that S's would (`bracketX`). A self link isn't one: it keeps its loop.
 */
export const isBracket = (link: Pick<SchemaLink, 'dependent' | 'principal'>, sides: Sides, mode: SchemaLayoutMode) =>
  mode === 'columns' && link.dependent !== link.principal && sides[0] === sides[1]

/** The S a bracket's upright shares its gap's tracks as, from its dependent port `start` to its principal port `end`. */
export function bracketRun(start: SchemaPoint, end: SchemaPoint) {
  return {start: {x: start.x + schemaMetrics.rankGap, y: start.y}, end, axis: {x: -1, y: 0}}
}

/** Where a bracket's upright stands, on `track` (`linkTracks`): where its S's run would. */
export function bracketX(start: SchemaPoint, end: SchemaPoint, track: number): number {
  const run = bracketRun(start, end)
  const turn = sTurn(run.start, run.end, run.axis, {lead: true, radius: linkRadius, track})
  return turn ? run.start.x - turn.middle : start.x + selfLoop
}

/** A link drawn between ranks: its anchors and interior waypoints in `points`, travelling along `axis`. */
interface RankedLink {
  key: string
  points: readonly SchemaPoint[]
  axis: SchemaPoint
}

/** Each link's S's, one for each gap it crosses, in order from the dependent, with the track each takes (`routeTracks`). */
function trackedRuns(links: readonly RankedLink[]) {
  const runs = links.flatMap(({key, points, axis}) =>
    Array.from({length: points.length / 2}, (_, index) => ({
      key,
      index,
      start: points[2 * index]!,
      end: points[2 * index + 1]!,
      axis,
      lead: 2 * index + 2 === points.length,
    })),
  )
  const tracks = routeTracks(runs)
  return runs.map((run, index) => ({...run, track: tracks[index]!}))
}

/**
 * Tracks for links drawn together between ranks (anchors and interior
 * waypoints in `points`, travelling along `axis`): links whose S's cross the
 * same gap at the same place take separate tracks there (see the kit's
 * `routeTracks`). One track per S, in order from the dependent.
 */
export function linkTracks(links: readonly RankedLink[]): Map<string, number[]> {
  const result = new Map(links.map(link => [link.key, Array.from({length: link.points.length / 2}, () => 0)]))
  for (const run of trackedRuns(links)) result.get(run.key)![run.index] = run.track
  return result
}

/**
 * How much wider each gap between ranks grows for every S that crosses it to keep its track (`linkTracks`), by the x of
 * the gap's left edge. An S turns only so far from either end of its gap (the kit's `sTurn` keeps room for both turns),
 * so in a gap that many S's cross, the outermost tracks would be drawn on their neighbours' course, a change's line
 * hidden under an unchanged one. Widening a gap moves every S's middle across it, and their tracks' centre, half as far,
 * so a gap grows by twice the most an S's middle falls short of its track (`trackGrowthPerLack`), up to `rankGapGrowth`.
 */
export function gapGrowth(links: readonly SchemaLink[], layout: SchemaLayout): Map<number, number> {
  const growth = new Map<number, number>()
  if (layout.mode !== 'columns') return growth
  for (const run of trackedRuns(rankedLinks(portedLinks(links, layout), layout.mode))) {
    const options = {lead: run.lead, radius: linkRadius}
    const free = sTurn(run.start, run.end, run.axis, options)
    const drawn = sTurn(run.start, run.end, run.axis, {...options, track: run.track})
    if (!free || !drawn) continue
    const lacking = Math.abs((free.band[0] + free.band[1]) / 2 + run.track - drawn.middle)
    if (lacking <= trackSlack) continue
    const edge = Math.round(Math.min(run.start.x, run.end.x))
    growth.set(edge, Math.min(rankGapGrowth, Math.max(growth.get(edge) ?? 0, Math.ceil(trackGrowthPerLack * lacking))))
  }
  return growth
}

/** `layout` with each gap `growth` names (by its left edge, `gapGrowth`) wider: every card and waypoint right of it moves right. */
export function widenGaps(layout: SchemaLayout, growth: ReadonlyMap<number, number>): SchemaLayout {
  if (!growth.size) return layout
  const shift = (x: number) => [...growth].reduce((sum, [edge, extra]) => (x > edge + pointEpsilon ? sum + extra : sum), 0)
  const tables = new Map([...layout.tables].map(([id, box]) => [id, {...box, x: box.x + shift(box.x)}]))
  const routes = new Map([...layout.routes].map(([key, points]) => [key, points.map(point => ({...point, x: point.x + shift(point.x)}))]))
  return {...layout, tables, routes, width: Math.max(0, ...[...tables.values()].map(box => box.x + box.width))}
}

/** Extra width a self-link's loop takes to the right of its card, in columns. */
export const selfLoopRoom = selfLoop + selfLoopClearance

/** Extra width right of the cards a schema's loops take in columns: a bracket's, in the last column, up to a gap's. */
export function loopRoom(selfLinks: boolean, grouped: boolean): number {
  if (grouped) return schemaMetrics.rankGap
  if (selfLinks) return selfLoopRoom
  return 0
}

/*
 * Each stage's own drawing of each link, from its own layout: the sides it
 * leaves and enters, the waypoints where it crosses ranks between, and each
 * S's track in the gap it shares with other links. A frame between two
 * stages that draw a link the same way moves those together with the
 * cards. A link on the same sides whose waypoints differ (a card moved, so
 * it crosses other ranks) morphs between the two (see `link-morph.ts`)
 * when every frame of the morph stays clear of the cards; otherwise (another
 * side, or a morph that would cross a card) it fades out on the old drawing
 * and in on the new one, so no frame blends two drawings into one that is
 * valid in neither.
 */
type Sides = FrameLink['sides']
export interface LinkShape {
  mode: SchemaLayoutMode
  sides: Sides
  route: SchemaPoint[]
  tracks: number[]
  /** Each end's offset from its row's anchor (see `linkPortOffsets`). */
  ports: {from: number; to: number}
  /** Where it leaves its dependent and meets its principal in this stage, ports included. */
  start: SchemaPoint
  end: SchemaPoint
  signature: string
}
/**
 * Which sides of its two cards a link leaves and enters: in a stack, both left, into the gutter; a self link, both
 * right, looping out; else the sides that face each other.
 */
function sidesOf(source: SchemaBox, target: SchemaBox, self: boolean, layoutMode: SchemaLayoutMode): Sides {
  if (layoutMode === 'stack') return ['left', 'left']
  // A key between two cards of one column (two namespaces' tables, each ranked by its own keys) loops out as a self link does.
  if (self || Math.abs(source.x - target.x) < 1) return ['right', 'right']
  if (target.x + target.width / 2 <= source.x + source.width / 2) return ['left', 'right']
  return ['right', 'left']
}
export const sideX = (box: SchemaBox, side: 'left' | 'right') => (side === 'left' ? box.x : box.x + box.width)

/** One stage's links as drawn from its own layout: sides, anchors, start and route. */
function drawnLinks(links: readonly SchemaLink[], layout: SchemaLayout) {
  const anchor = (box: SchemaBox, table: string, column: string | undefined) =>
    anchorY(box, column === undefined ? undefined : layout.offsets.get(column), layout.headers.get(table) ?? schemaMetrics.header)
  return links.flatMap(link => {
    const source = layout.tables.get(link.dependent),
      target = layout.tables.get(link.principal)
    if (!source || !target) return []
    const self = link.dependent === link.principal
    const sides = sidesOf(source, target, self, layout.mode)
    const fromY = anchor(source, link.dependent, link.dependentColumn)
    const toY = anchor(target, link.principal, link.principalColumn)
    const start = {x: sideX(source, sides[0]), y: fromY}
    const route =
      (self || sides[0] === sides[1]) && layout.mode === 'columns'
        ? [
            {x: start.x + selfLoop, y: fromY},
            {x: start.x + selfLoop, y: toY},
          ]
        : (layout.routes.get(link.key) ?? [])
    return [{link, source, target, self, sides, fromY, toY, start, route}]
  })
}

/** One stage's links as drawn from its own layout, each end moved to its port: links meeting one row on one side spread over it. */
function portedLinks(links: readonly SchemaLink[], layout: SchemaLayout) {
  // Room about a row's anchor within the row (a header's within the header).
  const room = (box: SchemaBox, table: string, column: string | undefined, y: number) =>
    2 * (y - (column === undefined ? box.y : box.y + (layout.offsets.get(column) ?? 0)))
  const drawn = drawnLinks(links, layout)
  // Links meeting one row on one side spread over it, in the order they come from.
  const ports = linkPortOffsets(
    drawn.flatMap(({link, source, target, sides, fromY, toY, route}) => [
      {
        key: link.key,
        end: 'from' as const,
        group: `${link.dependent}\u0000${link.dependentColumn ?? ''}\u0000${sides[0]}`,
        approach: route[0]?.y ?? toY,
        room: room(source, link.dependent, link.dependentColumn, fromY),
      },
      {
        key: link.key,
        end: 'to' as const,
        group: `${link.principal}\u0000${link.principalColumn ?? ''}\u0000${sides[1]}`,
        approach: route.at(-1)?.y ?? fromY,
        room: room(target, link.principal, link.principalColumn, toY),
      },
    ]),
  )
  return drawn.map(drawing => {
    const offsets = ports.get(drawing.link.key) ?? {from: 0, to: 0}
    return {
      ...drawing,
      offsets,
      from: {x: drawing.start.x, y: drawing.start.y + offsets.from},
      to: {x: sideX(drawing.target, drawing.sides[1]), y: drawing.toY + offsets.to},
    }
  })
}

/** The links a stage draws between ranks, as `linkTracks` takes them: in columns, every link but a self link's loop, a bracket as its S (`bracketRun`). */
function rankedLinks(ported: ReturnType<typeof portedLinks>, mode: SchemaLayoutMode): RankedLink[] {
  if (mode !== 'columns') return []
  return ported
    .filter(({self}) => !self)
    .map(({link, sides, route, from, to}) => {
      if (isBracket(link, sides, mode)) {
        const run = bracketRun(from, to)
        return {key: link.key, points: [run.start, run.end], axis: run.axis}
      }
      return {key: link.key, points: [from, ...route, to], axis: {x: sides[0] === 'left' ? -1 : 1, y: 0}}
    })
}

/** Every link's drawing in each stage (undefined where a stage doesn't draw it). */
export function stageLinkShapes(models: readonly SchemaModel[], layouts: readonly SchemaLayout[], showLinks: boolean) {
  const shapes = new Map<string, (LinkShape | undefined)[]>()
  for (const [stage, layout] of layouts.entries()) {
    const ported = portedLinks(showLinks ? models[stage]!.links : [], layout)
    for (const {link, sides, route, offsets, from, to} of ported) {
      const list = shapes.get(link.key) ?? Array.from({length: layouts.length}, () => undefined)
      list[stage] = {
        mode: layout.mode,
        sides,
        route,
        tracks: [],
        ports: offsets,
        start: from,
        end: to,
        signature: `${layout.mode}:${sides.join('/')}:${route.map(point => Math.round(point.x)).join(',')}`,
      }
      shapes.set(link.key, list)
    }
    for (const [key, tracks] of linkTracks(rankedLinks(ported, layout.mode))) shapes.get(key)![stage]!.tracks = tracks
  }
  return shapes
}
