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
  /** The lifetime pill's text: the widest it shows (the transition's two labels, or diff mode's old → new). */
  lifetime: readonly DiSpan[]
  /** Whether the row is the resolved one in either revision: room for its note is kept beside the pill or under it. */
  resolved: boolean
  /** The row's status line (the kit's `SvgChangeStatus`), when it changed: at the pill line's right, or under it. */
  status: readonly StatusPart[]
}

export interface RegistrationsTextInput {
  service: string
  note?: {text: string; prefix?: string | undefined; code: boolean} | undefined
  rows: readonly RegistrationRowInput[]
  /** The links the unit gained and lost, listed under the rows (diff mode's; see `dependencyLines`). */
  dependencies?: readonly {name: string}[] | undefined
  /** The status footer's height under the text: diff mode's always, the transition's in a comparison. */
  footer: number
}

/** A row, laid out. */
export interface RegistrationRowText {
  key: string
  /** The name's lines and their baselines; `wrap` names a name drawn on more than one line. */
  names: {y: number; text: string}[]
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
  kind: {y: number; text: string}[]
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
  const kind = wrapText(input.service, charsIn(lineRoom, monoAdvance)).map((text, index) => ({
    text,
    y: kindBaseline + index * diLineHeight,
  }))
  const lastKind = kind.at(-1) ?? {text: '', y: kindBaseline}
  let y = lastKind.y
  let note: RegistrationsText['note']
  const given = input.note
  if (given) {
    const spans: DiSpan[] = [...(given.prefix ? [{text: given.prefix, code: false}] : []), {text: given.text, code: given.code}]
    if (spansWidth([{text: lastKind.text, code: true}]) + textGap + spansWidth(spans) <= lineRoom) {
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
    const names = wrapText(row.name, charsIn(lineRoom, monoAdvance)).map((text, line) => ({text, y: baseline + line * diLineHeight}))
    const first = names[0]?.y ?? baseline
    const pill = (names.at(-1)?.y ?? baseline) + pillLine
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
      wrap: names.length > 1,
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
  return {height, kind, note, split, rows, dependencies}
}

/** What a listing card shows at its kind line's right: its key, or else its note (a container name or module). */
export function listingNote(unit: DiUnit): {text: string; prefix?: string; code: boolean} | undefined {
  if (unit.key) return {prefix: 'key ', text: unit.key, code: true}
  return unit.note ? {text: unit.note, code: true} : undefined
}
