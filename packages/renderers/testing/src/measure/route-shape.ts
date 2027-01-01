// The shape of each routed link, read from its path data: straight runs across or along the page joined by quarter turns.
import type {RouteShape} from '../types.js'
import {routeShapeLimits} from './route-craft/constants.js'
import {distance, pathCubics} from './route-shape/path.js'
import {briefAt, unseenJogAt, type Brief} from './route-shape/jogs.js'
import {mergeArcs, sameWay, squareToPage, stretchOf, type Stretch} from './route-shape/stretches.js'
export {pathCubics} from './route-shape/path.js'

/**
 * How a route's path data breaks the kit's shape: every straight run across or along the page (horizontal or
 * vertical), every turn a quarter circle of `routeShapeLimits.standardRadius`, and a smaller turn only where it uses up
 * a short leg: it meets another turn directly (or a brief S, or an unseen jog), the route's start, or the straight
 * lead-in into its arrowhead (at most `routeShapeLimits.leadIn`). A join where the route changes direction (the
 * tangents either side of it differ) is a kink. The exceptions are a brief S (`briefAt`): a sideways shift of less than
 * two standard turns drawn as two matching bends and a short slant, reaching no further along than two standard turns
 * (one that reaches further, or slants longer, is a swoop); and a jog too small for path data to draw (`unseenJogAt`).
 * The brief S is a deliberate, named exception (see the kit graphs guide's edge routing), not a defect to tighten into two
 * quarter turns. Undefined when it breaks nothing, or its data isn't read (see `pathCubics`).
 */
export function routeShapeOf(id: string, d: string): RouteShape | undefined {
  const cubics = pathCubics(d)
  if (!cubics) return undefined
  const parts = mergeArcs(cubics.flatMap(cubic => stretchOf(cubic) ?? []))
  const report: RouteShape = {id}
  const diagonal: number[] = [],
    curves: {degrees: number; radius: number}[] = [],
    radii: number[] = [],
    swoops: {shift: number; extent: number; slant: number}[] = []
  // The brief S's and unseen jogs, by their first piece: their last, and how a brief one swoops.
  const jogs = new Map<number, {last: number; swoop?: Brief['swoop']; unseen: boolean}>()
  for (let index = 0; index < parts.length; index++) {
    const brief = briefAt(parts, index)
    const last = brief?.last ?? unseenJogAt(parts, index)
    if (last === undefined) continue
    jogs.set(index, {last, unseen: !brief, ...(brief?.swoop ? {swoop: brief.swoop} : {})})
    index = last
  }
  const jogging = new Set([...jogs].flatMap(([first, {last}]) => parts.slice(first, last + 1).map((_, offset) => first + offset)))
  // The joins (by the index of the piece before them) at and in an unseen jog, which aren't read for kinks.
  const unseen = new Set<number>()
  for (const [first, jog] of jogs) for (let join = Math.max(first - 1, 0); jog.unseen && join <= jog.last; join++) unseen.add(join)
  const round = (value: number) => Math.round(value * routeShapeLimits.precision) / routeShapeLimits.precision
  const {standardRadius, radius: leeway, leadIn} = routeShapeLimits
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index]
    if (!part) continue
    const jog = jogs.get(index)
    if (jog) {
      if (jog.swoop) swoops.push(jog.swoop)
      index = jog.last
      continue
    }
    if (part.kind === 'straight') {
      if (!squareToPage(part.from, part.to)) diagonal.push(round(part.length))
      continue
    }
    if (!part.quarter) {
      curves.push({degrees: round(part.degrees), radius: round(part.radius)})
      continue
    }
    if (part.radius > standardRadius + leeway) radii.push(round(part.radius))
    if (part.radius >= standardRadius - leeway) continue
    const bends = (at: number) => parts[at]?.kind === 'turn' || jogging.has(at)
    const meetsTurn = bends(beside(parts, index, -1)) || bends(beside(parts, index, 1))
    const after = parts[index + 1]
    const meetsLead = after?.kind === 'straight' && index + 2 === parts.length && after.length <= leadIn + leeway
    if (!meetsTurn && index > 0 && index + 1 < parts.length && !meetsLead) radii.push(round(part.radius))
  }
  // A corner drawn without a turn, or a turn entered or left across its tangent.
  const kinks = parts.filter((part, index) => {
    const next = parts[index + 1]
    return next && !unseen.has(index) && distance(part.to, next.from) <= routeShapeLimits.tolerance && !sameWay(part, next)
  }).length
  if (diagonal.length) report.diagonal = diagonal
  if (curves.length) report.curves = curves
  if (radii.length) report.radii = radii
  if (swoops.length) report.swoops = swoops
  if (kinks) report.kinks = kinks
  return Object.keys(report).length > 1 ? report : undefined
}

/**
 * The index of the piece `step` along from `index` (-1 the one before, 1 the one after), past straight pieces too short
 * to see (`routeShapeLimits.unseen`): two bends a sliver apart meet.
 */
function beside(parts: readonly Stretch[], index: number, step: number): number {
  let at = index + step
  const sliver = (part: Stretch | undefined) => part?.kind === 'straight' && part.length < routeShapeLimits.unseen
  while (sliver(parts[at])) at += step
  return at
}
