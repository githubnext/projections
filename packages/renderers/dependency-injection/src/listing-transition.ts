import type {ChangeStatus} from '@githubnext/projections-schemas'
import {moveEasing, smoothstep, stepProgress, type ScheduledStep, type StepWindows} from '@githubnext/projections-renderer-kit'
import {diMetrics} from './geometry.js'
import {entryLifetime} from './facets.js'
import {lifetimePattern, morphPattern, type LifetimePattern} from './lifetime-mark.js'
import type {DiRegistration, DiUnit} from './model.js'
import {collectionNotes} from './collection.js'
import {listingNote, registrationsText, type RegistrationRowText, type RegistrationsText} from './registration-text.js'
import {
  cardSlots,
  implementationChange,
  listsRegistrations,
  nameBefore,
  rowChangeParts,
  type RegistrationRow,
  type RegistrationSlot,
  type RowChange,
  type SlotKind,
} from './registrations.js'
import type {Window} from './union.js'

/*
 * The transition's cards that list their registrations (`listsRegistrations`). The rows stand in the merged order of
 * both revisions (`registrationSlots`), and each place takes a share of its room at each moment (presence-weighted
 * packing), with the kit's step windows (`stepWindows`): a departing row fades out, then its room closes; an arriving
 * row's room opens, then it fades in; a row out of order moves from its place in Before to its place in After over the
 * step that changes its link to its service (its `ordinal`). So a visible row never overlaps another, whatever order a
 * comparator gives the steps, and each endpoint packs its own revision's rows. An arriving row's room opens in the
 * earliest of its own step and the steps that move a row after it down (the links an insertion shifts), so it makes
 * room before it arrives; a departing row's closes in the latest. The card is as tall as the packing ever reaches, so
 * it never resizes while scrubbing. Each row as it is at a moment is a `DiRowFrame`.
 */

/** A place in a transition card: its row, its kind (see `SlotKind`), its laid-out text and the room it takes. */
export interface DiTransitionSlot {
  row: RegistrationRow
  kind: SlotKind
  /** Its place in the layout of every place (both revisions' rows, a moving row's two places included). */
  text: RegistrationRowText
  /** The room it takes when it is fully there. */
  room: number
  /** Where its room opens or closes (and a moving row moves), and where it fades; none for a place that stays. */
  size?: Window | undefined
  fade?: Window | undefined
  /** The implementation's own change (see `implementationChange`). */
  implementation?: RowChange | undefined
}

/** A transition card's places, in merged order, and its layout: as tall as the packing ever reaches. */
export interface DiTransitionListing {
  slots: DiTransitionSlot[]
  layout: RegistrationsText
}

/**
 * A listing card's row at one moment: where it is drawn (`dy` from its place in the layout of every place), how
 * visible it is, the registration shown (Before's until its step is half done), a changed lifetime crossfading over
 * its step, and the resolved note moving to the row a single injection resolves over the unit's step.
 */
export interface DiRowFrame {
  row: RegistrationRow
  /** The registration shown: After's once the row's step is half done, else Before's. */
  entry: DiRegistration
  /**
   * The revision whose implementation name shows: After's once the implementation's own step (a rename) is half done,
   * else once the registration's is.
   */
  revision: 'before' | 'after'
  text: RegistrationRowText
  /** How far down from `text`'s place the row is drawn now. */
  dy: number
  /** The implementation's own change on a row whose registration is unchanged (a rename), marked as the row's is. */
  implementation?: RowChange | undefined
  /** The row's change, marked only on a card in both revisions. */
  status: ChangeStatus
  /** The row whose step its registration follows, for step-scoped emphasis. */
  stepRow: string
  /** The row whose step its implementation follows: the implementation's own, or else the registration's. */
  implementationStepRow: string
  opacity: number
  /** How far the row's step has gone, 0 to 1. */
  local: number
  /** How visible the resolved note is on the row. */
  resolved: number
  pattern: LifetimePattern
}

/** The widest lifetime label a row shows in either revision: its pill keeps room for it. */
function widestLifetime(row: RegistrationRow): string {
  const labels = [row.before, row.after].flatMap(entry => (entry ? [entryLifetime(entry)] : []))
  return labels.reduce((most, label) => (label.length > most.length ? label : most), '')
}

/** A step's windows, by the row IDs it changes (see the kit's `stepWindows`). */
export type WindowsOf = (id: string | undefined) => StepWindows | undefined

/** The earliest, or latest, of some windows by their centre. */
const earliest = (windows: readonly (Window | undefined)[]) =>
  windows.filter(window => window !== undefined).toSorted((a, b) => a.time - b.time)[0]
const latest = (windows: readonly (Window | undefined)[]) =>
  windows.filter(window => window !== undefined).toSorted((a, b) => b.time - a.time)[0]

/**
 * Where a place's room changes and where its row fades (see the module comment): an arriving row's room opens in the
 * move window of the earliest of its own step and the steps that shift a row after it down (`down`), and it fades in
 * its own step's fade-in; a departing row fades out in its own step and its room closes in the latest such move
 * window (`up`); a moving row's places change over its link's step. A row no step changes uses `fallback` for both.
 */
function slotWindows(
  slot: RegistrationSlot,
  windowsOf: WindowsOf,
  shifts: {down: readonly StepWindows[]; up: readonly StepWindows[]},
  fallback: Window,
): {size?: Window; fade?: Window} {
  const own = windowsOf(slot.row.entry.id)
  const link = windowsOf(slot.row.after?.link ?? slot.row.before?.link)
  if (slot.kind === 'arrives') {
    return {size: earliest([own?.move, ...shifts.down.map(item => item.move)]) ?? fallback, fade: own?.fadeIn ?? fallback}
  }
  if (slot.kind === 'departs') {
    return {size: latest([own?.move, ...shifts.up.map(item => item.move)]) ?? fallback, fade: own?.fadeOut ?? fallback}
  }
  if (slot.kind === 'stays') return {}
  // A moving row's places change over its link's step.
  return {size: link?.move ?? fallback}
}

/** A place's share of its room at `progress`: a moving row's new place opens as its old one closes. */
function sizeAt(slot: Pick<DiTransitionSlot, 'kind' | 'size'>, progress: number): number {
  if (!slot.size) return 1
  const opened = moveEasing('restructure', stepProgress(slot.size, progress))
  return slot.kind === 'arrives' || slot.kind === 'moves-to' ? opened : 1 - opened
}

/** Each place's top at `progress`: the layout's split, then the rooms above it, each at its share. */
function packedTops(listing: DiTransitionListing, progress: number): number[] {
  let top = listing.layout.split
  return listing.slots.map(slot => {
    const at = top
    top += slot.room * sizeAt(slot, progress)
    return at
  })
}

/** A unit's listing in the transition, when either revision registers it more than once; `footer` is the status band's height. */
export function transitionListing(
  before: DiUnit | undefined,
  after: DiUnit | undefined,
  footer: number,
  timing: {windowsOf: WindowsOf; fallback: Window},
  changeOf: (id: string) => RowChange | undefined = () => undefined,
): DiTransitionListing | undefined {
  const unit = after ?? before
  if (!unit || !listsRegistrations(before, after)) return undefined
  const places = cardSlots(before, after)
  const layout = registrationsText({
    service: unit.service ?? unit.implementation,
    serviceBefore: before?.service,
    note: listingNote(unit),
    noteBefore: before ? listingNote(before) : undefined,
    collection: collectionNotes(before, after),
    revisions: 'alternate',
    rows: places.map(({row, kind}) => ({
      key: kind === 'moves-from' ? `${row.key}:from` : row.key,
      name: row.entry.implementation,
      nameBefore: nameBefore(row),
      lifetime: [{text: widestLifetime(row), code: !!row.entry.scope}],
      resolved: row.before?.resolved === true || row.after?.resolved === true,
      // A card one revision alone has marks no row: it is added or removed whole.
      status: before && after ? rowChangeParts(row, implementationChange(row, changeOf)) : [],
    })),
    footer,
  })
  // The steps that move a row in both revisions down (its link's, as an insertion above it shifts it), or up.
  const shifted = (direction: 1 | -1) =>
    places.flatMap(({row, kind}) => {
      const moved = row.before && row.after ? Math.sign(row.after.position - row.before.position) : 0
      const windows = kind === 'stays' && moved === direction ? timing.windowsOf(row.after?.link) : undefined
      return windows ? [windows] : []
    })
  const shifts = {down: shifted(1), up: shifted(-1)}
  const slots = places.flatMap((slot, index): DiTransitionSlot[] => {
    const text = layout.rows[index]
    if (!text) return []
    return [
      {
        ...slot,
        text,
        room: text.extent,
        ...slotWindows(slot, timing.windowsOf, shifts, timing.fallback),
        implementation: implementationChange(slot.row, changeOf),
      },
    ]
  })
  const listing = {slots, layout}
  // As tall as the packing ever reaches: every place's room changes in move windows, where it is affine in the step's
  // easing, so the most is at a window's ends.
  const moments = [
    0,
    1,
    ...slots.flatMap(slot => (slot.size ? [slot.size.time - slot.size.radius, slot.size.time + slot.size.radius] : [])),
  ]
  const missing = (progress: number) => slots.reduce((sum, slot) => sum + slot.room * (1 - sizeAt(slot, progress)), 0)
  const tallest = Math.max(...moments.map(progress => layout.height - missing(progress)))
  return {slots: listing.slots, layout: {...layout, height: Math.max(diMetrics.height, tallest)}}
}

/** The implementation's row, when a step changes it: its emphasis follows that step, not the registration's. */
function implementationStep(entry: DiRegistration, stepOf: (id: string) => ScheduledStep | undefined): string | undefined {
  const id = entry.implementationId
  return id && stepOf(id) ? id : undefined
}

/** How visible a place's row is: a moving row's old place draws nothing; an arriving or departing row fades. */
function slotOpacity(slot: DiTransitionSlot, progress: number): number {
  if (!slot.fade) return 1
  const faded = smoothstep(stepProgress(slot.fade, progress))
  return slot.kind === 'arrives' ? faded : 1 - faded
}

/**
 * A listing card's rows at `progress`, one per place but a moving row's old one, packed (see the module comment).
 * Each row's registration follows its own step (`stepOf`), else the unit's (`unit.window`, `unit.row`); the resolved
 * note moves over the unit's step (`unit.local`).
 */
export function rowFrames(
  listing: DiTransitionListing,
  both: boolean,
  progress: number,
  stepOf: (id: string) => ScheduledStep | undefined,
  unit: {window: Window; row: string; local: number},
): DiRowFrame[] {
  const tops = packedTops(listing, progress)
  const from = new Map(
    listing.slots.flatMap((slot, index) => (slot.kind === 'moves-from' ? [[slot.row.key, tops[index] ?? 0] as const] : [])),
  )
  return listing.slots.flatMap((slot, index): DiRowFrame[] => {
    if (slot.kind === 'moves-from') return []
    const {row, text, implementation} = slot
    const side = row.status === 'removed' && row.before ? row.before : row.entry
    const step = stepOf(side.id)
    const local = smoothstep(stepProgress(step ?? unit.window, progress))
    const entry = (local * 2 < 1 ? row.before : row.after) ?? row.entry
    // The name follows the implementation's own step, as its emphasis does, else the registration's.
    const named = implementationStep(side, stepOf)
    const nameLocal = named ? smoothstep(stepProgress(stepOf(named) ?? unit.window, progress)) : local
    const length = text.mark.bottom - text.mark.top
    const patterns = [
      lifetimePattern((row.before ?? entry).lifetime, length),
      lifetimePattern((row.after ?? entry).lifetime, length),
    ] as const
    const resolvedBefore = row.before?.resolved ? 1 : 0,
      resolvedAfter = row.after?.resolved ? 1 : 0
    // A moving row goes from its old place to its new one as the one closes and the other opens.
    const top = tops[index] ?? text.top
    const moving = from.get(row.key)
    const y = moving === undefined ? top : moving + (top - moving) * sizeAt(slot, progress)
    return [
      {
        row,
        entry,
        // Only a row whose name differs between the revisions shows Before's.
        revision: text.names.before && nameLocal * 2 < 1 ? 'before' : 'after',
        text,
        dy: y - text.top,
        implementation,
        status: both ? row.status : 'unchanged',
        stepRow: step ? side.id : unit.row,
        implementationStepRow: implementationStep(side, stepOf) ?? (step ? side.id : unit.row),
        opacity: slotOpacity(slot, progress),
        local: both && step ? local : 1,
        resolved: both ? resolvedBefore + (resolvedAfter - resolvedBefore) * unit.local : resolvedBefore + resolvedAfter,
        pattern: morphPattern(patterns[0], patterns[1], local),
      },
    ]
  })
}

/**
 * How far each row of the layout moves down so a taller listing card never overlaps the row below it: by the extra
 * height of the tallest listing card in each row above, as diff mode's cards do.
 */
export function listingOffsets(
  listings: ReadonlyMap<string, DiTransitionListing>,
  depthOf: (id: string) => number | undefined,
  rows: number,
  height: number,
): number[] {
  const extra: number[] = []
  for (const [id, {layout}] of listings) {
    const depth = depthOf(id)
    if (depth !== undefined) extra[depth] = Math.max(extra[depth] ?? 0, layout.height - height)
  }
  const offsets: number[] = []
  for (let depth = 0, below = 0; depth < rows; depth++) {
    offsets[depth] = below
    below += extra[depth] ?? 0
  }
  return offsets
}
