// How a compact row splits its name: what contains the declaration, then its own name, which the row sets apart.

/** The separators a qualified name puts between a container and what it holds, longest first. */
const separators = ['::', '.', '/', '#', ':'] as const

/** A compact name as its row draws it: what contains the declaration, the separator after it, then its own name. */
export interface LeafName {
  /** The declaration's own name: its label (`memo`), with an overload's argument list. */
  leaf: string
  /** What contains it (`ledgerkit.Entry`). */
  container: string
  /** The separator between them (`.`, `::`, `/`). */
  separator: string
}

/** Where a name's argument list opens: its first `(` outside a quoted string, or -1 when it has none. */
function argumentsStart(name: string): number {
  let quote: string | undefined
  for (let index = 0; index < name.length; index += 1) {
    const character = name[index]
    if (quote !== undefined) {
      if (character === '\\') index += 1
      else if (character === quote) quote = undefined
    } else if (character === '"' || character === "'" || character === '`') quote = character
    else if (character === '(') return index
  }
  return -1
}

/**
 * Where a declaration's own name starts in its compact name: its label at its end (one that holds its own argument
 * list too), or just before the argument list an overload's name ends in (`RedisResource..ctor(String, ParameterResource)`), never inside a quoted parameter.
 */
function leafStart(name: string, label: string): number | undefined {
  const open = argumentsStart(name)
  const end = name.length - label.length
  // The label ends the name (an overload's label may hold its own argument list), starting before any argument list.
  if (name.endsWith(label) && (open < 0 || end <= open)) return end
  if (open >= 0 && name.endsWith(')') && name.slice(0, open).endsWith(label)) return open - label.length
  return undefined
}

/**
 * A compact name (`ledgerkit.Entry.memo`) split into the declaration's own name, from its `label` on (`memo`, or an
 * overload's `.ctor(String)`), what contains it (`ledgerkit.Entry`) and the separator between them, so a row can set
 * apart the name that tells it from its neighbors. Undefined where the name doesn't hold its label after a separator: a top-level declaration, or
 * one whose label isn't the end of its name.
 */
export function leafName(name: string, label: string): LeafName | undefined {
  if (!label || name === label) return undefined
  const start = leafStart(name, label)
  if (start === undefined) return undefined
  const before = name.slice(0, start)
  const separator = separators.find(candidate => before.endsWith(candidate))
  if (separator === undefined || before.length === separator.length) return undefined
  return {leaf: name.slice(start), container: before.slice(0, -separator.length), separator}
}
