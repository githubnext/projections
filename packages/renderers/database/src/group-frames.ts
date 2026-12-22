// Namespace groups in a frame (`groups.ts` lays them out): each box between its stages' places, as present as its cards,
// reaching round each card it holds as the frame draws it.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import type {SchemaBox, SchemaLayout, SchemaModel} from './schema.js'
import type {FrameGroup, SchemaFrame} from './frame.js'
import {lerp, lerpBox} from './fading.js'
import {groupMetrics, groupReach, handOver} from './constants.js'
import type {TextSizer} from './text.js'
import {footroom, headingWidth, headroom, namespaceOf} from './groups.js'

/** A namespace's box round `boxes`, its cards as a layout places them (`withGroups`): their padding, its heading's width. */
function boxAround(boxes: readonly SchemaBox[], group: string, sizer: TextSizer): SchemaBox {
  const {pad} = groupMetrics
  const left = Math.min(...boxes.map(box => box.x)) - pad
  const right = Math.max(...boxes.map(box => box.x + box.width)) + pad
  const top = Math.min(...boxes.map(box => box.y)) - headroom(group)
  const bottom = Math.max(...boxes.map(box => box.y + box.height)) + footroom(group)
  return {x: left, y: top, width: Math.max(right - left, headingWidth(sizer, group)), height: bottom - top}
}

/** A card drawn in a frame: its box and how present it is; `reach`, how far round it its box reaches, when not by that. */
interface DrawnCard {
  box: SchemaBox
  opacity: number
  reach?: number
}

/**
 * `box` reaching round each of its namespace's drawn cards as it shows: all the way once a card is `groupReach` present,
 * so a card fading in or out is never visible outside its box, and the box's edge moves as smoothly as the card fades.
 */
export function encloseMembers(box: SchemaBox, group: string, members: readonly DrawnCard[]): SchemaBox {
  let [left, top, right, bottom] = [box.x, box.y, box.x + box.width, box.y + box.height]
  const {pad} = groupMetrics
  for (const card of members) {
    const reach = card.reach ?? Math.min(1, card.opacity / groupReach)
    if (reach <= 0) continue
    left = Math.min(left, lerp(left, card.box.x - pad, reach))
    right = Math.max(right, lerp(right, card.box.x + card.box.width + pad, reach))
    top = Math.min(top, lerp(top, card.box.y - headroom(group), reach))
    bottom = Math.max(bottom, lerp(bottom, card.box.y + card.box.height + footroom(group), reach))
  }
  return {x: left, y: top, width: right - left, height: bottom - top}
}

/** A card's namespace in a stage ('' for none), or undefined when the stage doesn't draw it. */
const namespaceIn = (model: SchemaModel | undefined, card: string) =>
  model?.tables.includes(card) ? (model.namespaces.get(card) ?? '') : undefined

/**
 * The namespaces between two stages' layouts, each between its boxes, or at its box in the stage that has one. A box is
 * as present as its namespace's cards in each stage, blended as the stage moves, so it arrives and leaves with them,
 * even with a card that keeps its ID and moves to another namespace (its box in one stage, the other's in the next).
 * It reaches round each of its namespace's cards (`encloseMembers`).
 */
export function frameGroups(
  layouts: readonly SchemaLayout[],
  models: readonly SchemaModel[],
  {from, to, mix}: SchemaFrame['stage'],
  tables: readonly (DrawnCard & {change: {id: string}})[],
): FrameGroup[] {
  const a = layouts[from]?.groups ?? new Map<string, SchemaBox>(),
    b = layouts[to]?.groups ?? new Map<string, SchemaBox>()
  const [before, after] = [models[from], models[to]]
  const presence = (model: SchemaModel | undefined, name: string) =>
    Math.max(0, ...tables.filter(table => model?.namespaces.get(table.change.id) === name).map(table => table.opacity))
  // A namespace only one stage has stands, in the other, round its cards where that stage places them: it moves with
  // them, a table that keeps its ID and moves to (or from) a namespace of its own carried in it all the way.
  const standIn = (stage: number, model: SchemaModel | undefined, name: string) => {
    const layout = layouts[stage]
    const cards = tables.flatMap(table => {
      const box = model?.namespaces.get(table.change.id) === name ? layout?.tables.get(table.change.id) : undefined
      return box ? [box] : []
    })
    return layout && cards.length ? boxAround(cards, name, layout.sizer) : undefined
  }
  return [...new Set([...a.keys(), ...b.keys()])].toSorted(compareIds).flatMap(name => {
    const was = a.get(name) ?? standIn(from, after, name),
      now = b.get(name) ?? standIn(to, before, name)
    const between = was && now ? lerpBox(was, now, mix) : (was ?? now)
    const opacity = lerp(a.has(name) ? presence(before, name) : 0, b.has(name) ? presence(after, name) : 0, mix)
    if (!between || opacity <= 0) return []
    // The namespace's cards: one the stages agree is its, or that only one of them draws; and one that keeps its ID and
    // moves between two namespaces both stages have, its source's as it leaves and its destination's as it arrives.
    // Moving to or from a namespace of its own, it is that namespace's throughout, carried in its stand-in box.
    const members = tables.flatMap(table => {
      const [then, later] = [namespaceIn(before, table.change.id), namespaceIn(after, table.change.id)]
      if (then !== undefined && later !== undefined && then !== later) {
        const own = (group: string) => !a.has(group) || !b.has(group)
        if (own(then) || own(later)) return (own(then) ? then : later) === name ? [table] : []
        if (then === name) return [{...table, reach: Math.min(1, (1 - mix) / handOver)}]
        if (later === name) return [{...table, reach: Math.min(1, mix / handOver)}]
        return []
      }
      if ((then ?? later) === name) return [table]
      return []
    })
    return [{name, box: encloseMembers(between, name, members), opacity}]
  })
}

/**
 * The namespaces of a view change's frame (`morphSchemaFrame`): each moves between the two frames' boxes, or fades, and
 * reaches round each of its cards as the frame draws them (`encloseMembers`), so a card the change reveals or hides is
 * never visible outside its box.
 */
export function morphGroups(
  from: readonly FrameGroup[] | undefined,
  to: readonly FrameGroup[] | undefined,
  mix: number,
  tables: readonly (DrawnCard & {entity: Entity})[],
): FrameGroup[] {
  const before = new Map((from ?? []).map(group => [group.name, group]))
  const names = new Set((to ?? []).map(group => group.name))
  const enclosed = (group: FrameGroup) => ({
    ...group,
    box: encloseMembers(
      group.box,
      group.name,
      tables.filter(table => namespaceOf(table.entity) === group.name),
    ),
  })
  const moved = (group: FrameGroup) => {
    const old = before.get(group.name)
    if (!old) return {...group, opacity: group.opacity * mix}
    return {...group, box: lerpBox(old.box, group.box, mix), opacity: lerp(old.opacity, group.opacity, mix)}
  }
  const leaving = (from ?? []).filter(group => !names.has(group.name))
  return [...(to ?? []).map(moved), ...leaving.map(group => ({...group, opacity: group.opacity * (1 - mix)}))].map(enclosed)
}
