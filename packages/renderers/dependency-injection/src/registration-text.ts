import {diffCardMetrics, pillMetrics, svgStatusWidth, wrapText, type StatusPart} from '@githubnext/projections-renderer-kit'
import {charsIn, spansWidth} from './diff-text.js'
import {dependencyLines} from './flow.js'
import {registrationRowMetrics, resolvedNote} from './constants.js'
import {
  diLineHeight,
  diMetrics,
  kindBaseline,
  labelBaseline,
  lineRoom,
  monoAdvance,
  sansAdvance,
  textGap,
  type DiDependencyPiece,
  type DiSpan,
} from './geometry.js'
import {lifetimeMark} from './lifetime-mark.js'
import type {DiUnit} from './model.js'

/*
 * The text of a card that lists its registrations (`listsRegistrations`), laid out whole, the same in diff mode and the
 * transition: the service's type on the kind line (wrapping), its key or note at the line's right when it fits there,
 * then one row per registration, in order: its implementation's name (wrapping), and under it the lifetime pill, the
 * resolved row's note beside it and, for a changed row, its status line at the right. Positions are card units from the
 * card's top.
 */

/** One row to lay out: a registration in either revision or both (see `RegistrationRow`). */
export interface RegistrationRowInput {
  key: string
  name: string
  /** The name in Before, when the transition shows it there and it differs: room is kept for the longer. */
  nameBefore?: string | undefined
  /** The lifetime pill's text: the widest it shows (the transition's two labels, or diff mode's old → new). */
  lifetime: readonly DiSpan[]
  /** Whether the row is the resolved one in either revision: room for its note is kept beside the pill or under it. */
  resolved: boolean
  /** The row's status line (the kit's `SvgChangeStatus`), when it changed: at the pill line's right, or under it. */
  status: readonly StatusPart[]
}

export interface RegistrationsTextInput {
  service: string
  /** The service's type in Before, when the transition shows it there and it differs: room is kept for the longer. */
  serviceBefore?: string | undefined
  note?: {text: string; prefix?: string | undefined; code: boolean} | undefined
  rows: readonly RegistrationRowInput[]
  /** The links the unit gained and lost, listed under the rows (diff mode's; see `dependencyLines`). */
  dependencies?: readonly {name: string}[] | undefined
  /** The status footer's height under the text: diff mode's always, the transition's in a comparison. */
  footer: number
}

/** A line of text and its baseline, in card units from the card's top. */
export interface TextLine {
  y: number
  text: string
}

/** `text` wrapped at the card's line room in the monospace font, its first baseline at `baseline`. */
function codeLines(text: string, baseline: number): TextLine[] {
  return wrapText(text, charsIn(lineRoom, monoAdvance)).map((line, index) => ({text: line, y: baseline + index * diLineHeight}))
}

/** The lines of a value in both revisions (`before` only when it differs), and the last baseline the longer reaches. */
function bothRevisions(after: string, before: string | undefined, baseline: number): {lines: TextLine[]; before?: TextLine[]; end: number} {
  const lines = codeLines(after, baseline)
  const earlier = before === undefined || before === after ? undefined : codeLines(before, baseline)
  const end = Math.max(...[...lines, ...(earlier ?? [])].map(line => line.y), baseline)
  return earlier ? {lines, before: earlier, end} : {lines, end}
}

/** A row, laid out. */
export interface RegistrationRowText {
  key: string
  /** The name's lines and their baselines; `wrap` names a name drawn on more than one line. */
  names: TextLine[]
  /** Before's name's lines, when it differs (`RegistrationRowInput.nameBefore`). */
  namesBefore?: TextLine[] | undefined
  wrap: boolean
  /** The pill line's baseline. */
  pill: number
  /** Where the resolved note goes: beside the pill (on its line), or on a line of its own at this baseline. */
  note: {beside: boolean; y: number}
  /** Where the status line goes, ending at the card's right inset: on the pill line, or on a line of its own. */
  status: {y: number}
  /** The row's band, for its tint and hit area, from its top to its bottom. */
  top: number
  bottom: number
  /** A rule above the row, between it and the row before; none above the first. */
  rule?: number | undefined
  /** The lifetime mark's span, from the name's cap height to the pill line's baseline. */
  mark: {top: number; bottom: number}
}

export interface RegistrationsText {
  /** The card's height: its text, then its footer. At least a one-registration card's. */
  height: number
  /** The kind line's lines (the service type, wrapped). */
  kind: TextLine[]
  /** Before's kind lines, when its service type differs (`RegistrationsTextInput.serviceBefore`). */
  kindBefore?: TextLine[] | undefined
  /** The key or note: at the last kind line's right (`beside`), or on lines of its own under it. */
  note?: {beside: boolean; lines: {y: number; spans: DiSpan[]}[]} | undefined
  /** Where the service's part (the kind lines) ends and the rows begin. */
  split: number
  rows: RegistrationRowText[]
  /** The lines listing the links the unit gained and lost: each line's baseline and pieces. */
  dependencies: {y: number; pieces: DiDependencyPiece[]}[]
}

/**
 * What fits on a row's pill line, after its pill (`pill` wide): the status line at the right when the two fit with a
 * gap between them, and the resolved note after the pill when it fits before the status (or the line's end). What
 * doesn't fit takes a line of its own under it, the note first.
 */
export function rowLine(pill: number, note: number, status: number): {noteBeside: boolean; statusBeside: boolean} {
  const {noteGap, statusGap} = registrationRowMetrics
  const statusBeside = !status || pill + statusGap + status <= lineRoom
  const statusRoom = statusBeside && status ? statusGap + status : 0
  return {noteBeside: !note || pill + noteGap + note + statusRoom <= lineRoom, statusBeside}
}

/** Lays out a card's registration rows under its service type (see the module comment). */
export function registrationsText(input: RegistrationsTextInput): RegistrationsText {
  const {pillLine, step, rule, bandPad} = registrationRowMetrics
  const kinds = bothRevisions(input.service, input.serviceBefore, kindBaseline)
  const kind = kinds.lines
  // The note sits beside the last kind line only when it fits beside both revisions' last lines.
  const longestLast = [kind, kinds.before ?? []]
    .map(lines => lines.at(-1)?.text ?? '')
    .reduce((most, text) => (text.length > most.length ? text : most), '')
  let y = kinds.end
  let note: RegistrationsText['note']
  const given = input.note
  if (given) {
    const spans: DiSpan[] = [...(given.prefix ? [{text: given.prefix, code: false}] : []), {text: given.text, code: given.code}]
    if (
      kinds.lines.length === (kinds.before ?? kinds.lines).length &&
      spansWidth([{text: longestLast, code: true}]) + textGap + spansWidth(spans) <= lineRoom
    ) {
      note = {beside: true, lines: [{y, spans}]}
    } else {
      const lines = wrapText(`${given.prefix ?? ''}${given.text}`, charsIn(lineRoom, given.code ? monoAdvance : sansAdvance))
      note = {beside: false, lines: lines.map(text => ({y: (y += diLineHeight), spans: [{text, code: given.code}]}))}
    }
  }
  // The first name sits where a one-registration card's implementation does, below the kind line.
  let baseline = y + (labelBaseline - kindBaseline)
  const split = baseline - lifetimeMark.capHeight - bandPad
  let previous = split
  const rows = input.rows.map((row, index): RegistrationRowText => {
    const named = bothRevisions(row.name, row.nameBefore, baseline)
    const names = named.lines
    const first = baseline
    const pill = named.end + pillLine
    const pillWidth = spansWidth(row.lifetime) + 2 * pillMetrics.padding
    const statusWidth = row.status.length ? svgStatusWidth(row.status) : 0
    const placed = rowLine(pillWidth, row.resolved ? resolvedNote.length * sansAdvance : 0, statusWidth)
    const noteLine = placed.noteBeside ? pill : pill + diLineHeight
    const statusLine = placed.statusBeside ? pill : Math.max(pill, noteLine) + diLineHeight
    const last = Math.max(pill, row.resolved ? noteLine : pill, row.status.length ? statusLine : pill)
    // Each row's band meets the one before at the rule between them.
    const top = index === 0 ? split : previous
    previous = last + rule
    baseline = last + step
    return {
      key: row.key,
      names,
      ...(named.before ? {namesBefore: named.before} : {}),
      wrap: names.length > 1 || (named.before?.length ?? 0) > 1,
      pill,
      note: {beside: placed.noteBeside, y: noteLine},
      status: {y: statusLine},
      top,
      bottom: previous,
      rule: index === 0 ? undefined : top,
      mark: {top: first - lifetimeMark.capHeight, bottom: pill},
    }
  })
  let end = rows.length ? Math.max(...rows.map(row => row.bottom)) - rule : y
  const dependencies = dependencyLines(input.dependencies ?? []).map((pieces, index) => ({
    y: (end += diLineHeight + (index === 0 ? diffCardMetrics.fieldsGap : 0)),
    pieces,
  }))
  const height = Math.max(diMetrics.height, end + diffCardMetrics.bottom + input.footer)
  // The last row's band reaches the footer, unless the links the unit gained and lost are listed under it.
  const lastRow = rows.at(-1)
  if (lastRow && !dependencies.length) lastRow.bottom = height - input.footer
  return {height, kind, ...(kinds.before ? {kindBefore: kinds.before} : {}), note, split, rows, dependencies}
}

/** What a listing card shows at its kind line's right: its key, or else its note (a container name or module). */
export function listingNote(unit: DiUnit): {text: string; prefix?: string; code: boolean} | undefined {
  if (unit.key) return {prefix: 'key ', text: unit.key, code: true}
  return unit.note ? {text: unit.note, code: true} : undefined
}
