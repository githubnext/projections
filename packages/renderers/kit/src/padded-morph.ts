/*
 * Two drawings of one route matched piece by piece, where one has pieces the other lacks: those grow out of an end of
 * the route (or shrink back into it) as it morphs, so every frame draws the whole route and either end of the move
 * draws exactly its own drawing. What a piece is depends on the drawing: a run between two turns, or a crossing of a
 * rank between two columns of cards.
 */
import type {Point} from './edge-arrows.js'

/** One drawing's piece in a morph: its own, or one only the other drawing has, at the route's start or its end. */
export type MorphSlot<T> = T | 'head' | 'tail'

/** A drawing's pieces with `head` slots before them and `tail` slots after, for the pieces only the other drawing has. */
export function padSlots<T>(items: readonly T[], head: number, tail: number): MorphSlot<T>[] {
  return [...Array.from({length: head}, () => 'head' as const), ...items, ...Array.from({length: tail}, () => 'tail' as const)]
}

/** Whether a slot holds an end's placeholder rather than a piece of the drawing's own. */
export const isGrown = <T>(slot: MorphSlot<T>): slot is 'head' | 'tail' => slot === 'head' || slot === 'tail'

/** A point `mix` of the way from `a` to `b`. */
export const lerpPoint = (a: Point, b: Point, mix: number): Point => ({x: a.x + (b.x - a.x) * mix, y: a.y + (b.y - a.y) * mix})

/**
 * Where a point of a piece only one drawing has is drawn while that piece grows out of an end: its offset from the end
 * in that drawing (`then`) kept from where the end is now (`now`), scaled by how far out it has grown on each axis
 * (`share`, 0 collapsed onto the end and 1 full size). Every point of a grown piece scales alike, so a run along an
 * axis stays along it.
 */
export function grownPoint(point: Point, then: Point, now: Point, share: Point): Point {
  return {x: now.x + (point.x - then.x) * share.x, y: now.y + (point.y - then.y) * share.y}
}
