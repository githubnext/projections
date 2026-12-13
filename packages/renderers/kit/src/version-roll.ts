// A changed version rolled like an odometer: split into its parts, lined up digit by digit, and drawn at a progress.
import {easeWithin} from './motion.js'
import {versionRoll} from './constants.js'
export {versionRoll} from './constants.js'

/**
 * One character column of a version change (see `versionColumns`): the character it holds before and after, either
 * missing where the column opens (a part gains a digit) or closes (a part loses one), and the part of the version it
 * belongs to, which rolls as one.
 */
export interface VersionColumn {
  /** The column's character in the old version; missing where the column opens. */
  before?: string | undefined
  /** The column's character in the new version; missing where the column closes. */
  after?: string | undefined
  /** Which part of the version the column belongs to: the range operator, a number with its dot, or a suffix token. */
  part: number
}

/** One glyph of a rolled version (see `versionRollFrame`). */
export interface RolledGlyph {
  /** Stable across frames: the column, and which side's character it is when the column changes. */
  key: string
  /** The one character the glyph draws. */
  text: string
  /** How far the glyph's centre is from the version's right end, in character advances. */
  centre: number
  /** How far the glyph is from its baseline, in card units: negative above it, positive below. */
  rise: number
  /** How opaque the glyph is: 1 holding still, fading out as it leaves and in as it arrives. */
  opacity: number
  /** `still` in a column that doesn't change, `leaving` for its old character, `arriving` for its new one. */
  role: 'still' | 'leaving' | 'arriving'
}

/** How the characters of a segment line up with the other revision's: digits by their place, other text from its start. */
type Alignment = 'start' | 'end'

interface Segment {
  text: string
  align: Alignment
}

/** A version's parts, in order: each a list of segments (a core number and the dot before it is one part). */
type VersionParts = Segment[][]

/**
 * A version the roll understands: an optional range operator or `v` (`^`, `~`, `>=`, `v`), dot-separated numbers
 * (`1.2.3`, `2026.1`, `42`), then optionally a prerelease or build suffix (`-beta.2`, `+build.7`).
 */
const versionPattern = /^([~^=<>v]*)(\d+(?:\.\d+)*)((?:[-+][0-9A-Za-z.+-]*)?)$/u
/** The tokens of a suffix: a run of digits, a run of letters, or one other character (a separator). */
const suffixToken = /\d+|[A-Za-z]+|[^0-9A-Za-z]/gu
const digits = /^\d+$/u
const coreSeparator = '.'

/** A suffix token's segment: a number lines up by its digits' places, anything else from its start. */
function tokenSegment(text: string): Segment {
  return {text, align: digits.test(text) ? 'end' : 'start'}
}

/** `text`'s parts, or undefined when it isn't a version (`versionPattern`). */
function versionParts(text: string): VersionParts | undefined {
  const match = versionPattern.exec(text)
  if (!match) return undefined
  const [, prefix = '', core = '', suffix = ''] = match
  const numbers = core.split(coreSeparator)
  const coreParts = numbers.map((number, index): Segment[] => {
    const digitsOf: Segment = {text: number, align: 'end'}
    return index === 0 ? [digitsOf] : [{text: coreSeparator, align: 'start'}, digitsOf]
  })
  const suffixParts = (suffix.match(suffixToken) ?? []).map(token => [tokenSegment(token)])
  return [[{text: prefix, align: 'end'}], ...coreParts, ...suffixParts]
}

/**
 * How two segments in the same place line up: by digit place when both are numbers (or either is missing), else from
 * their start.
 */
function pairAlignment(before: Segment | undefined, after: Segment | undefined): Alignment {
  if (!before) return after?.align ?? 'start'
  if (!after) return before.align
  return before.align === 'end' && after.align === 'end' ? 'end' : 'start'
}

/** The columns of two segments in the same place, each character beside the other's in the same place. */
function segmentColumns(before: string, after: string, align: Alignment, part: number): VersionColumn[] {
  const width = Math.max(before.length, after.length)
  const columns: VersionColumn[] = []
  for (let index = 0; index < width; index++) {
    const shift = (text: string) => (align === 'end' ? index - (width - text.length) : index)
    columns.push({before: before[shift(before)], after: after[shift(after)], part})
  }
  return columns
}

/**
 * A version change as character columns (`VersionColumn`), each part of one revision beside the same part of the
 * other: the range operator, then major, minor, patch and any further number, each after its dot, then each token of
 * a prerelease or build suffix. Numbers line up by digit place, so `108 → 99` closes the hundreds and rolls the tens
 * and units, and `9 → 10` opens the tens; a part only one revision has opens or closes whole (`1.2 → 1.2.3`,
 * `1.0.0 → 1.0.0-beta.2`). Undefined when the two are the same or either isn't a version (`git:abc → git:def`),
 * which is drawn as a crossfade instead.
 */
export function versionColumns(before: string, after: string): VersionColumn[] | undefined {
  if (before === after) return undefined
  const was = versionParts(before)
  const now = versionParts(after)
  if (!was || !now) return undefined
  const columns: VersionColumn[] = []
  for (let part = 0; part < Math.max(was.length, now.length); part++) {
    const left = was[part] ?? []
    const right = now[part] ?? []
    for (let index = 0; index < Math.max(left.length, right.length); index++) {
      const a = left[index]
      const b = right[index]
      columns.push(...segmentColumns(a?.text ?? '', b?.text ?? '', pairAlignment(a, b), part))
    }
  }
  return columns
}

/** Whether a column's character differs between the revisions. */
const changes = (column: VersionColumn) => column.before !== column.after

/** A share of the card's step: from `start` to `end`. */
export interface RollWindow {
  /** Where it starts, a share of the step from 0 to 1. */
  start: number
  /** Where it ends, a share of the step from 0 to 1. */
  end: number
}

/**
 * When a version change's parts move, as shares of the card's step, staged as a graph's cards are: room for the
 * characters it gains opens first (`room`, while the old version holds still), then each changed part rolls in its
 * own window (`parts`, by part), then the room of the characters it lost closes (`close`). Each part's roll takes
 * `versionRoll.span` of the rolling time between them, the next starting `versionRoll.stagger` of it later (less when
 * many parts change, so the last still ends in time), the run centred in it. A change that only swaps characters has
 * no room to open or close, and rolls through the whole step.
 */
export function versionRollWindows(columns: readonly VersionColumn[]): {
  open: RollWindow
  parts: Map<number, RollWindow>
  close: RollWindow
} {
  const opens = columns.some(column => column.before === undefined)
  const closes = columns.some(column => column.after === undefined)
  const open = {start: 0, end: opens ? versionRoll.room : 0}
  const close = {start: closes ? 1 - versionRoll.room : 1, end: 1}
  const length = close.start - open.end
  const parts = [...new Set(columns.filter(changes).map(column => column.part))]
  const {span} = versionRoll
  const stagger = parts.length > 1 ? Math.min(versionRoll.stagger, (1 - span) / (parts.length - 1)) : 0
  const first = (1 - span - stagger * (parts.length - 1)) / 2
  const at = (share: number) => open.end + share * length
  return {
    open,
    close,
    parts: new Map(parts.map((part, index) => [part, {start: at(first + index * stagger), end: at(first + index * stagger + span)}])),
  }
}

/**
 * How much of a character's room a column takes: one gaining a character opens as `opened` goes from 0 to 1, one
 * losing it closes as `closed` does.
 */
function columnWidth(column: VersionColumn, opened: number, closed: number): number {
  if (column.before === undefined) return opened
  if (column.after === undefined) return 1 - closed
  return 1
}

/**
 * `value` rounded as a rolled glyph's position and opacity are (`versionRoll.rounding`), so a frame's markup is the same
 * however it was reached. Adding 0 turns a negative zero (a glyph not yet risen) into zero, so the markup has no `-0`.
 */
export function rollRounded(value: number): number {
  return Math.round(value * versionRoll.rounding) / versionRoll.rounding + 0
}
const rounded = rollRounded

/**
 * The glyphs of a version change (`versionColumns`) at `progress` through the card's step, right-aligned as the card's
 * detail is (`versionRollWindows`): room for new characters opens, then each part that changed rolls, its old
 * characters rising out of their baseline as they fade and its new ones rising into it from below as they appear,
 * then the room of characters it lost closes. The parts to the left of a column that opens or closes slide, never
 * jump, and no glyph is drawn in a column narrower than a character. Columns that don't change hold perfectly still
 * (they move sideways only while room opens or closes to their right). At 0 it is the old version's glyphs where the
 * plain text draws them, at 1 the new one's. A pure function of `progress`, so scrubbing back draws the same frames.
 */
export function versionRollFrame(columns: readonly VersionColumn[], progress: number): RolledGlyph[] {
  const {open, parts, close} = versionRollWindows(columns)
  const mixOf = (part: number) => {
    const window = parts.get(part)
    return window ? easeWithin(progress, window.start, window.end) : 0
  }
  const opened = easeWithin(progress, open.start, open.end)
  const closed = easeWithin(progress, close.start, close.end)
  const glyphs: RolledGlyph[] = []
  let offset = 0
  for (const [index, column] of [...columns.entries()].toReversed()) {
    const mix = mixOf(column.part)
    const width = columnWidth(column, opened, closed)
    const centre = rounded(offset + width / 2)
    offset += width
    if (!changes(column)) {
      glyphs.push({key: String(index), text: column.before ?? '', centre, rise: 0, opacity: 1, role: 'still'})
      continue
    }
    if (column.after !== undefined && mix > 0) {
      glyphs.push({
        key: `${index}-after`,
        text: column.after,
        centre,
        rise: rounded(versionRoll.rise * (1 - mix)),
        opacity: rounded(mix),
        role: 'arriving',
      })
    }
    if (column.before !== undefined && mix < 1) {
      glyphs.push({
        key: `${index}-before`,
        text: column.before,
        centre,
        rise: rounded(-versionRoll.rise * mix),
        opacity: rounded(1 - mix),
        role: 'leaving',
      })
    }
  }
  return glyphs.toReversed()
}
