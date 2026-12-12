import ts from 'typescript'
import {rules} from './rules.js'
import {VERSION_PARTS} from '../constants.js'

// What `package.json` `typesVersions` maps a public subpath to, as the compiler reads it.
// The Rust statement of these rules (`src/manifest`), which `projections explore` calls, runs the same cases
// (conformance/).

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** The `[major, minor, patch]` a version or partial version (`5`, `5.4`) names, missing parts `undefined`. */
const versionParts = (text: string): (number | undefined)[] | undefined =>
  /^v?(\d+)(?:\.(\d+|[x*]))?(?:\.(\d+|[x*]))?$/u
    .exec(text)
    ?.slice(1, 1 + VERSION_PARTS)
    .map(part => (part && /\d/u.test(part) ? Number(part) : undefined))

type Parts = (number | undefined)[]

/** A caret range's exclusive upper bound: it allows changes that keep the leftmost part that isn't zero (or the last part written). */
function caretUpper(parts: Parts): Parts {
  const [major = 0, minor = 0, patch = 0] = parts.map(part => part ?? 0)
  if (major > 0 || parts[1] === undefined) return [major + 1, 0, 0]
  return minor > 0 || parts[2] === undefined ? [0, minor + 1, 0] : [0, 0, patch + 1]
}

/** A range's token as comparisons: `^` and `~` as the pair of bounds each stands for. */
function comparisons(token: string): [string, Parts][] | undefined {
  if (token === '' || token === '*' || token === 'x') return []
  const [, prefix = '', text = ''] = /^([=^~]|[<>]=?)?(.*)$/u.exec(token) ?? []
  const parts = versionParts(text)
  if (!parts) return undefined
  const [major = 0, minor = 0, patch = 0] = parts.map(part => part ?? 0)
  const lower: Parts = [major, minor, patch]
  if (prefix === '^') {
    const upper = caretUpper(parts)
    return [
      ['>=', lower],
      ['<', upper],
    ]
  }
  if (prefix === '~') {
    return [
      ['>=', lower],
      ['<', parts[1] === undefined ? [major + 1, 0, 0] : [major, minor + 1, 0]],
    ]
  }
  return [[prefix || '=', parts]]
}

/** Whether a version's order against a comparator's (its sign) satisfies the comparator; `=` (or none) needs them equal. */
const equalTo = (order: number) => order === 0
const comparators = new Map<string, (order: number) => boolean>([
  ['>=', order => order >= 0],
  ['>', order => order > 0],
  ['<=', order => order <= 0],
  ['<', order => order < 0],
])

/**
 * Whether the compiler's version satisfies a `typesVersions` range as the compiler reads one: `*`, comparators
 * (`>=5.0 <6`), caret and tilde ranges (`^5.4`, `~5.9`), hyphen ranges (`5.0 - 5.9`) and alternatives (`<4.8 || >=5`).
 */
export function inRange(range: string, version: string): boolean {
  const current = versionParts(version)?.map(part => part ?? 0) ?? [0, 0, 0]
  return range.split('||').some(alternative => {
    const hyphen = /^\s*(\S+)\s+-\s+(\S+)\s*$/u.exec(alternative)
    const tokens = hyphen ? [`>=${hyphen[1]}`, `<=${hyphen[2]}`] : alternative.trim().split(/\s+/u)
    return tokens.every(
      token =>
        comparisons(token)?.every(([operator, parts]) => {
          const order = parts.reduce<number>(
            (found, part, index) => found || (part === undefined ? 0 : Math.sign((current[index] ?? 0) - part)),
            0,
          )
          return (comparators.get(operator) ?? equalTo)(order)
        }) === true,
    )
  })
}

/**
 * What `typesVersions` maps a subpath to (`"*": ["src/*"]`), relative to the package, as a compiler at `version` (the
 * loaded one's by default) maps it: the first table whose range the version satisfies, an exact key before a pattern,
 * and of patterns the one with the longest prefix. The root subpath is the package's `types` (or `typings`) file.
 */
export function typesVersionTargets(manifest: Record<string, unknown>, subpath: string, version: string = ts.version): string[] {
  const versions = manifest.typesVersions
  if (!isRecord(versions)) return []
  const paths = Object.entries(versions).find(([range]) => inRange(range, version))?.[1]
  if (!isRecord(paths)) return []
  const declared = manifest.types ?? manifest.typings
  const request =
    subpath === '.' ? (typeof declared === 'string' ? declared : rules.typesVersions.defaultTypes).replace(/^\.\//u, '') : subpath.slice(2)
  let best: {targets: unknown[]; star: string; prefix: number} | undefined
  for (const [pattern, mapped] of Object.entries(paths)) {
    if (!Array.isArray(mapped)) continue
    const [head = '', tail, ...more] = pattern.split('*')
    if (tail === undefined) {
      if (pattern === request) {
        best = {targets: mapped, star: '', prefix: Infinity}
        break
      }
    } else if (!more.length && request.length >= head.length + tail.length && request.startsWith(head) && request.endsWith(tail)) {
      if (!best || head.length > best.prefix) {
        best = {targets: mapped, star: request.slice(head.length, request.length - tail.length), prefix: head.length}
      }
    }
  }
  const star = best?.star ?? ''
  return (best?.targets ?? []).filter(target => typeof target === 'string').map(target => target.replaceAll('*', star))
}
