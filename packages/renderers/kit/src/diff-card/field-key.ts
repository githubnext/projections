// A diff card's field key lines, and a phrased field's (`FieldLine.phrase`): the card a relationship comes from, the
// phrase its kind declares for the field, then the change, as one sentence (`@acme/web requires ^5.1.0 → ^5.2.0`).

import {fieldLineValues, summaryText, type FieldLine} from '../diff/lines.js'
import {wrapCut, wrapText} from '../wrap.js'
import {fieldValueLength, phrasedLeadWidth, presenceTone} from './field-presence.js'
import type {CardLines} from './lines.js'
import {diffCardMetrics, type DiffCardSpan} from './metrics.js'
import {inlineChange} from './transition.js'
import {summarySpans} from './summary.js'

/** A field's key as a card draws it (see `fieldKeyLines`). */
export interface FieldKeyLines {
  /** Each line's spans: a phrased field's key as an identifier, its phrase as words (`note`), and its change if it fits. */
  lines: DiffCardSpan[][]
  /** The lines are drawn in the monospace font: a key that isn't prose, or a phrased field's lead. */
  identifier: boolean
  /** The change is on the key's one line; otherwise the card draws it after the key, as any field's. */
  withChange: boolean
  /**
   * Extra space between the key's last line and the change under it: a phrased lead and its change are rows of a
   * sentence, set apart as fields are (`fieldGap`), so a descender in the lead's words never meets the values' tops.
   */
  gapAfter: number
}

/** `text` wrapped on lines of `room` characters (`wrapText`), noting it in the card's `cut` when a word too long is cut. */
function wrapped(card: Pick<CardLines, 'cut'>, text: string, room: number): string[] {
  const lines = wrapText(text, room)
  if (wrapCut(text, lines) && !card.cut.includes(text)) card.cut.push(text)
  return lines
}

/**
 * The lead `text` shows from character `from` of a phrased field's lead (`key`, then the phrase): the key's characters
 * as an identifier, the phrase's as words.
 */
function leadSpans(key: string, text: string, from: number): DiffCardSpan[] {
  const split = Math.max(0, Math.min(text.length, key.length - from))
  return [{text: text.slice(0, split)}, {text: text.slice(split), tone: 'note' as const}].filter(span => span.text)
}

/** A field's change as one line's spans: `old → new`, or the one value a field only one revision has. */
function changeSpans(field: FieldLine): DiffCardSpan[] {
  const values = fieldLineValues(field)
  if (values.status === 'modified') return inlineChange(values.before, values.after)
  return [{text: values.value, tone: presenceTone[values.status]}]
}

/**
 * A phrased field's lead, its key (the card a relationship comes from) then its phrase, exactly as declared: with its
 * change on one line where the whole sentence fits the card (`@acme/web requires ^5.1.0 → ^5.2.0`), else wrapped onto
 * lines of the card's monospace room (`wrapText`) for the change to follow, as any field's does. A list's change is its
 * members, which always follow.
 */
function phrasedLines(card: CardLines, field: FieldLine & {phrase: string}): FieldKeyLines {
  const whole = phrasedLeadWidth(field, card.mono, card.prose) + fieldValueLength(field) * card.mono
  if (!field.members && whole <= card.width) {
    const sentence = [...leadSpans(field.key, `${field.key} ${field.phrase} `, 0), ...changeSpans(field)]
    return {lines: [sentence], identifier: true, withChange: true, gapAfter: 0}
  }
  let from = 0
  const lines = wrapped(card, `${field.key} ${field.phrase}`, card.room).map(part => {
    const spans = leadSpans(field.key, part, from)
    from += part.length
    return spans
  })
  return {lines, identifier: true, withChange: false, gapAfter: diffCardMetrics.fieldGap}
}

/**
 * A field's key lines on a card: a summary's words (after the field it names, in code), a phrased field's lead (`phrasedLines`), or its name wrapped to
 * the card, in words when it is prose and as an identifier otherwise, its change following.
 */
export function fieldKeyLines(card: CardLines, field: FieldLine): FieldKeyLines {
  // A summary says in words what changed, on one line, with no values to follow; one naming the paths that changed in
  // a value (`details`) can run longer, so it wraps to the card.
  if (field.summary && field.field !== undefined) {
    // One naming its field draws it in code, as written, before its words (`summarySpans`: `payload` `changed`).
    return {lines: [summarySpans(field)], identifier: false, withChange: true, gapAfter: 0}
  }
  if (field.summary) {
    const text = summaryText(field)
    const parts = field.details ? wrapped(card, text, Math.floor(card.width / card.prose)) : [text]
    // Naming the paths that changed, the summary shows the change: a changed value, as a field's old and new values are.
    const span = (part: string): DiffCardSpan => (field.details ? {text: part, tone: 'note', changed: true} : {text: part, tone: 'note'})
    return {lines: parts.map(part => [span(part)]), identifier: false, withChange: true, gapAfter: 0}
  }
  if (field.phrase !== undefined) return phrasedLines(card, {...field, phrase: field.phrase})
  const room = field.prose ? Math.floor(card.width / card.prose) : card.room
  const lines = wrapped(card, field.key, room).map((part): DiffCardSpan[] => [{text: part}])
  return {lines, identifier: !field.prose, withChange: false, gapAfter: 0}
}
