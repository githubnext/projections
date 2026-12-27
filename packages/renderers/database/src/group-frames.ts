// Namespace groups in a frame (`groups.ts` lays them out): each box between its stages' places, as present as its cards,
// reaching round each card it holds as the frame draws it.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'
import type {SchemaBox, SchemaLayout, SchemaModel} from './schema.js'
import type {FrameGroup, SchemaFrame} from './frame.js'
import type {MorphPhase} from './morph.js'
import {lerp, lerpBox} from './fading.js'
import {groupMetrics, groupReach} from './constants.js'
import {cardsMoved, footroom, headroom, movesNamespace, namespaceOf} from './groups.js'
import {showsAfter} from '@githubnext/projections-renderer-sdk/crossover'

/** A card drawn in a frame: its box and how present it is. */
interface DrawnCard {
  box: SchemaBox
  opacity: number
}

/**
 * `box` reaching round each of its namespace's drawn cards as it shows: all the way once a card is `groupReach` present,
 * so a card fading in or out is never visible outside its box, and the box's edge moves as smoothly as the card fades.
 */
export function encloseMembers(box: SchemaBox, group: string, members: readonly DrawnCard[]): SchemaBox {
  let [left, top, right, bottom] = [box.x, box.y, box.x + box.width, box.y + box.height]
  const {pad} = groupMetrics
  for (const card of members) {
    const reach = Math.min(1, card.opacity / groupReach)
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
 * The namespaces between two stages' layouts, each between its boxes as its cards move (`cardsMoved`), or at its box in
 * the stage that has one. A box is as present as its namespace's cards in each stage, blended as the stage moves, so it
 * arrives and leaves with them. A card that changes namespace is its source's until the crossover and its destination's
 * after: it fades out of one box and into the other (`frameTables`), so neither box ever reaches across to it. Each box
 * reaches round each of its namespace's cards (`encloseMembers`).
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
  const moved = cardsMoved(before, after, mix)
  // A card that changes namespace is drawn in its source's until the crossover, and in its destination's after.
  const drawnIn = (card: string) => namespaceIn(showsAfter(mix) ? after : before, card)
  // The namespace a card is in at this frame, in `model`'s stage: one that changes namespace, the one it's drawn in.
  const namespaceAt = (model: SchemaModel | undefined, card: string) =>
    movesNamespace(before, after, card) ? drawnIn(card) : model?.namespaces.get(card)
  const presence = (model: SchemaModel | undefined, name: string) =>
    Math.max(0, ...tables.filter(table => namespaceAt(model, table.change.id) === name).map(table => table.opacity))
  return [...new Set([...a.keys(), ...b.keys()])].toSorted(compareIds).flatMap(name => {
    const was = a.get(name),
      now = b.get(name)
    const between = was && now ? lerpBox(was, now, moved) : (was ?? now)
    const opacity = lerp(a.has(name) ? presence(before, name) : 0, b.has(name) ? presence(after, name) : 0, mix)
    if (!between || opacity <= 0) return []
    // The namespace's cards: one the stages agree is its, or that only one of them draws, and one that changes namespace
    // while it is drawn in this one.
    const members = tables.filter(table => {
      const id = table.change.id
      if (movesNamespace(before, after, id)) return drawnIn(id) === name
      return (namespaceIn(before, id) ?? namespaceIn(after, id)) === name
    })
    return [{name, box: encloseMembers(between, name, members), opacity}]
  })
}

/**
 * The namespaces of a view change's frame (`morphSchemaFrame`), in its phases (`morphPhase`): a box only the old frame
 * draws fades out where it is before anything moves, a box both draw moves between their places with its cards, and a
 * box only the new frame draws fades in where it goes once they have moved, so no box is drawn where another box or a
 * card passes. Each reaches round its cards as the frame draws them (`encloseMembers`), so a card the change reveals or
 * hides is never visible outside its box.
 */
export function morphGroups(
  from: readonly FrameGroup[] | undefined,
  to: readonly FrameGroup[] | undefined,
  phase: MorphPhase,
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
    if (!old) return {...group, opacity: group.opacity * phase.arrive}
    return {...group, box: lerpBox(old.box, group.box, phase.move), opacity: lerp(old.opacity, group.opacity, phase.move)}
  }
  const leaving = (from ?? []).filter(group => !names.has(group.name))
  return [...(to ?? []).map(moved), ...leaving.map(group => ({...group, opacity: group.opacity * phase.leave}))]
    .filter(group => group.opacity > 0)
    .map(enclosed)
}
