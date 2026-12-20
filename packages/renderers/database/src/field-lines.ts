// A row's other changed fields as change lines, and which lines the row already shows.
import type {Entity} from '@githubnext/projections-schemas'
import {changedDetails, detailsText, fieldChanges, formatChange, formatValue, type FieldStatus} from '@githubnext/projections-renderer-kit'
import type {ChangeLine} from './change-lines.js'
import {fieldLabel, fieldLabels} from './field-labels.js'

/** A field's value as the schema writes it: a function default as its call (`cuid(1)`, `now()`), else as extracted. */
function fieldValue(value: unknown): string {
  if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
    const {name, args} = value as {name?: unknown; args?: unknown}
    if (typeof name === 'string') return `${name}(${Array.isArray(args) ? args.map(arg => formatValue(arg)).join(', ') : ''})`
  }
  return formatValue(value)
}

/**
 * Whether a line's new value may be left to the row, which shows it already: only for what the row draws (its name,
 * type and nullability), never another field's value that happens to read the same (a default of `plan` in a column
 * named `plan`), and never a list's change, which says how the row's list changed.
 */
export const rowShows = (line: ChangeLine, shows: (value: string) => boolean) =>
  line.after !== undefined && !line.list && !line.key.startsWith('field-') && shows(line.after)

/** How a field's line words its change (`Default added`, `maxLength` `added`), by the kit's field presence rule (`fieldStatus`). */
const fieldChangeWords: Readonly<Record<FieldStatus, string>> = {added: 'added', removed: 'removed', modified: 'changed'}

/**
 * How a line names a data field: by the words declared for it (`fieldLabels`: `Default changed`, under a key's marker
 * `Foreign key default changed`), else by its key exactly as written, in the code font (`ChangeLine.field`: `db_index`
 * `changed`), never capitalized or split into words, since a renderer doesn't guess from a key's shape what it is.
 */
function fieldLine(key: string, words: string): ChangeLine {
  if (!Object.hasOwn(fieldLabels, key)) return {key: `field-${key}`, field: key, word: words}
  const label = fieldLabel(key)
  return {key: `field-${key}`, word: `${label.start} ${words}`, phrase: `${label.phrase} ${words}`}
}

/**
 * Changed `data` fields other than those already said, each a line by name (`fieldLine`): a field both versions have
 * with its old and new values (`Default changed`), and one only one version has (`fieldStatus`) as added or removed with
 * its one value (`Default added`), never a change from or to `null`.
 */
export function otherFields(before: Entity, after: Entity, said: readonly string[]): ChangeLine[] {
  return (
    fieldChanges(before, after)
      // The entity's own label, kind and confidence aren't fields here; a `data` field of one of those names is.
      .filter(change => change.source === 'data' && !said.includes(change.key))
      .map(change => {
        const line = fieldLine(change.key, fieldChangeWords[change.status])
        if (change.status === 'added') return {...line, after: fieldValue(change.after)}
        if (change.status === 'removed') return {...line, before: fieldValue(change.before)}
        // Values too deep or long to write name the paths that changed in them; values that read alike though they
        // differ (`null` and `"null"`) are told apart as the kit tells them (`formatChange`), never as JSON.
        const details = changedDetails(change.before, change.after)
        if (details) return fieldLine(change.key, detailsText(details))
        const [was, now] = [fieldValue(change.before), fieldValue(change.after)]
        return was === now ? {...line, ...formatChange(change.before, change.after)} : {...line, before: was, after: now}
      })
  )
}
