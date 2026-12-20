// Cards in a boundary graph's layers brought to one top (left, left to right) after ELK has placed and routed them.
import type {ElkNode} from 'elkjs/lib/elk-api.js'
import type {Point} from '../edge-arrows.js'
import {pixelTolerance} from '../constants.js'

/**
 * Brings the cards side by side in each layer of an ELK layout with boundaries to the layer's top (its left, left to
 * right), in place. ELK aligns a hierarchical layout's layers only by their middles at best, so cards of different
 * heights in one row sit at different levels; asking it for `elk.alignment` there reshapes the whole layout instead.
 * Cards share a layer when they are in the same container and their spans along the flow overlap. Each moves only
 * towards the layer's start, within the layer, so it stays clear of the routes between layers, and the ends of its
 * routes move with it: a last leg along the flow just gets longer, and one across it moves with its bend. A layer whose
 * cards would overlap one another or anything else in their container once moved keeps ELK's placement.
 */
export function alignRowTops(result: ElkNode, cards: ReadonlySet<string>, direction: 'DOWN' | 'RIGHT'): void {
  const along = direction === 'DOWN' ? 'y' : 'x'
  const length = direction === 'DOWN' ? 'height' : 'width'
  const across = along === 'y' ? 'x' : 'y'
  const breadth = length === 'height' ? 'width' : 'height'
  const start = (node: ElkNode) => node[along] ?? 0
  const moved = new Map<string, number>()
  const owner = new Map<string, string>()
  const visit = (node: ElkNode) => {
    const placed = (node.children ?? []).filter(child => cards.has(child.id)).toSorted((a, b) => start(a) - start(b))
    let layer: ElkNode[] = []
    let end = -Infinity
    const settle = () => {
      const top = Math.min(...layer.map(start))
      const shifts = new Map(layer.filter(card => start(card) - top > pixelTolerance).map(card => [card, start(card) - top]))
      const span = (child: ElkNode, axis: 'x' | 'y', size: 'width' | 'height') => {
        const from = (child[axis] ?? 0) - (axis === along ? (shifts.get(child) ?? 0) : 0)
        return [from, from + (child[size] ?? 0)] as const
      }
      const apart = (a: readonly [number, number], b: readonly [number, number]) =>
        Math.min(a[1], b[1]) - Math.max(a[0], b[0]) <= pixelTolerance
      const collides = (a: ElkNode, b: ElkNode) =>
        !apart(span(a, along, length), span(b, along, length)) && !apart(span(a, across, breadth), span(b, across, breadth))
      const siblings = node.children ?? []
      if ([...shifts.keys()].some(card => siblings.some(other => other !== card && collides(card, other)))) return
      for (const [card, shift] of shifts) moved.set(card.id, shift)
    }
    for (const card of placed) {
      if (layer.length && start(card) >= end - pixelTolerance) {
        settle()
        layer = []
        end = -Infinity
      }
      layer.push(card)
      end = Math.max(end, start(card) + (card[length] ?? 0))
    }
    if (layer.length) settle()
    for (const child of node.children ?? []) {
      for (const port of child.ports ?? []) owner.set(port.id, child.id)
      const shift = moved.get(child.id)
      if (shift !== undefined) child[along] = start(child) - shift
      visit(child)
    }
  }
  visit(result)
  if (!moved.size) return
  const shiftOf = (id: string | undefined) => moved.get(owner.get(id ?? '') ?? id ?? '')
  const shiftEnd = (end: Point, bend: Point | undefined, shift: number) => {
    // A last leg across the flow moves whole, with its bend; one along it just reaches the card where it now is.
    if (bend && Math.abs(end[along] - bend[along]) < pixelTolerance && Math.abs(end[across] - bend[across]) >= pixelTolerance) {
      bend[along] -= shift
    }
    end[along] -= shift
  }
  for (const edge of result.edges ?? []) {
    const from = shiftOf(edge.sources[0]),
      to = shiftOf(edge.targets[0])
    if (from === undefined && to === undefined) continue
    const sections = edge.sections ?? []
    const first = sections[0],
      last = sections.at(-1)
    if (first && from !== undefined) shiftEnd(first.startPoint, first.bendPoints?.[0], from)
    if (last && to !== undefined) shiftEnd(last.endPoint, last.bendPoints?.at(-1), to)
  }
}
