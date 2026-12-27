// How a compact row splits its name: the declaration's own name first, then what contains it.

/** The separators a qualified name puts between a container and what it holds, longest first. */
const separators = ['::', '.', '/', '#', ':'] as const

/** A compact name as its row draws it: its own name, then what contains it, without the separator between them. */
export interface LeafName {
  /** The declaration's own name: its label (`memo`), with an overload's argument list. */
  leaf: string
  /** What contains it (`ledgerkit.Entry`). */
  container: string
}

/** Where a declaration's own name starts in its compact name: its label at its end, or before its argument list. */
function leafStart(name: string, label: string): number | undefined {
  if (name.endsWith(label)) return name.length - label.length
  // An overload's name ends in its argument list (`RedisResource..ctor(String, ParameterResource)`).
  const at = name.lastIndexOf(`${label}(`)
  if (at >= 0 && name.endsWith(')')) return at
  return undefined
}

/**
 * A compact name (`ledgerkit.Entry.memo`) split into the declaration's own name, from its `label` on (`memo`, or an
 * overload's `.ctor(String)`), and what contains it (`ledgerkit.Entry`), so a row leads with the name that tells it
 * from its neighbors. Undefined where the name doesn't hold its label after a separator: a top-level declaration, or
 * one whose label isn't the end of its name.
 */
export function leafName(name: string, label: string): LeafName | undefined {
  if (!label || name === label) return undefined
  const start = leafStart(name, label)
  if (start === undefined) return undefined
  const before = name.slice(0, start)
  const separator = separators.find(candidate => before.endsWith(candidate))
  if (separator === undefined || before.length === separator.length) return undefined
  return {leaf: name.slice(start), container: before.slice(0, -separator.length)}
}
