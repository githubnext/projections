// A group header's count of what it lists, counted from the entries its rows are drawn from (`Group`'s `count`).
import {countedAttribute, countLabelAttribute} from '../counts.js'
import {listedCount, type Folded} from '../scope.js'

/** What a group's header counts (`GroupProps.count`): the entries its rows are drawn from, and how to word the count. */
export interface GroupCount {
  /** The folded list the group draws its rows from (`foldList`, `useFolds`), or the items it draws, one row each. */
  entries: readonly Folded<unknown>[]
  /** The noun after the count, for that count (`1 workflow`, `6 workflows`); none, or an empty one, for the count alone. */
  noun?: ((count: number) => string | undefined) | undefined
  /** The locale the count's digits are written in. */
  locale?: string | undefined
}

/** The counted group's marker for the `header-counts` check (`data-projections-count`): what its header counts. */
export function groupCountAttributes(count: GroupCount | undefined): Record<string, string> {
  return count ? {[countedAttribute]: String(listedCount(count.entries))} : {}
}

/** The count in a group's header, muted after its title: `6`, or `6 workflows` with a noun. */
export function GroupCountLabel({count}: {count: GroupCount | undefined}) {
  if (!count) return null
  const listed = listedCount(count.entries)
  const noun = count.noun?.(listed)
  return (
    <span className="pk-group-meta pk-label" {...{[countLabelAttribute]: ''}}>
      {noun ? `${listed.toLocaleString(count.locale)} ${noun}` : listed.toLocaleString(count.locale)}
    </span>
  )
}
