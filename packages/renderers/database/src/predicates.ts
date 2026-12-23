import type {Entity} from '@githubnext/projections-schemas'

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * A partial index's predicate, the rows it covers, as each extractor declares it, written as the source writes it:
 * `data.where` (Rails, SQL DDL, Drizzle, Ecto: `(latest = true)`), EF Core's `data.filter` (`[IsDeleted] = 0`) or
 * Django's `condition`, a deconstructed `Q` in `data.definition.options` (`Q(archived=False)`). `undefined` for an index
 * on every row, or a condition it can't read.
 */
export function keyPredicate(entity: Entity): string | undefined {
  const data = entity.data ?? {}
  for (const field of ['where', 'filter']) {
    const value = data[field]
    if (typeof value === 'string' && value.trim()) return value.trim()
  }
  const options = isRecord(data.definition) ? data.definition.options : undefined
  if (!isRecord(options) || options.condition === undefined) return undefined
  return pythonValue(options.condition)
}

/** The kinds of key that can be partial: an index and a unique key, on the rows their predicate selects. */
export const partialKinds: ReadonlySet<string> = new Set(['index', 'unique'])

/** How a key row draws a predicate after what the key covers: `rubygem_id, position WHERE (latest = true)`. */
export const withPredicate = (covers: string, predicate: string) => `${covers} WHERE ${predicate}`

/** Python's names for JSON's literals. */
const pythonLiterals: Readonly<Record<string, string>> = {null: 'None', true: 'True', false: 'False'}

/** How `Q` joins its children, by its `_connector`. */
const connectors: Readonly<Record<string, string>> = {AND: ', ', OR: ' | ', XOR: ' ^ '}

/**
 * A value of a deconstructed Django expression, in Python as its source writes it: `False`, `'open'`, `Q(archived=False)`,
 * `F('end')`, `Lower('code')`. `undefined` for anything it can't read, so the row draws no predicate rather than a wrong one.
 */
function pythonValue(value: unknown): string | undefined {
  if (value === null || typeof value === 'boolean') return pythonLiterals[String(value)]
  if (typeof value === 'number') return String(value)
  if (typeof value === 'string') return `'${value.replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`
  if (Array.isArray(value)) return listOf(value.map(pythonValue), '[', ']')
  if (!isRecord(value)) return undefined
  const path = typeof value.expression === 'string' ? value.expression : value.call
  if (typeof path !== 'string') return undefined
  const name = path.slice(path.lastIndexOf('.') + 1)
  const args = Array.isArray(value.args) ? value.args : []
  const kwargs = isRecord(value.kwargs) ? value.kwargs : {}
  if (name === 'Q') return q(args, kwargs)
  return call(name, args, kwargs)
}

function listOf(items: (string | undefined)[], open: string, close: string): string | undefined {
  return items.every(item => item !== undefined) ? `${open}${items.join(', ')}${close}` : undefined
}

/** A call with its positional and keyword arguments: `F('end')`. */
function call(name: string, args: unknown[], kwargs: Record<string, unknown>): string | undefined {
  const keywords = Object.entries(kwargs).map(([key, value]) => {
    const shown = pythonValue(value)
    return shown === undefined ? undefined : `${key}=${shown}`
  })
  return listOf([...args.map(pythonValue), ...keywords], `${name}(`, ')')
}

/**
 * A `Q`, as its lookups read (`Q(archived=False)`): each `(lookup, value)` child a keyword, a nested `Q` as itself; children
 * joined by `|` or `^` are a `Q` each, and a negated one leads with `~`.
 */
function q(args: unknown[], kwargs: Record<string, unknown>): string | undefined {
  const {_connector: connector = 'AND', _negated: negated = false, ...lookups} = kwargs
  const joiner = typeof connector === 'string' ? connectors[connector] : undefined
  if (joiner === undefined || typeof negated !== 'boolean') return undefined
  const lookup = (key: unknown, value: unknown) => {
    const shown = pythonValue(value)
    return typeof key === 'string' && shown !== undefined ? `${key}=${shown}` : undefined
  }
  const children = [
    ...args.map(child => (Array.isArray(child) && child.length === 2 ? lookup(child[0], child[1]) : pythonValue(child))),
    ...Object.entries(lookups).map(([key, value]) => lookup(key, value)),
  ]
  const shown = children.filter(child => child !== undefined)
  if (shown.length < children.length) return undefined
  const and = joiner === connectors.AND
  const own = (child: string) => (child.startsWith('Q(') || child.startsWith('~Q(') ? child : `Q(${child})`)
  const joined = and ? `Q(${shown.join(joiner)})` : shown.map(own).join(joiner)
  if (!negated) return joined
  // `~` binds tighter than `|` and `^`, so a negated join is grouped.
  if (!and && shown.length > 1) return `~(${joined})`
  return `~${joined}`
}
