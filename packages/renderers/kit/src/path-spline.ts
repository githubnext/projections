// Path data read back as a route's chain.
import type {Point} from './edge-arrows.js'
import {lineSpline, type Spline} from './splines.js'
import {cubicDegree, cubicPoints} from './constants.js'

/**
 * A chain read back from path data as `splinePath` writes it: an absolute `M`, then absolute `C` segments, a straight
 * `L` taken as one straight cubic (`lineSpline`). Undefined for path data with any other command.
 */
export function pathSpline(d: string): Spline | undefined {
  const tokens = d.match(/[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gu) ?? []
  const points: Point[] = []
  let command = ''
  let numbers: number[] = []
  // The points the numbers since the last command make, in pairs; false when they don't fit the command.
  const flush = (): boolean => {
    const pairs: Point[] = []
    for (let index = 0; index + 1 < numbers.length; index += 2) pairs.push({x: numbers[index] ?? 0, y: numbers[index + 1] ?? 0})
    numbers = []
    const [first] = pairs
    if (command === 'M') {
      if (points.length || pairs.length !== 1 || !first) return false
      points.push(first)
      return true
    }
    if (command === 'C' && pairs.length > 0 && pairs.length % cubicDegree === 0) {
      points.push(...pairs)
      return points.length > pairs.length
    }
    if (command !== 'L') return command === ''
    for (const pair of pairs) {
      const last = points.at(-1)
      if (!last) return false
      points.push(...lineSpline(last, pair).slice(1))
    }
    return pairs.length > 0
  }
  for (const token of tokens) {
    if (/^[A-Za-z]$/u.test(token)) {
      if (!flush()) return undefined
      command = token
    } else numbers.push(Number(token))
  }
  return flush() && points.length >= cubicPoints ? points : undefined
}
