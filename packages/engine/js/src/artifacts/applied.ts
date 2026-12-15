import {isComparatorFile, rulesComparator, type Definition} from '@githubnext/projections-schemas'

/** A comparator file or built-in comparator that runs in the rules interpreter, as `rulesComparator` describes one. */
type RulesComparator = NonNullable<ReturnType<typeof rulesComparator>>

/**
 * The comparator file or built-in comparator a saved comparison (whose comparator is `id`) is verified as: the one its
 * definition names, else a comparator file it applied in place of the definition's default comparator, as the CLI's
 * `compare --comparator FILE` records one (by the file's name, with the definition's comparator options). Undefined
 * for the default comparator, and for an ID that isn't a comparator file's name (another comparator's, which loading
 * refuses).
 */
export function comparisonComparator(id: string, comparator: Definition['comparator']): RulesComparator | undefined {
  const named = rulesComparator(comparator)
  if (named || !isComparatorFile(id)) return named
  const options = typeof comparator === 'object' ? comparator.options : undefined
  return {id, builtin: false, ...(options === undefined ? {} : {options})}
}
