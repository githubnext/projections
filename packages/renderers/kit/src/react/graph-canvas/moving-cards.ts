// Which cards a view change carries elsewhere, drawn over the rest (decision 0114), and which travel with a fold.
import type {GraphFrame} from '../../graph-transition.js'
import {movingCards} from '../../graph-canvas/view-change.js'

/**
 * The cards a move from `from` to `to` draws over the rest, bottom first (decision 0114): those it carries elsewhere
 * (`movingCards`), under those a move it replaces drew on top (`under`) and both views still draw, which stay on top in
 * their order, so a move laid out again partway never changes which card is drawn over which.
 */
export function raisedCards(from: GraphFrame, to: GraphFrame, under: readonly string[]): readonly string[] {
  const drawn = new Set(from.nodes.map(node => node.id).filter(id => to.nodes.some(node => node.id === id)))
  const kept = under.filter(id => drawn.has(id))
  const still = new Set(kept)
  return [...[...movingCards(from, to)].filter(id => !still.has(id)), ...kept]
}

/**
 * The cards a move from `from` to `to` opens out of a fold's card or folds into one (`folds`, see `morphFrames`):
 * drawn by one view only, they travel to or from the fold's place.
 */
export function foldTravelers(from: GraphFrame, to: GraphFrame, folds: ReadonlyMap<string, string>): ReadonlySet<string> {
  const before = new Set(from.nodes.map(node => node.id)),
    after = new Set(to.nodes.map(node => node.id))
  const travels = (id: string, side: ReadonlySet<string>, other: ReadonlySet<string>) => {
    const fold = folds.get(id)
    return !other.has(id) && fold !== undefined && side.has(fold)
  }
  return new Set([...[...after].filter(id => travels(id, before, before)), ...[...before].filter(id => travels(id, after, after))])
}
