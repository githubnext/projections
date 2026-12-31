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
  /**
   * How far the glyph's center is from the version's right end, in character advances. Every glyph
   * `versionRollFrame` draws has it; it is optional only so a glyph made with `centre` alone stays valid until 0.17.0,
   * which makes it required.
   */
  center?: number
  /**
   * `center` under its earlier, UK spelling.
   *
   * @deprecated Use `center` (deprecations: renderer-uk-names).
   */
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

/** A part of a version: its segments (a core number and the dot before it are one part). */
type Part = Segment[]

/**
 * A version's sections, each a list of parts, which line up only with the same section of the other revision: its
 * range operator, its core numbers, its prerelease (`-beta.2`) and its build (`+build.7`).
 */
type VersionSections = [prefix: Part[], core: Part[], prerelease: Part[], build: Part[]]

/**
 * A version the roll understands: an optional range operator or `v` (`^`, `~`, `>=`, `v`), dot-separated numbers
 * (`1.2.3`, `2026.1`, `42`), then optionally a prerelease (`-beta.2`) and a build (`+build.7`).
 */
const versionPattern = /^([~^=<>v]*)(\d+(?:\.\d+)*)(-[0-9A-Za-z.-]*)?(\+[0-9A-Za-z.+-]*)?$/u
/** The tokens of a suffix: a run of digits, a run of letters, or one other character (a separator). */
const suffixToken = /\d+|[A-Za-z]+|[^0-9A-Za-z]/gu
const digits = /^\d+$/u
const coreSeparator = '.'

/** A suffix token's segment: a number lines up by its digits' places, anything else from its start. */
function tokenSegment(text: string): Segment {
  return {text, align: digits.test(text) ? 'end' : 'start'}
}

/** A suffix's parts: each of its tokens on its own. */
const suffixParts = (suffix: string): Part[] => (suffix.match(suffixToken) ?? []).map(token => [tokenSegment(token)])

/** `text`'s sections, or undefined when it isn't a version (`versionPattern`). */
function versionSections(text: string): VersionSections | undefined {
  const match = versionPattern.exec(text)
  if (!match) return undefined
  const [, prefix = '', core = '', prerelease = '', build = ''] = match
  const coreParts = core.split(coreSeparator).map((number, index): Part => {
    const digitsOf: Segment = {text: number, align: 'end'}
    return index === 0 ? [digitsOf] : [{text: coreSeparator, align: 'start'}, digitsOf]
  })
  return [[[{text: prefix, align: 'end'}]], coreParts, suffixParts(prerelease), suffixParts(build)]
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
 * the prerelease, then each of the build, each section lined up only with the same section of the other. Numbers line up by digit place, so `108 → 99` closes the hundreds and rolls the tens
 * and units, and `9 → 10` opens the tens; a part only one revision has opens or closes whole (`1.2 → 1.2.3`,
 * `1.0.0 → 1.0.0-beta.2`). Undefined when the two are the same or either isn't a version (`git:abc → git:def`),
 * which is drawn as a crossfade instead.
 */
export function versionColumns(before: string, after: string): VersionColumn[] | undefined {
  if (before === after) return undefined
  const was = versionSections(before)
  const now = versionSections(after)
  if (!was || !now) return undefined
  const columns: VersionColumn[] = []
  let part = 0
  // Each section lines up only with the same section of the other revision, so a core number or a prerelease gained
  // or lost (`1.2-beta → 1.2.3-beta`, `1.0.0-rc+7 → 1.0.0+7`) never shifts the sections after it.
  for (const [section, left] of was.entries()) {
    const right = now[section] ?? []
    for (let index = 0; index < Math.max(left.length, right.length); index++, part++) {
      const segments = [left[index] ?? [], right[index] ?? []] as const
      for (let at = 0; at < Math.max(segments[0].length, segments[1].length); at++) {
        const a = segments[0][at]
        const b = segments[1][at]
        columns.push(...segmentColumns(a?.text ?? '', b?.text ?? '', pairAlignment(a, b), part))
      }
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
 * When a version change's parts move, as shares of the card's step: each changed part rolls in its own window
 * (`parts`, by part), taking `versionRoll.span` of the step, the next starting `versionRoll.stagger` later (less when
 * many parts change, so the last still ends in time), the run centred in the step. Room for the characters it gains
 * opens, and for those it loses closes, over the whole run at once (`room`), so the slide is concurrent with the roll
 * and never pushes a part one way and then back.
 */
export function versionRollWindows(columns: readonly VersionColumn[]): {parts: Map<number, RollWindow>; room: RollWindow} {
  const parts = [...new Set(columns.filter(changes).map(column => column.part))]
  const {span} = versionRoll
  const stagger = parts.length > 1 ? Math.min(versionRoll.stagger, (1 - span) / (parts.length - 1)) : 0
  const first = (1 - span - stagger * (parts.length - 1)) / 2
  const last = first + stagger * Math.max(0, parts.length - 1)
  return {
    parts: new Map(parts.map((part, index) => [part, {start: first + index * stagger, end: first + index * stagger + span}])),
    room: {start: first, end: last + span},
  }
}

/** How much of a character's room a column takes as room changes (`mix` 0 to 1): it opens as it gains one, closes as it loses one. */
function columnWidth(column: VersionColumn, mix: number): number {
  if (column.before === undefined) return mix
  if (column.after === undefined) return 1 - mix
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

/** How far a new character still is below its baseline, and an old one has risen above it, at roll progress `mix`. */
const arrivingRise = (mix: number) => rounded(versionRoll.rise * (1 - mix))
const leavingRise = (mix: number) => rounded(-versionRoll.rise * mix)

/** A glyph with its `center` also under its earlier, UK spelling, which `RolledGlyph` keeps until 0.17.0. */
const withEarlierCentre = (glyph: Omit<RolledGlyph, 'centre'> & {center: number}): RolledGlyph & {center: number} => ({
  ...glyph,
  // eslint-disable-next-line @typescript-eslint/no-deprecated -- The UK-spelled field stays until 0.17.0 (deprecations: renderer-uk-names).
  centre: glyph.center,
})

/**
 * The glyphs of a version change (`versionColumns`) at `progress` through the card's step, right-aligned as the card's
 * detail is (`versionRollWindows`): each part that changed rolls, its old characters rising out of their baseline as
 * they fade and its new ones rising into it from below as they appear, while room for characters gained opens and for
 * characters lost closes on the same clock, so the parts to their left slide rather than jump, one way only, and the
 * version is never wider than the wider of its two revisions. Columns that don't change hold perfectly still (they
 * move sideways only while room opens or closes to their right). At 0 it is the old version's glyphs where the plain
 * text draws them, at 1 the new one's. A pure function of `progress`, so scrubbing back draws the same frames.
 */
export function versionRollFrame(columns: readonly VersionColumn[], progress: number): (RolledGlyph & {center: number})[] {
  const glyphs: (Omit<RolledGlyph, 'centre'> & {center: number})[] = []
  for (const {index, column, mix, centre} of rollGeometry(columns, progress).toReversed()) {
    if (!changes(column)) {
      glyphs.push({key: String(index), text: column.before ?? '', center: centre, rise: 0, opacity: 1, role: 'still'})
      continue
    }
    if (column.after !== undefined && mix > 0) {
      glyphs.push({
        key: `${index}-after`,
        text: column.after,
        center: centre,
        rise: arrivingRise(mix),
        opacity: rounded(mix),
        role: 'arriving',
      })
    }
    if (column.before !== undefined && mix < 1) {
      glyphs.push({
        key: `${index}-before`,
        text: column.before,
        center: centre,
        rise: leavingRise(mix),
        opacity: rounded(1 - mix),
        role: 'leaving',
      })
    }
  }
  return glyphs.toReversed().map(withEarlierCentre)
}

/** Each column at `progress`, left to right: how far its own part has rolled, and its centre from the right end. */
function rollGeometry(columns: readonly VersionColumn[], progress: number) {
  const {parts, room} = versionRollWindows(columns)
  const mixOf = (part: number) => {
    const window = parts.get(part)
    return window ? easeWithin(progress, window.start, window.end) : 0
  }
  const roomMix = easeWithin(progress, room.start, room.end)
  // Full-size glyphs in a column narrower than a character would reach past the version's ends: each centre stays
  // within the wider revision's, so the roll never leaves the room the card keeps for its detail.
  const widest = Math.max(
    columns.filter(column => column.before !== undefined).length,
    columns.filter(column => column.after !== undefined).length,
  )
  const within = (centre: number) => Math.min(widest - 1 / 2, Math.max(1 / 2, centre))
  const geometry: {index: number; column: VersionColumn; mix: number; width: number; centre: number}[] = []
  let offset = 0
  for (const [index, column] of [...columns.entries()].toReversed()) {
    const width = columnWidth(column, roomMix)
    geometry.push({index, column, mix: mixOf(column.part), width, centre: rounded(within(offset + width / 2))})
    offset += width
  }
  return geometry.toReversed()
}

/** One character of a rolled version's run (see `versionRollRuns`). */
export interface RunGlyph {
  /** The character: its revision's, or the other revision's where it has none, drawn transparent to keep the run's layout. */
  text: string
  /** `still`, `leaving` or `arriving` as in `RolledGlyph`; `held` for a character the run carries only for its layout. */
  role: 'still' | 'leaving' | 'arriving' | 'held'
  /** How opaque it is (0 for a `held` one). */
  opacity: number
  /** How far it moves sideways from where the run's text would put it, in character advances, before it is drawn. */
  dx: number
  /** How far it is from the baseline, in card units, as `RolledGlyph.rise`. */
  rise: number
}

/**
 * A version change at `progress` (`versionRollFrame`) as two runs of text, the old revision's characters and the new
 * one's, each one character per column, so the browser lays both out exactly as it lays out the plain text: the
 * characters that hold still are drawn by the old run, where the plain text draws them, whatever the font's advances,
 * and the new run carries them transparent. A character moves from its place in the run only while room opens or
 * closes (`dx`, in advances), and up or down as it rolls (`rise`); a column with no room isn't in the runs. `shift` is how far the whole run moves right, in
 * advances, where the version's right end isn't its last character's (a last column opening or closing). Both runs
 * line up character for character, as a monospace font draws them.
 */
export function versionRollRuns(
  columns: readonly VersionColumn[],
  progress: number,
): {before: RunGlyph[]; after: RunGlyph[]; shift: number} {
  const geometry = rollGeometry(columns, progress)
  const total = geometry.reduce((sum, column) => sum + column.width, 0)
  const before: RunGlyph[] = []
  const after: RunGlyph[] = []
  let pen = 0
  // A column with no room (one not yet opened, or closed) draws nothing, so the runs leave it out: once room has opened
  // or closed, no character is moved, and the runs are laid out as the plain text is.
  for (const {column, mix, centre} of geometry.filter(item => item.width > 0)) {
    // Where the glyph's centre goes, from the run's start, and how far that is from where the run would put it.
    const dx = rounded(total - centre - 1 / 2 - pen)
    pen += dx + 1
    const glyph = (role: RunGlyph['role'], text: string, opacity: number, rise: number): RunGlyph => ({text, role, opacity, dx, rise})
    if (!changes(column)) {
      before.push(glyph('still', column.before ?? '', 1, 0))
      after.push(glyph('held', column.before ?? '', 0, 0))
      continue
    }
    const was = column.before
    const now = column.after
    before.push(was === undefined ? glyph('held', now ?? '', 0, 0) : glyph('leaving', was, rounded(1 - mix), leavingRise(mix)))
    after.push(now === undefined ? glyph('held', was ?? '', 0, 0) : glyph('arriving', now, rounded(mix), arrivingRise(mix)))
  }
  return {before, after, shift: rounded(pen - total)}
}
