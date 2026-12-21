// SVG paths moved and compared as paths, so a route keeps its curves (a scope switch's `rebased` and `routeBetween`).
import type {Point} from '@githubnext/projections-renderer-kit'
import {pathPrecision, samePathTolerance} from './constants.js'

/** How many numbers each path command takes, and which of them are across (`x`) and down (`y`), by its letter. */
const pathArguments: Record<string, readonly ('x' | 'y' | '-')[]> = {
  M: ['x', 'y'],
  L: ['x', 'y'],
  T: ['x', 'y'],
  H: ['x'],
  V: ['y'],
  C: ['x', 'y', 'x', 'y', 'x', 'y'],
  S: ['x', 'y', 'x', 'y'],
  Q: ['x', 'y', 'x', 'y'],
  A: ['-', '-', '-', '-', '-', 'x', 'y'],
  Z: [],
}

/** A path's commands and numbers in order, `d`'s tokens. */
const pathTokens = (d: string) => d.match(/[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gu) ?? []

/**
 * `d` drawn `by` away: each absolute command's points moved (an arc's end, not its radii), relative ones as they are
 * but a path's first move, which is absolute however it is written. Its curves stay curves.
 */
export function translatedPath(d: string, by: Point): string {
  const out: string[] = []
  let command = ''
  let index = 0
  let first = true
  for (const token of pathTokens(d)) {
    if (/[A-Za-z]/u.test(token)) {
      command = token
      index = 0
      out.push(token)
      continue
    }
    const roles = pathArguments[command.toUpperCase()] ?? []
    const role = roles.length ? roles[index % roles.length] : '-'
    const absolute = command === command.toUpperCase() || (first && command === 'm' && index < 2)
    index++
    if (index >= roles.length) first = false
    const shift = {x: by.x, y: by.y, '-': 0}[role ?? '-']
    const moved = Number(token) + (absolute ? shift : 0)
    out.push(String(Math.round(moved * pathPrecision) / pathPrecision))
  }
  return out.join(' ')
}

/** Whether two paths draw the same: the same commands, each number within `samePathTolerance`. */
export function samePath(a: string, b: string): boolean {
  if (a === b) return true
  const [left, right] = [pathTokens(a), pathTokens(b)]
  return (
    left.length === right.length &&
    left.every((token, index) => {
      const other = right[index] ?? ''
      return /[A-Za-z]/u.test(token) ? token === other : Math.abs(Number(token) - Number(other)) < samePathTolerance
    })
  )
}
