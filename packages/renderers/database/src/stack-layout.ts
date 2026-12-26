import {compareIds} from '@githubnext/projections-renderer-kit'
import type {TextSizer} from './text.js'
import {anchor, cardHeight, orderRanks, rowGeometry, type Geometry} from './geometry.js'
import {bandSpacing, headroom, type Bands} from './groups.js'
import {schemaMetrics, type SchemaBox, type SchemaLayout, type SchemaLink, type SchemaModel, type SchemaPoint} from './schema.js'

/**
 * What shares a lane in a stack's gutter (`laneAssignments`). `link`: each foreign key has a lane of its own. `target`:
 * the foreign keys to one row (a principal's column, or its header) share one, a trunk from the topmost to the
 * bottommost of them that each leaves on a branch of its own, into its own row, its own port and arrowhead at the
 * target (`linkPortOffsets`). A large schema's keys mostly reference a few hub tables' keys, so its lanes are its
 * targets, not its keys: a stack whose gutter one lane per key would make wider than its cards serves with target lanes
 * (`layoutPlan`). Lanes are in the gutter, left of every card, so no trunk ever crosses one.
 */
export type LaneSharing = 'link' | 'target'

/** Each card's top in a stack, in order: a namespace's cards together, room for its box's heading above them (`groups.ts`). */
function stacked(model: SchemaModel, geometry: Geometry, later: ReadonlyMap<string, number> | undefined, bands: Bands | undefined) {
  let order = orderRanks(model, later).flat()
  if (bands) order = order.toSorted((a, b) => bands.order.indexOf(bands.groupOf(a)) - bands.order.indexOf(bands.groupOf(b)))
  let y = 0
  let previous: string | undefined
  const placed: {table: string; y: number; height: number}[] = []
  for (const table of order) {
    const group = bands?.groupOf(table) ?? ''
    if (previous === undefined) y = headroom(group)
    else if (group !== previous) y += bandSpacing(previous, group) - schemaMetrics.tableGap
    const height = cardHeight(model, table, geometry)
    placed.push({table, y, height})
    y += height + schemaMetrics.tableGap
    previous = group
  }
  return {placed, bottom: y}
}

/** The lane each link's group takes under `sharing`: its key for `link`, its target row for `target`. */
function laneGroup(link: SchemaLink, sharing: LaneSharing): string {
  return sharing === 'link' ? link.key : `${link.principal}\u0000${link.principalColumn ?? ''}`
}

/**
 * Each link's lane in a stack's gutter, 0 nearest the cards: the links that share one (`LaneSharing`) span from the
 * topmost of their rows to the bottommost, and spans that overlap take different lanes, the shortest nearest the cards.
 */
export function laneAssignments(
  model: SchemaModel,
  cardWidth: number,
  sizer: TextSizer,
  later?: ReadonlyMap<string, number>,
  sharing: LaneSharing = 'link',
  bands?: Bands,
): Map<string, number> {
  const boxes = new Map<string, SchemaBox>()
  const geometry = rowGeometry(model, cardWidth, sizer)
  for (const {table, y, height} of stacked(model, geometry, later, bands).placed) boxes.set(table, {x: 0, y, width: 0, height})
  const groups = new Map<string, {key: string; top: number; bottom: number}>()
  for (const link of model.links) {
    const a = anchor(geometry, boxes.get(link.dependent)!, link.dependent, link.dependentColumn)
    const b = anchor(geometry, boxes.get(link.principal)!, link.principal, link.principalColumn)
    const key = laneGroup(link, sharing)
    const group = groups.get(key)
    groups.set(key, {key, top: Math.min(a, b, group?.top ?? Infinity), bottom: Math.max(a, b, group?.bottom ?? -Infinity)})
  }
  const spans = [...groups.values()].toSorted((a, b) => a.bottom - a.top - (b.bottom - b.top) || compareIds(a.key, b.key))
  const lanes: {top: number; bottom: number}[][] = []
  const result = new Map<string, number>()
  for (const span of spans) {
    let lane = lanes.findIndex(items => items.every(item => item.bottom < span.top || item.top > span.bottom))
    if (lane < 0) {
      lane = lanes.length
      lanes.push([])
    }
    lanes[lane]!.push(span)
    result.set(span.key, lane)
  }
  return new Map(model.links.map(link => [link.key, result.get(laneGroup(link, sharing)) ?? 0]))
}

export function stackLayout(
  model: SchemaModel,
  cardWidth: number,
  gutter: number,
  sizer: TextSizer,
  later?: ReadonlyMap<string, number>,
  sharing: LaneSharing = 'link',
  bands?: Bands,
): SchemaLayout {
  const tables = new Map<string, SchemaBox>()
  const rows = new Map<string, number>()
  const geometry = rowGeometry(model, cardWidth, sizer)
  const {placed, bottom: y} = stacked(model, geometry, later, bands)
  for (const {table, y: top, height} of placed) {
    tables.set(table, {x: gutter, y: top, width: cardWidth, height})
    model.columns.get(table)!.forEach((column, index) => {
      rows.set(column, index)
    })
  }
  const lanes = laneAssignments(model, cardWidth, sizer, later, sharing, bands)
  const routes = new Map<string, SchemaPoint[]>()
  for (const link of model.links) {
    const laneX = gutter - schemaMetrics.gutterPad - lanes.get(link.key)! * schemaMetrics.lane
    const from = anchor(geometry, tables.get(link.dependent)!, link.dependent, link.dependentColumn)
    const to = anchor(geometry, tables.get(link.principal)!, link.principal, link.principalColumn)
    routes.set(link.key, [
      {x: laneX, y: from},
      {x: laneX, y: to},
    ])
  }
  return {
    mode: 'stack',
    cardWidth,
    tables,
    rows,
    ...geometry,
    sizer,
    routes,
    width: gutter + cardWidth,
    height: Math.max(0, y - schemaMetrics.tableGap),
  }
}
