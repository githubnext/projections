// Token estimates: a port of the reference estimator (packages/tokens, Rust), which
// packages/schemas/fixtures/token-estimates.json holds this port to. A version's weight table decides everything an
// estimate depends on, and a version never changes, so an estimate pinned to one is the same in every release.
import {HEX_RADIX, MILLI_PER_TOKEN} from './constants.ts'
import {type CharClass, type Costs, FIXED_TABLES, type Lexicon, NAMED_CLASSES, type Range, at} from './token-classes.ts'
import {type Piece, split} from './token-pieces.ts'
import {tokenWeights} from './constants/token-weights.generated.ts'

/** An estimate, the range a real count is expected to fall in, and what made it. */
export interface TokenEstimate {
  estimate: number
  low: number
  high: number
  /** The estimator's version. */
  estimator: string
  /** The family it estimated for. */
  family: string
}

/** Which estimator version to estimate with, and which of its families (the version's default when omitted). */
export interface TokenSettings {
  estimator: string
  family?: string | undefined
}

/** The token estimator versions this SDK ships, oldest first. */
export const TOKEN_ESTIMATORS: readonly string[] = Object.keys(tokenWeights)

interface Family {
  name: string
  range: Range | undefined
  spans: string[] | undefined
  costs: Costs[]
}

interface Estimator extends Lexicon {
  version: string
  scripts: string[]
  defaultFamily: string
  families: ReadonlyMap<string, Family>
}

const estimators = new Map<string, Estimator>()

/** A version's weight table, read the first time it is used. */
function estimator(version: string): Estimator {
  const known = estimators.get(version)
  if (known) return known
  const table = Object.hasOwn(tokenWeights, version) ? tokenWeights[version] : undefined
  if (table === undefined) {
    throw new Error(`unknown token estimator ${JSON.stringify(version)}; expected one of ${TOKEN_ESTIMATORS.join(', ')}`)
  }
  const classOf = (name: string): CharClass => NAMED_CLASSES[name] ?? table.scripts.indexOf(name)
  const tableNames = [...FIXED_TABLES, ...table.scripts]
  const families = new Map<string, Family>(
    Object.entries(table.families).map(([name, column]) => [
      name,
      {
        name,
        range: column.range,
        spans: column.spans,
        costs: tableNames.map(t => {
          const costs = column.tables[t]
          if (!costs) throw new Error(`token estimator ${version}: ${name} has no ${t} table`)
          return costs
        }),
      },
    ]),
  )
  const parsed: Estimator = {
    version,
    scripts: table.scripts,
    other: table.scripts.indexOf('other'),
    ranges: table.classes.map(([first, last, name]) => [
      Number.parseInt(first, HEX_RADIX),
      Number.parseInt(last, HEX_RADIX),
      classOf(name),
    ]),
    common: new Set(table.common.split(' ').filter(Boolean)),
    defaultFamily: table.default,
    families,
  }
  estimators.set(version, parsed)
  return parsed
}

/** What a piece of `length` costs: nothing when empty, its entry, or the last entry and `beyond` per character past it. */
function cost({lengths, beyond}: Costs, length: number): number {
  if (length === 0) return 0
  if (length <= lengths.length) return at(lengths, length - 1)
  return at(lengths, lengths.length - 1) + beyond * (length - lengths.length)
}

/** The pieces' costs in a column, rounded to the nearest token; at least one unless the text is empty. */
function rounded(pieces: Piece[], column: Family, empty: boolean): number {
  let milli = 0
  for (const piece of pieces) for (const [table, length] of piece.terms) milli += cost(at(column.costs, table), length)
  return empty ? 0 : Math.max(1, Math.floor((milli + MILLI_PER_TOKEN / 2) / MILLI_PER_TOKEN))
}

/** A measured range around an estimate: the low end rounded down but at least one token for any text, the high end up. */
function scaled(estimate: number, {low, high}: Range): Range {
  return {
    low: Math.max(Math.floor((estimate * low) / MILLI_PER_TOKEN), Math.min(estimate, 1)),
    high: Math.ceil((estimate * high) / MILLI_PER_TOKEN),
  }
}

/** A family's column, by name or the version's default. */
function familyOf(table: Estimator, name: string | undefined): Family {
  const chosen = name ?? table.defaultFamily
  const column = table.families.get(chosen)
  if (column) return column
  const known = [...table.families.keys()].toSorted().join(', ')
  throw new Error(`unknown token family ${JSON.stringify(chosen)} in estimator ${table.version}; expected one of ${known}`)
}

/** The range of a family that spans others: from the lowest to the highest end of their ranges. */
function spanned(table: Estimator, names: string[], pieces: Piece[], empty: boolean): Range {
  const ranges = names.map(name => {
    const column = familyOf(table, name)
    if (!column.range) throw new Error(`token estimator ${table.version}: ${name} has no range`)
    return scaled(rounded(pieces, column, empty), column.range)
  })
  return {low: Math.min(...ranges.map(r => r.low)), high: Math.max(...ranges.map(r => r.high))} // one per spanned family
}

/**
 * Estimates how many tokens a language model counts in `text`, with the estimator version (and family) `settings`
 * name: the estimate, the range a real count is expected to fall in, and the version and family that made it. The
 * version is never implicit, so an estimate is the same in every release; `request.estimateTokens()` takes it from
 * the definition's `tokens`.
 */
export function estimateTokens(text: string, settings: TokenSettings): TokenEstimate {
  const table = estimator(settings.estimator)
  const column = familyOf(table, settings.family)
  const pieces = split(text, table)
  const empty = text === ''
  const estimate = rounded(pieces, column, empty)
  const {low, high} = column.range ? scaled(estimate, column.range) : spanned(table, column.spans ?? [], pieces, empty)
  return {estimate, low, high, estimator: table.version, family: column.name}
}

/** The pieces a version's pre-tokenizer splits `text` into, each `[text, [[table, length], …]]`: the shared cases'. */
export function tokenPieces(text: string, version: string): [string, [string, number][]][] {
  const table = estimator(version)
  const names = [...FIXED_TABLES, ...table.scripts]
  return split(text, table).map(piece => [piece.text, piece.terms.map(([t, n]): [string, number] => [at(names, t), n])])
}
