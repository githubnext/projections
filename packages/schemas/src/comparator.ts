/**
 * A definition's or scenario's comparator names a custom comparator when it is a string (the comparator
 * file's path) or an object with `file`; an object without `file` is the default comparator.
 */
export function customComparator(comparator: unknown): {file: string; options?: unknown; sources?: string[]} | undefined {
  if (typeof comparator === 'string') return {file: comparator}
  if (typeof comparator === 'object' && comparator !== null && 'file' in comparator && typeof comparator.file === 'string') {
    // A copy, so a hole in a sparse array is an `undefined` that the check sees (`every` skips holes).
    const sources = 'sources' in comparator && Array.isArray(comparator.sources) ? Array.from(comparator.sources) : undefined
    return {
      file: comparator.file,
      ...('options' in comparator ? {options: comparator.options} : {}),
      // A definition's schema makes `sources` paths; anything else names none.
      ...(sources?.every(source => typeof source === 'string') ? {sources} : {}),
    }
  }
  return undefined
}

/** Whether a path names a comparator file: `comparator.yaml` (a projection folder's), or `<name>.comparator.yaml`; or `.yml`. */
export function isComparatorFile(path: string): boolean {
  return /(?:^|[/\\.])comparator\.ya?ml$/u.test(path)
}
