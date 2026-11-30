// Lines drawn along one another in different colors: the one painted under is hidden (probe call `lines`).
import type {HiddenLine} from '../types.js'
import {canvasContext, describe, effectiveOpacity} from './paint.js'

/** Colors further apart than this (in any 8-bit channel) tell two lines apart: a change hue and the neutral edge, say. */
const apart = 48
/** A shared stretch longer than this (CSS px) hides one: shorter is where two lines meet or cross. */
const longest = 12

/** A color as 8-bit RGB, composited with its alpha over nothing. */
function rgb(color: string): [number, number, number, number] | undefined {
  const context = canvasContext()
  if (!context || !color || color === 'none') return undefined
  context.clearRect(0, 0, 1, 1)
  context.fillStyle = '#000'
  context.fillStyle = color
  context.fillRect(0, 0, 1, 1)
  const [r = 0, g = 0, b = 0, a = 0] = context.getImageData(0, 0, 1, 1).data
  return [r, g, b, a / 255]
}

/** Each line's points every CSS px, in the page's coordinates, and its stroke's width there. */
function sampled(line: SVGGeometryElement, width: number): {points: {x: number; y: number}[]; width: number} {
  const matrix = line.getScreenCTM()
  if (!matrix) return {points: [], width: 0}
  const scale = Math.hypot(matrix.a, matrix.b) || 1
  const length = line.getTotalLength()
  const points: {x: number; y: number}[] = []
  for (let at = 0; at <= length; at += 1 / scale) {
    const point = line.getPointAtLength(at)
    points.push({x: matrix.a * point.x + matrix.c * point.y + matrix.e, y: matrix.b * point.x + matrix.d * point.y + matrix.f})
  }
  return {points, width: width * scale}
}

/** Points by the 4px cell they lie in, for finding a line's points near another's. */
function cells(points: readonly {x: number; y: number}[]): Map<string, {x: number; y: number}[]> {
  const grid = new Map<string, {x: number; y: number}[]>()
  for (const point of points) {
    const key = `${Math.floor(point.x / 4)},${Math.floor(point.y / 4)}`
    grid.set(key, [...(grid.get(key) ?? []), point])
  }
  return grid
}

/** How near a point comes to a line's points (within a cell of it; Infinity past that). */
function nearest(grid: ReadonlyMap<string, {x: number; y: number}[]>, {x, y}: {x: number; y: number}): number {
  let best = Infinity
  const [cx, cy] = [Math.floor(x / 4), Math.floor(y / 4)]
  for (let dx = -1; dx <= 1; dx++) {
    for (let dy = -1; dy <= 1; dy++) {
      for (const point of grid.get(`${cx + dx},${cy + dy}`) ?? []) best = Math.min(best, Math.hypot(point.x - x, point.y - y))
    }
  }
  return best
}

/**
 * Every pair of visible lines a renderer draws (`data-projections-edge="line"`) in clearly different colors whose
 * strokes overlap for more than 12 CSS px along their course: whichever is painted last hides the other there, so a
 * removed relationship reads as a stub where it leaves the other's course, or a change runs unseen under a neutral line.
 * Lines of one color may share a course (a trunk); lines that meet or cross overlap only briefly.
 */
export function hiddenLines(root: Element = document.body): HiddenLine[] {
  const lines = [...root.querySelectorAll('[data-projections-edge="line"]')].flatMap(element => {
    if (!(element instanceof SVGGeometryElement)) return []
    const style = getComputedStyle(element)
    const color = rgb(style.stroke)
    const opacity = effectiveOpacity(element) * Number(style.strokeOpacity || 1) * (color?.[3] ?? 0)
    if (!color || style.visibility === 'hidden' || opacity < 0.2 || Number.parseFloat(style.strokeWidth) <= 0) return []
    const {points, width} = sampled(element, Number.parseFloat(style.strokeWidth))
    // Named by its drawn part where it has one (a rewired relationship's old and new routes share its entity).
    const owner = element.closest('[data-edge-key], [data-entity-id]') ?? element
    const name = owner.getAttribute('data-edge-key') ?? describe(owner)
    return [{element, name, color, points, width, grid: cells(points)}]
  })
  const found: HiddenLine[] = []
  for (const [index, a] of lines.entries()) {
    for (const b of lines.slice(index + 1)) {
      if (
        a.element === b.element ||
        Math.max(...a.color.slice(0, 3).map((value, channel) => Math.abs(value - (b.color[channel] ?? 0)))) <= apart
      ) {
        continue
      }
      // Their strokes overlap where their courses come closer than half their widths together.
      const overlap = (a.width + b.width) / 2
      let run = 0,
        best = 0,
        end = 0
      for (const [at, point] of b.points.entries()) {
        run = nearest(a.grid, point) < overlap ? run + 1 : 0
        if (run > best) {
          best = run
          end = at
        }
      }
      // Samples are a CSS px apart.
      if (best > longest) {
        const from = b.points[end - best + 1] ?? {x: 0, y: 0},
          to = b.points[end] ?? from
        found.push({
          line: a.name,
          other: b.name,
          length: best,
          from: {x: Math.round(from.x), y: Math.round(from.y)},
          to: {x: Math.round(to.x), y: Math.round(to.y)},
        })
      }
    }
  }
  return found
}
