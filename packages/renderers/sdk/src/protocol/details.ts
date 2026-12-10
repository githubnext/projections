// The renderer's `details` message: its own presentation of a selected item, for the host's details (`RendererDetails`).
import {rendererLimits} from '../constants.js'
import {envelopeKeys, keys, record, text} from './validation.js'

/** How an item of a renderer's details changed in a comparison: its sign and hue, as the renderer's own marks are. */
export type DetailsChange = 'added' | 'removed' | 'modified'

/**
 * A passage of protocol prose (inline code in backtick spans, never HTML): a prompt, a clause, a description. With
 * `before`, Before's wording of a passage that changed, which hosts show as a word diff of the two.
 */
export interface DetailsPassage {
  /** A passage. */
  type: 'passage'
  /** The passage, as After (or the extraction) has it. */
  text: string
  /** Before's wording, when it differs from `text`. */
  before?: string
}

/**
 * One line of a list (consecutive lines are one list), in protocol prose: an item of a rule's clauses, an example. A
 * line that arrived, left or was reworded says so with `change`; a reworded one (`modified`) carries its old wording in
 * `before`, which hosts show as a word diff, so a rewording reads as one line changed rather than one removed and one
 * added.
 */
export interface DetailsLine {
  /** A line of a list. */
  type: 'line'
  /** The line as its side has it: After's, or Before's for a removed line. */
  text: string
  /** How the line changed; absent for a line both sides have alike. */
  change?: DetailsChange
  /** A reworded line's old wording (only with `change: 'modified'`). */
  before?: string
}

/**
 * A named value: a model, a threshold, a grader's setting. A value that arrived, left or changed says so with `change`;
 * a changed one (`modified`) carries its old value in `before`, which hosts show struck through before the new one.
 */
export interface DetailsField {
  /** A named value. */
  type: 'field'
  /** What the value is, in words (at most `rendererLimits.detailsLabel` characters). */
  label: string
  /** The value as its side has it: After's, or Before's for a removed field. */
  value: string
  /** `code` sets the value in the code font (an identifier, a path, a version); `text` (the default) in words. */
  font?: 'text' | 'code'
  /** How the value changed; absent for one both sides have alike. */
  change?: DetailsChange
  /** A changed value's old value (only with `change: 'modified'`). */
  before?: string
}

/** One item of a details section. Hosts skip an item of a `type` they don't know, so new types stay additive. */
export type DetailsItem = DetailsPassage | DetailsLine | DetailsField

/** A titled group of a renderer's details: a rule's clauses, its examples, its grader. */
export interface DetailsSection {
  /** The section's heading (at most `rendererLimits.detailsLabel` characters); hosts draw untitled sections as one. */
  title?: string
  /** Its passages, lines and fields, in order (at most `rendererLimits.detailsItems`). */
  items: DetailsItem[]
}

/**
 * A renderer's own presentation of one selected item (`id`, a selection ID), for the host's details of it: the prose,
 * lists and values the drawing keeps out of the overview, in the renderer's words and with its changes, instead of the
 * item's raw `data`. Hosts draw it in their own design system while that item is selected; no sections says the
 * renderer has nothing of its own to show for it, and hosts show their own details.
 */
export interface RendererDetails {
  /** The selection ID the details describe (a comparison row's ID, or an extraction item's). */
  id: string
  /** Its sections, in order (at most `rendererLimits.detailsSections`). */
  sections: DetailsSection[]
}

const changes: ReadonlySet<unknown> = new Set<DetailsChange>(['added', 'removed', 'modified'])
const isChange = (value: unknown): value is DetailsChange => changes.has(value)
const isFont = (value: unknown): value is 'text' | 'code' => value === 'text' || value === 'code'
const heading = (value: unknown): value is string =>
  typeof value === 'string' && value.trim().length > 0 && value.length <= rendererLimits.detailsLabel

/**
 * An item's optional `change` and `before`: valid when `change` is a change, and `before` is text given only where the
 * item may have it (`own`: always; else only when modified). `undefined` refuses the item.
 */
function changeOf(item: Record<string, unknown>, own: boolean): {change?: DetailsChange; before?: string} | undefined {
  const {change, before} = item
  if (change !== undefined && !isChange(change)) return undefined
  if (before !== undefined && !(text(before) && (own || change === 'modified'))) return undefined
  return {...(change === undefined ? {} : {change}), ...(before === undefined ? {} : {before})}
}

/** The parser of each item type: `undefined` refuses the whole message. */
const itemParsers: Record<DetailsItem['type'], (item: Record<string, unknown>) => DetailsItem | undefined> = {
  passage(item) {
    const marks = changeOf(item, true)
    if (!keys(item, ['type', 'text', 'before']) || !text(item.text) || !marks) return undefined
    return {type: 'passage', text: item.text, ...(marks.before === undefined ? {} : {before: marks.before})}
  },
  line(item) {
    const marks = changeOf(item, false)
    if (!keys(item, ['type', 'text', 'change', 'before']) || !text(item.text) || !marks) return undefined
    return {type: 'line', text: item.text, ...marks}
  },
  field(item) {
    const marks = changeOf(item, false)
    const {label, value, font} = item
    if (!keys(item, ['type', 'label', 'value', 'font', 'change', 'before']) || !heading(label) || !text(value) || !marks) {
      return undefined
    }
    if (font !== undefined && !isFont(font)) return undefined
    return {type: 'field', label, value, ...(font === undefined ? {} : {font}), ...marks}
  },
}

/** Whether a section's item is of a type this host knows. */
const knownItem = (type: string): type is DetailsItem['type'] => Object.hasOwn(itemParsers, type)

/** Validates one section: an optional title and at most `rendererLimits.detailsItems` items. */
function parseSection(value: unknown): DetailsSection | undefined {
  if (!record(value) || !keys(value, ['title', 'items']) || !Array.isArray(value.items)) return undefined
  if (value.items.length > rendererLimits.detailsItems || (value.title !== undefined && !heading(value.title))) return undefined
  const items: DetailsItem[] = []
  for (const entry of value.items as unknown[]) {
    if (!record(entry) || typeof entry.type !== 'string') return undefined
    if (!knownItem(entry.type)) continue
    const item = itemParsers[entry.type](entry)
    if (!item) return undefined
    items.push(item)
  }
  const {title} = value
  return {...(typeof title === 'string' ? {title} : {}), items}
}

/**
 * Validates a renderer's details strictly: a non-empty selection `id`, and at most `rendererLimits.detailsSections`
 * sections, each with an optional title and at most `rendererLimits.detailsItems` items. A passage has its `text` and
 * optional `before`; a line its `text`, optional `change` and, only when modified, `before`; a field its `label`,
 * `value`, optional `font`, `change` and, only when modified, `before`. Text is at most `rendererLimits.textLength`
 * characters, titles and labels non-blank and at most `rendererLimits.detailsLabel`. An item of an unknown `type` is
 * dropped and the rest kept, so later types stay additive; anything else invalid refuses the whole message.
 */
export function parseDetails(value: Record<string, unknown>): RendererDetails | undefined {
  if (!text(value.id) || !value.id || !Array.isArray(value.sections) || value.sections.length > rendererLimits.detailsSections) {
    return undefined
  }
  const sections: DetailsSection[] = []
  for (const entry of value.sections as unknown[]) {
    const section = parseSection(entry)
    if (!section) return undefined
    sections.push(section)
  }
  return {id: value.id, sections}
}

export function details(message: Record<string, unknown>) {
  if (!keys(message, [...envelopeKeys, 'id', 'sections'])) return undefined
  const parsed = parseDetails(message)
  return parsed ? ({type: 'details', ...parsed} as const) : undefined
}
