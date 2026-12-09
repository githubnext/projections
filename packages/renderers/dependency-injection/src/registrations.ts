// A service's registrations as its card lists them: when a card lists them, and how one revision's registrations are
// matched to the other's.
import type {ChangeStatus} from '@githubnext/projections-schemas'
import {isChanged, statusParts, type StatusPart} from '@githubnext/projections-renderer-kit'
import type {DiRegistration, DiUnit} from './model.js'

/**
 * Whether a service's card lists its registrations, one row each: when either revision registers it more than once.
 * A collection injection (`IEnumerable<T>`, the options pipeline's `IConfigureOptions<T>`) gets every registration, so
 * each is drawn with its own change, and the one a single injection resolves (the last) is marked on its row. A service
 * registered once in both revisions keeps the one-registration card, where a different implementation is a swap.
 */
export function listsRegistrations(...units: readonly (DiUnit | undefined)[]): boolean {
  return units.some(unit => (unit?.entries.length ?? 0) > 1)
}

/** One row of a card that lists registrations: a registration in either revision or both, with its change. */
export interface RegistrationRow {
  /** Unique within the card: the matched registrations' IDs. */
  key: string
  before?: DiRegistration | undefined
  after?: DiRegistration | undefined
  /** The registration a card shows for the row by default: After's, or Before's when After has none. */
  entry: DiRegistration
  /** `added` or `removed` when one revision alone has it; `modified` when its lifetime differs; otherwise `unchanged`. */
  status: ChangeStatus
}

/** What a matched row shows of a registration, besides its implementation: a difference makes the row modified. */
const shown = (entry: DiRegistration) => `${entry.lifetime}|${entry.scope ?? ''}|${entry.declaredLifetime ?? ''}`

/**
 * Where a row stands in the merged order of a card's two revisions: in both, in the same order (`stays`); in one alone
 * (`arrives`, `departs`); or in both but out of order (a reorder), once where Before has it (`moves-from`, a place it
 * leaves) and once where After has it (`moves-to`, where it is drawn).
 */
export type SlotKind = 'stays' | 'arrives' | 'departs' | 'moves-from' | 'moves-to'

/** A place in a card's merged order, and the row that holds it. */
export interface RegistrationSlot {
  row: RegistrationRow
  kind: SlotKind
}

/** The longest common subsequence of two lists of IDs. */
function longestCommon(left: readonly string[], right: readonly string[]): string[] {
  const width = right.length + 1
  const common = Array.from({length: (left.length + 1) * width}, () => 0)
  const at = (i: number, j: number) => common[i * width + j] ?? 0
  for (let i = left.length - 1; i >= 0; i--) {
    for (let j = right.length - 1; j >= 0; j--) {
      common[i * width + j] = left[i] === right[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1))
    }
  }
  const kept: string[] = []
  for (let i = 0, j = 0; i < left.length && j < right.length;) {
    if (left[i] === right[j]) {
      kept.push(left[i] ?? '')
      i++
      j++
    } else if (at(i + 1, j) >= at(i, j + 1)) i++
    else j++
  }
  return kept
}

/**
 * A card's places in the merged order of its revisions' registrations. Registrations are paired by the comparison's
 * identity (`DiRegistration.id`, the presented row) whatever their order: an extractor identifies a registration by
 * what it binds, not its place (dotnet-di since identity version 2), so one inserted in the middle is the only one
 * added, and the card, the comparison, its table and its text agree. The pairs in the same order in both revisions
 * (the longest common subsequence) stay; a pair out of order moves, from its place in Before to its place in After; a
 * registration one revision alone has arrives or departs. Between two places that stay, Before's come first, then
 * After's.
 */
export function registrationSlots(before: readonly DiRegistration[], after: readonly DiRegistration[]): RegistrationSlot[] {
  const beforeById = new Map(before.map(entry => [entry.id, entry]))
  const afterById = new Map(after.map(entry => [entry.id, entry]))
  const paired = (id: string): RegistrationRow | undefined => {
    const [a, b] = [beforeById.get(id), afterById.get(id)]
    return a && b
      ? {key: `${id}|${id}`, before: a, after: b, entry: b, status: shown(a) === shown(b) ? 'unchanged' : 'modified'}
      : undefined
  }
  const stable = new Set(
    longestCommon(
      before.filter(entry => afterById.has(entry.id)).map(entry => entry.id),
      after.filter(entry => beforeById.has(entry.id)).map(entry => entry.id),
    ),
  )
  const slots: RegistrationSlot[] = []
  // After's places of a gap wait for the next place that stays, so Before's come first.
  const pending: RegistrationSlot[] = []
  const flush = () => slots.push(...pending.splice(0))
  let i = 0,
    j = 0
  while (i < before.length || j < after.length) {
    const a = before[i],
      b = after[j]
    const moved = (id: string) => (stable.has(id) ? undefined : paired(id))
    if (a && !stable.has(a.id)) {
      const row = moved(a.id)
      slots.push(row ? {row, kind: 'moves-from'} : {row: {key: `${a.id}|`, before: a, entry: a, status: 'removed'}, kind: 'departs'})
      i++
    } else if (b && !stable.has(b.id)) {
      const row = moved(b.id)
      pending.push(row ? {row, kind: 'moves-to'} : {row: {key: `|${b.id}`, after: b, entry: b, status: 'added'}, kind: 'arrives'})
      j++
    } else {
      // Both stay, and the places that stay stand in the same order in both revisions: the same pair.
      flush()
      const row = a ? paired(a.id) : undefined
      if (row) slots.push({row, kind: 'stays'})
      i++
      j++
    }
  }
  flush()
  return slots
}

/** A card's rows in merged order (see `registrationSlots`): each pair once, where After has it. */
export function matchRegistrations(before: readonly DiRegistration[], after: readonly DiRegistration[]): RegistrationRow[] {
  return registrationSlots(before, after)
    .filter(slot => slot.kind !== 'moves-from')
    .map(slot => slot.row)
}

/** The rows a card lists for a unit drawn in one revision only (added or removed whole): its own registrations. */
export function ownRows(unit: DiUnit, side: 'before' | 'after'): RegistrationRow[] {
  return unit.entries.map(entry => ({key: side === 'before' ? `${entry.id}|` : `|${entry.id}`, [side]: entry, entry, status: 'unchanged'}))
}

/** A card's rows: its revisions' registrations matched (`matchRegistrations`), or its own when one revision alone has it. */
export function registrationRows(before: DiUnit | undefined, after: DiUnit | undefined): RegistrationRow[] {
  if (before && after) return matchRegistrations(before.entries, after.entries)
  if (before) return ownRows(before, 'before')
  return after ? ownRows(after, 'after') : []
}

/** A card's places (see `registrationSlots`), or, for a card one revision alone has, its own rows, each staying. */
export function cardSlots(before: DiUnit | undefined, after: DiUnit | undefined): RegistrationSlot[] {
  if (before && after) return registrationSlots(before.entries, after.entries)
  return registrationRows(before, after).map(row => ({row, kind: 'stays'}))
}

/** What a card that lists registrations says changed in them, in words: "Registration added", "Registrations changed". */
export function registrationWords(rows: readonly RegistrationRow[]): string | undefined {
  const changed = rows.filter(row => row.status !== 'unchanged')
  if (!changed.length) return undefined
  const kinds = new Set(changed.map(row => row.status))
  if (kinds.size > 1) return 'Registrations changed'
  const [status] = kinds
  if (status === 'modified') return changed.length > 1 ? 'Lifetimes changed' : 'Lifetime changed'
  return `${changed.length > 1 ? 'Registrations' : 'Registration'} ${status}`
}

/**
 * What a card says changed in its footer: for a card that lists registrations (`rows`), its rows' changes (see
 * `registrationWords`), or, when it also gained or lost links, that its registrations and dependencies changed; for
 * any other card, or a listing card none of whose rows changed, what `otherwise` says.
 */
export function listingWords(
  rows: readonly RegistrationRow[] | undefined,
  dependencies: readonly unknown[],
  otherwise: () => string | undefined,
): string | undefined {
  const words = rows ? registrationWords(rows) : undefined
  if (!words) return otherwise()
  return dependencies.length ? 'Registrations and dependencies changed' : words
}

/**
 * A changed row's status line, the kit's status words: `Added` or `Removed`, and a row whose lifetime changed says so
 * (`Lifetime changed`), its old and new values shown in its pill. None for an unchanged row.
 */
export function rowStatusParts(status: ChangeStatus): StatusPart[] {
  return statusParts({status}).map(part => (part.status === 'modified' ? {...part, label: 'Lifetime changed'} : part))
}

/** A change as status words describe it: its status, and whether it was renamed. */
export interface RowChange {
  status: ChangeStatus
  renamed?: boolean | undefined
}

/**
 * The implementation's own change on a row whose registration is unchanged: what its comparison row (`changeOf`, by
 * the implementation's row ID) says, such as a rename a comparator declared. None when the registration changed (the
 * row says that) or the implementation didn't.
 */
export function implementationChange(row: RegistrationRow, changeOf: (id: string) => RowChange | undefined): RowChange | undefined {
  if (row.status !== 'unchanged' || !row.before || !row.after) return undefined
  const id = row.after.implementationId
  const change = id === undefined ? undefined : changeOf(id)
  return change && isChanged(change) ? {status: change.status, renamed: change.renamed === true} : undefined
}

/** What a row's status line says: its registration's change (`rowStatusParts`), or else its implementation's own. */
export function rowChangeParts(row: RegistrationRow, implementation: RowChange | undefined): StatusPart[] {
  if (row.status !== 'unchanged') return rowStatusParts(row.status)
  return implementation ? statusParts(implementation) : []
}

/** The name a matched row shows in Before, when it differs from After's (a renamed implementation). */
export const nameBefore = (row: RegistrationRow): string | undefined =>
  row.before && row.after && row.before.implementation !== row.after.implementation ? row.before.implementation : undefined
