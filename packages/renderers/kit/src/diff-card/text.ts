// A graph card's text in diff mode, laid out whole (see `DiffCardText`).

import type {Entity, LabelFormat} from '@githubnext/projections-schemas'
import {normalizedRuns, runsFormat} from '@githubnext/projections-renderer-sdk/presentation'
import {
  cardLabelWidth,
  cardLabelWrapRoom,
  cardTextWidth,
  cardWidthRange,
  contextLength,
  labelRunLines,
  labelRunsCardWidth,
} from '../card-text.js'
import {runStyle, type LabelRun} from '../label-runs.js'
import {cardIconRoom} from '../card-icons.js'
import {svgStatusWidth} from '../svg-status.js'
import {cardFooterHeight, cardHeight} from '../layout.js'
import {nextLine, wrapIn, writeDetail, writeFields, writeKindLine, type CardLines, type KindLine} from './lines.js'
import {fieldValueLength} from './field-presence.js'
import {diffCardMetrics, type DiffCardInput, type DiffCardSpan, type DiffCardText} from './metrics.js'
import type {FieldLine} from '../diff/lines.js'
import {markOf, shownFields} from './of.js'
import {transitionText} from './transition.js'

/** A label the card shows: a revision's runs, its text, and whether it is the old or the new one of a changed label. */
interface Label {
  runs: readonly LabelRun[]
  text: string
  /** The one format its runs have, or `mixed`. */
  format: LabelFormat | 'mixed'
  tone?: 'was' | 'now'
}

/** One line of a label: its spans, and whether the line sets the code font whole. */
interface LabelLine {
  identifier: boolean
  spans: DiffCardSpan[]
}

/** A revision's label as runs: the renderer's (`labelRuns`), else the label whole, text when `prose`, else code. */
function labelOf(input: DiffCardInput, entity: Entity, tone?: 'was' | 'now'): Label {
  const whole: LabelFormat = input.prose ? 'text' : 'code'
  const runs = input.labelRuns?.(entity) ?? normalizedRuns([{text: entity.label, format: whole}])
  // An empty label has no runs; its one empty line keeps the label's whole format.
  return {runs, text: entity.label, format: runs.length > 0 ? runsFormat(runs) : whole, ...(tone ? {tone} : {})}
}

/** The kind line of a card that isn't a file's: the kind, its note and its detail per revision. */
function kindLine(input: DiffCardInput): KindLine {
  const entity = (input.after ?? input.before)!
  const note = [input.kind?.note, entity.confidence === 'inferred' ? 'Inferred' : undefined].filter(Boolean).join(' · ')
  const details = [input.before, input.after].map(side => (side ? input.detail?.(side) : undefined))
  // A detail one revision of the item has and the other doesn't (a version dropped or pinned again) changed too.
  const changed = Boolean(input.before && input.after) && details[0] !== details[1]
  return {
    kind: input.kind?.text ?? entity.kind,
    identifier: input.kind?.identifier ?? false,
    note,
    noteText: note ? ` · ${note}` : '',
    context: contextLength(input.kind),
    detail:
      changed && details[0] !== undefined && details[1] !== undefined ? transitionText(details[0], details[1]) : (details[1] ?? details[0]),
    details,
    changed,
    indent: input.icon ? cardIconRoom : 0,
  }
}

/**
 * The width a card's text needs on one line, its inset included: the kind line (with its note and detail), the
 * labels (with `labelLines`, a long one's widest wrapped line on the `widest` card, see `labelWidth`), the field
 * changes and the status, whichever is widest.
 */
function naturalWidth(input: DiffCardInput, kind: KindLine | undefined, labels: readonly Label[], left: number, widest: number): number {
  const m = diffCardMetrics
  const scale = input.textScale ?? 1
  const mono = m.charWidth * scale,
    prose = m.proseCharWidth * scale
  const kindRow = kind
    ? kind.indent +
      kind.kind.length * (kind.identifier ? mono : prose) +
      kind.noteText.length * prose +
      (kind.detail !== undefined ? 8 + kind.detail.length * mono : 0) +
      (input.reserve ?? 0)
    : 0
  const labelRow = Math.max(...labels.map(label => labelWidth(input, label, widest, left)))
  const fieldRow = Math.max(
    0,
    ...shownFields(input.fields ?? [], m.fieldLineLimit)
      .flatMap(entry => ('field' in entry ? [entry.field] : []))
      .flatMap(field => [
        field.key.length * (field.prose || field.summary ? prose : mono),
        field.members
          ? (2 + Math.max(0, ...[...field.members.added, ...field.members.removed].map(member => member.length))) * mono
          : fieldValueLength(field) * mono,
      ]),
  )
  return (
    Math.max(left + Math.max(kindRow, labelRow, fieldRow), m.textLeft + svgStatusWidth(input.status ?? [], undefined, scale)) + m.textInset
  )
}

/** The card units a line of a diff card's label has on a card `cardWidth` units wide. */
const labelUnitsOn = (cardWidth: number, left: number): number => cardWidth - diffCardMetrics.textInset - left

/**
 * The characters a line of a diff card's label of one `format` holds on a card `cardWidth` units wide, counted in that
 * format's style (`runStyle`: semibold sans for text, code otherwise), as `cardLabelWidth` sizes it.
 */
function labelRoomOn(input: DiffCardInput, format: LabelFormat, cardWidth: number, left: number): number {
  return Math.floor(labelUnitsOn(cardWidth, left) / cardTextWidth('x', runStyle(format), input.textScale ?? 1))
}

/**
 * The width a label needs, by the card label width rule: a long label that wraps onto at most `labelLines` lines on
 * the `widest` card needs only its widest line. A label of one format is measured in its style (`cardLabelWidth`), a
 * mixed one run by run (`labelRunsCardWidth`), as a card in the other comparison modes measures it.
 */
function labelWidth(input: DiffCardInput, label: Label, widest: number, left: number): number {
  const scale = input.textScale ?? 1
  if (label.format === 'mixed') return labelRunsCardWidth(label.runs, labelUnitsOn(widest, left), input.labelLines, scale)
  return cardLabelWidth(label.text, runStyle(label.format), labelRoomOn(input, label.format, widest, left), input.labelLines, scale)
}

/**
 * A label's lines on the card, wrapped whole by the card label wrap rule, so where it breaks depends on the label
 * alone, never on the width its graph's cards share. A label of one format wraps by characters of its style
 * (`cardLabelWrapRoom`, `wrapIn`), each line in that format's font. A mixed one wraps between its runs and at their
 * break opportunities (`labelRunLines`), at the widest line of the block it takes on the widest card, each run a span
 * in its own font; a piece wider than a line is cut and the card's tooltip has the label whole.
 */
function labelLines(card: CardLines, input: DiffCardInput, label: Label, widest: number, left: number): LabelLine[] {
  const tone = label.tone ? {tone: label.tone} : {}
  if (label.format !== 'mixed') {
    const format = label.format
    const room = labelRoomOn(input, format, widest, left)
    const fits = labelRoomOn(input, format, card.cardWidth, left)
    return wrapIn(card, label.text, cardLabelWrapRoom(label.text, room, fits, input.labelLines)).map(part => ({
      identifier: format === 'code',
      spans: [{text: part, ...tone}],
    }))
  }
  const scale = input.textScale ?? 1
  const block = labelRunsCardWidth(label.runs, labelUnitsOn(widest, left), input.labelLines, scale)
  const lines = labelRunLines(label.runs, Math.min(labelUnitsOn(card.cardWidth, left), block), diffCardMetrics.labelLines, scale)
  const shown = lines.map(line => line.map(run => run.text).join('')).join('')
  if (shown !== label.text && !card.cut.includes(label.text)) card.cut.push(label.text)
  return lines.map(line => ({identifier: false, spans: line.map(run => ({text: run.text, format: run.format, ...tone}))}))
}

/** Lays out a diff card's text (see `DiffCardText`). Deterministic: the same entities always give the same lines. */
export function diffCardText(input: DiffCardInput): DiffCardText {
  const m = diffCardMetrics
  const scale = input.textScale ?? 1
  const entity = (input.after ?? input.before)!
  const file = entity.kind === 'file'
  const left = file ? m.fileTextLeft : m.textLeft
  const kind = file ? undefined : kindLine(input)
  const labels: Label[] =
    input.before && input.after && input.before.label !== input.after.label
      ? [labelOf(input, input.before, 'was'), labelOf(input, input.after, 'now')]
      : [labelOf(input, entity)]
  // An icon and an expander take room of their own: the widest card is that much wider, so its text keeps the room
  // it had.
  const widest = cardWidthRange.max + Math.ceil(kind?.indent ?? 0) + (input.reserve ?? 0)
  // As wide as its longest line needs unwrapped, within the card range (and its expander's room past it); its text
  // then wraps to that width.
  const natural = naturalWidth(input, kind, labels, left, widest)
  const cardWidth = input.width ?? Math.min(widest, Math.max(cardWidthRange.min, Math.ceil(natural / 4) * 4))
  const width = cardWidth - m.textInset - left
  const mono = m.charWidth * scale
  const card: CardLines = {
    lines: [],
    y: m.firstBaseline - m.line,
    left,
    width,
    room: Math.floor(width / mono),
    reserve: input.reserve ?? 0,
    cardWidth,
    mono,
    prose: m.proseCharWidth * scale,
    cut: [],
  }
  // A relationship's change the card's detail already shows (a dependency's resolved version, `1.8.1 → 1.9.1`) isn't
  // repeated: the detail is marked as showing it too.
  const repeats = (field: FieldLine) =>
    field.of !== undefined && kind?.changed === true && field.before === kind.details[0] && field.after === kind.details[1]
  const fields = (input.fields ?? []).filter(field => !repeats(field))
  // The detail then shows the card's own change and the relationships': it names them all.
  const repeated = (input.fields ?? []).filter(repeats).flatMap(field => field.of ?? [])
  const detailOf = repeated.length ? [entity.id, ...repeated] : []
  if (kind) {
    const start = card.lines.length
    writeKindLine(card, kind)
    markOf(
      card.lines.slice(start).filter(line => line.className === 'node-detail'),
      detailOf,
    )
  }
  labels.forEach((label, index) => {
    const parts = labelLines(card, input, label, widest, left)
    parts.forEach((part, line) => {
      card.lines.push({
        ...(parts.length > 1 ? {wrap: `label-${index}`} : {}),
        x: left,
        y: nextLine(card, !file && index === 0 && line === 0 ? m.labelGap : 0),
        className: `node-label${file ? ' file-path' : ''}`,
        identifier: part.identifier,
        spans: part.spans,
      })
    })
  })
  // A file has no kind line: its detail (a size, a version) takes a line of its own under its path.
  const fileDetail = file ? kindLine(input) : undefined
  if (fileDetail?.detail !== undefined) writeDetail(card, fileDetail, false)
  writeFields(card, fields)
  return {
    lines: card.lines,
    width: cardWidth,
    height: Math.max(cardHeight(entity.kind), card.y + m.bottom + cardFooterHeight),
    cut: card.cut,
  }
}
