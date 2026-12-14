// Where an SVG stroke paints its dashes along its outline, so two strokes' dashes can be compared (`dashUnderlays`).
import {outlineCoincidence} from '../constants.js'
import {dashCycle} from './dashes.js'
import {px} from './paint.js'

/** A stroke's dashes on the page: its shortest repeating cycle of dash and gap lengths, and where along it its outline starts. */
export interface PaintedDashes {
  /** Dash, gap, dash, gap… in CSS px. */
  cycle: number[]
  /** How far into the cycle the outline starts, in CSS px, from 0 up to the cycle's length. */
  phase: number
}

const near = (a: number, b: number) => Math.abs(a - b) <= outlineCoincidence

/** A cycle with a repeat halved away while its halves are the same, each whole dash-and-gap pairs (`5 3 5 3` is `5 3`). */
function shortest(cycle: number[]): number[] {
  const half = cycle.length / 2
  if (!half || half % 2) return cycle
  const first = cycle.slice(0, half)
  return first.every((value, index) => near(value, cycle[index + half] ?? Number.NaN)) ? shortest(first) : cycle
}

/** Where a stroke paints its dashes, at `scale` CSS px to one unit of its pattern (`strokeScale`); undefined when solid. */
export function paintedDashes(element: SVGElement, style: CSSStyleDeclaration, scale: number): PaintedDashes | undefined {
  const cycle = shortest(dashCycle(style.strokeDasharray, element).map(value => value * scale))
  const total = cycle.reduce((sum, value) => sum + value, 0)
  if (total <= 0) return undefined
  const offset = px(style.strokeDashoffset) * scale
  return {cycle, phase: (((offset % total) + total) % total) % total}
}

/** Whether two strokes' dashes are the same on the page: one cycle, at one phase. */
export function sameCycle(a: PaintedDashes, b: PaintedDashes): boolean {
  const total = a.cycle.reduce((sum, value) => sum + value, 0)
  const apart = Math.abs(a.phase - b.phase)
  return (
    a.cycle.length === b.cycle.length &&
    a.cycle.every((value, index) => near(value, b.cycle[index] ?? Number.NaN)) &&
    (near(apart, 0) || near(apart, total))
  )
}
