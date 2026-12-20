/** JSON values accepted by the extraction protocol, as item data holds them. */
type DataJson = null | boolean | number | string | DataJson[] | {[key: string]: DataJson}
/** JSON object data carried by an entity or relationship. */
export type Data = Record<string, DataJson>

/**
 * Canonical JSON, rejecting what the extraction protocol can't represent: unpaired surrogates, numbers that aren't
 * safe integers or finite, cycles, and objects that aren't plain. What the pipeline and its tests check item data with.
 */
export function checkedJson(value: unknown): string {
  const ancestors = new Set<object>()
  function encode(item: unknown): string {
    if (typeof item === 'string') {
      if (/[\uD800-\uDFFF]/u.test(item)) throw new TypeError('JSON strings cannot contain unpaired surrogates')
      return JSON.stringify(item)
    }
    if (item === null || typeof item === 'boolean') return JSON.stringify(item)
    if (typeof item === 'number') {
      if (!Number.isFinite(item) || Math.abs(item) > Number.MAX_SAFE_INTEGER) throw new TypeError('JSON numbers must be finite and safe')
      return JSON.stringify(item)
    }
    if (typeof item !== 'object') throw new TypeError(`Not a JSON value: ${typeof item}`)
    if (ancestors.has(item)) throw new TypeError('JSON cannot contain a cycle')
    ancestors.add(item)
    try {
      if (Array.isArray(item)) return `[${Array.from(item, encode).join(',')}]`
      if (Object.getPrototypeOf(item) !== Object.prototype && Object.getPrototypeOf(item) !== null) {
        throw new TypeError('JSON objects must be plain objects')
      }
      if (Object.getOwnPropertySymbols(item).length) throw new TypeError('JSON objects cannot have symbol keys')
      const entries = Object.entries(item).toSorted(([left], [right]) => compareText(left, right))
      return `{${entries.map(([key, child]) => `${encode(key)}:${encode(child)}`).join(',')}}`
    } finally {
      ancestors.delete(item)
    }
  }
  return encode(value)
}

export function compareText(left: string, right: string): number {
  if (left < right) return -1
  if (left > right) return 1
  return 0
}
