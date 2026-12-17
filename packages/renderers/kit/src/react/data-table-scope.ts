// What a `DataTable`'s rows are under the Changes scope: which are shown, and what the table draws beyond it.
import type {Folded} from '../scope.js'
import type {TableRow} from '../table.js'

/**
 * The rows the Changes scope shows, by their IDs: `shown`, and every row an alias of which it shows (`TableRow.aliases`),
 * so a row that stands for a shown relationship is never folded away. `shown` itself where no row has an alias.
 */
export function rowsShown<T>(rows: readonly TableRow<T>[], shown: ReadonlySet<string> | undefined): ReadonlySet<string> | undefined {
  if (!shown || !rows.some(row => (row.aliases?.length ?? 0) > 0)) return shown
  const all = new Set(shown)
  for (const row of rows) if (row.aliases?.some(alias => shown.has(alias))) all.add(row.id)
  return all
}

/**
 * The IDs a folded table draws that the Changes scope doesn't show, for the host (`useScopeKept`): each drawn row's own
 * and its aliases' (a lone row kept between shown ones, or a shown row's other IDs), but none in a fold the reader
 * opened, which the scope's count already leaves to them, as `keptBeyondScope` does.
 */
export function drawnBeyondScope<T>(entries: readonly Folded<TableRow<T>>[], shown: ReadonlySet<string>): string[] {
  const drawn: string[] = []
  let opened = 0
  for (const entry of entries) {
    if (entry.type === 'fold') {
      if (entry.open) opened = entry.items.length
      continue
    }
    if (opened > 0) {
      opened -= 1
      continue
    }
    for (const id of [entry.item.id, ...(entry.item.aliases ?? [])]) if (!shown.has(id)) drawn.push(id)
  }
  return drawn
}
