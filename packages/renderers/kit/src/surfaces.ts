// The markers the kit's primitives draw for the renderer checks: what each draws (`data-projections-surface`), so the
// checks find every card, band, status cell, chip and route the kit draws, and report what a renderer draws without one.
import type {Point} from './edge-arrows.js'
import {sampleSpline, type Spline} from './splines.js'
import {crossedSampleSpacing} from './constants.js'

/**
 * What a kit primitive draws, as its `data-projections-surface` marker: a `card` (an entity's card), a `group` (a
 * group's panel or a graph's boundary), a `band` (a header or status footer across a card or group, a notice across a
 * view, or a fold of unchanged items), a `status` cell (a row's change status), a `chip`, a `table` (a `DataTable`'s rows and cells), or a `route` (a
 * relationship's line and its arrowhead). The renderer checks read
 * these; the `unchecked-surfaces` check reports edges, bands and status a renderer draws outside them.
 */
export type SurfaceKind = 'card' | 'group' | 'band' | 'status' | 'chip' | 'table' | 'route'

/** The attribute a kit primitive's outermost element carries, naming what it draws (`SurfaceKind`). */
export const surfaceAttribute = 'data-projections-surface'

/** The attributes that mark an element as a kit primitive's `kind` of surface. */
export function surfaceMark(kind: SurfaceKind): {'data-projections-surface': SurfaceKind} {
  return {'data-projections-surface': kind}
}

/**
 * The attribute of the element holding a renderer's reviewed exceptions to the `unchecked-surfaces` check, as JSON: CSS
 * selectors, each with the reason what it matches is drawn outside the kit's primitives (`MountOptions.uncheckedSurfaces`).
 */
export const uncheckedSurfacesAttribute = 'data-projections-unchecked-surfaces'

/**
 * A route's marker for the `link-routes` check: `around` the cards, or `crossing` those it passes through, named in
 * `data-projections-route-crosses` (see `crossedCards`). The kit's graph canvas marks every relationship it draws; a
 * renderer that routes its own links spreads it onto each link's element, with `surfaceMark('route')` on copies drawn
 * again over the others. With `shape: 'square'`, the route declares it is drawn as the kit draws routes
 * (`orthogonalSpline`): `link-shape` then fails, rather than advises, on any part of it that isn't, at rest or moving.
 */
export function routeMark(crosses: readonly string[], options: {shape?: 'square'} = {}): Record<string, string> {
  const shape = options.shape ? {'data-projections-route-shape': options.shape} : {}
  return crosses.length
    ? {'data-projections-route': 'crossing', 'data-projections-route-crosses': crosses.join(' '), ...shape}
    : {'data-projections-route': 'around', ...shape}
}

/** How far inside a card's edge, in layout units, a route may run before it counts as crossing it: a face it ends on. */
const crossingMargin = 2

/** A card a route may cross: its ID and its centre and size, in layout units. */
export interface RouteObstacle extends Point {
  /** The card's ID, as `crossedCards` names it and `ends` leaves it out. */
  id: string
  /** The card's width, in layout units. */
  width: number
  /** The card's height, in layout units. */
  height: number
}

/**
 * The cards a route passes through, other than those it leaves and reaches (`ends`): those any of its samples falls
 * inside, more than `crossingMargin` within their edges. Only cards its own bounds overlap are tested.
 */
export function crossedCards(route: Spline, cards: Iterable<RouteObstacle>, ends: readonly string[]): string[] {
  if (route.length < 2) return []
  // A corner a route only clips may fall between two samples.
  const samples = sampleSpline(route, crossedSampleSpacing)
  let [left, right, top, bottom] = [Infinity, -Infinity, Infinity, -Infinity]
  for (const {x, y} of samples) {
    left = Math.min(left, x)
    right = Math.max(right, x)
    top = Math.min(top, y)
    bottom = Math.max(bottom, y)
  }
  const crossed: string[] = []
  for (const card of cards) {
    if (ends.includes(card.id)) continue
    const halfWidth = card.width / 2 - crossingMargin,
      halfHeight = card.height / 2 - crossingMargin
    if (halfWidth <= 0 || halfHeight <= 0) continue
    if (card.x + halfWidth < left || card.x - halfWidth > right || card.y + halfHeight < top || card.y - halfHeight > bottom) continue
    if (samples.some(({x, y}) => Math.abs(x - card.x) < halfWidth && Math.abs(y - card.y) < halfHeight)) crossed.push(card.id)
  }
  return crossed
}
